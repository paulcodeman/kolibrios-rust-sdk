//! Interactive Brainfuck interpreter with bounded tape, nesting and execution.
use std::io::{self, BufRead, Read, Write};

#[cfg(all(not(test), target_os = "kolibrios"))]
#[path = "../crates/kolibrios-console/src/lib.rs"]
mod system_console;

#[derive(Debug)]
enum RunError {
    Program(&'static str),
    Io(std::io::Error),
}

impl From<std::io::Error> for RunError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

fn interpret(
    code: &[u8],
    mut input: impl FnMut() -> std::io::Result<u8>,
    mut output: impl FnMut(u8) -> std::io::Result<()>,
) -> Result<(), RunError> {
    let mut tape = [0u8; 30000];
    let (mut cell, mut pc) = (0, 0);
    let mut brackets = [0usize; 16];
    let mut depth = 0;
    for &command in code {
        match command {
            b'[' if depth == brackets.len() => return Err(RunError::Program("Too many nested loops")),
            b'[' => depth += 1,
            b']' if depth == 0 => return Err(RunError::Program("Unmatched ]")),
            b']' => depth -= 1,
            _ => {}
        }
    }
    if depth != 0 {
        return Err(RunError::Program("Unmatched ["));
    }

    // Keep an invalid or nonterminating sample from hanging the console demo.
    for _ in 0..1_000_000 {
        let Some(&command) = code.get(pc) else { return Ok(()) };
        match command {
            b'>' => cell = (cell + 1) % tape.len(),
            b'<' => cell = (cell + tape.len() - 1) % tape.len(),
            b'+' => tape[cell] = tape[cell].wrapping_add(1),
            b'-' => tape[cell] = tape[cell].wrapping_sub(1),
            b'.' => output(tape[cell])?,
            b',' => tape[cell] = input()?,
            b'[' if tape[cell] == 0 => {
                let mut nested = 1;
                while nested != 0 {
                    pc += 1;
                    match code[pc] {
                        b'[' => nested += 1,
                        b']' => nested -= 1,
                        _ => {}
                    }
                }
            }
            b'[' => {
                brackets[depth] = pc;
                depth += 1;
            }
            b']' if tape[cell] != 0 => pc = brackets[depth - 1],
            b']' => depth -= 1,
            _ => {}
        }
        pc += 1;
    }
    Err(RunError::Program("Instruction limit reached"))
}

// Keep the sample lightweight while discarding the remainder of an overlong line.
fn read_limited(input: &mut impl BufRead, buffer: &mut Vec<u8>, limit: u64) -> io::Result<usize> {
    buffer.clear();
    let count = input.take(limit).read_until(b'\n', buffer)?;
    if count as u64 == limit && buffer.last() != Some(&b'\n') {
        input.skip_until(b'\n')?;
    }
    Ok(count)
}

fn repl(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut program = Vec::with_capacity(999);
    let mut byte = Vec::with_capacity(1);
    loop {
        output.write_all(b"Enter BF code: ")?;
        output.flush()?;
        if read_limited(&mut input, &mut program, 999)? == 0 {
            break;
        }
        let end = program.iter().rposition(|b| !matches!(b, b'\r' | b'\n')).map_or(0, |i| i + 1);
        if end == 0 {
            break;
        }
        let read_byte = || {
            read_limited(&mut input, &mut byte, 1)?;
            Ok(byte.first().copied().unwrap_or(0))
        };
        match interpret(&program[..end], read_byte, |b| {
            output.write_all(&[b])?;
            output.flush()
        }) {
            Ok(()) => {}
            Err(RunError::Program(message)) => output.write_all(message.as_bytes())?,
            Err(RunError::Io(error)) => return Err(error),
        }
        writeln!(output)?;
    }
    Ok(())
}

#[cfg(not(test))]
fn main() -> io::Result<()> {
    #[cfg(target_os = "kolibrios")]
    {
        let console = system_console::SystemConsole::open(c"Brainfuck")?;
        repl(console.input(), console.output())
    }
    #[cfg(not(target_os = "kolibrios"))]
    repl(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_drains_bounded_lines() {
        let mut input = vec![b' '; 2048];
        input.extend_from_slice(b"\n,.\nzrest\n\n");
        let mut output = Vec::new();
        repl(io::Cursor::new(input), &mut output).unwrap();
        assert!(output.windows(b"Enter BF code: z\n".len())
            .any(|w| w == b"Enter BF code: z\n"));
    }

    #[test]
    fn loops_and_input() {
        let mut bytes = Vec::new();
        interpret(b",>++[<+>-]<.", || Ok(b'A'), |byte| { bytes.push(byte); Ok(()) }).unwrap();
        assert_eq!(bytes, b"C");
    }

    #[test]
    fn propagates_output_errors() {
        let err = interpret(b".", || Ok(0), |_| Err(std::io::ErrorKind::BrokenPipe.into()));
        assert!(matches!(err, Err(RunError::Io(error)) if error.kind() == std::io::ErrorKind::BrokenPipe));
    }

    #[test]
    fn rejects_bad_programs() {
        assert!(matches!(interpret(b"[", || Ok(0), |_| Ok(())), Err(RunError::Program("Unmatched ["))));
        assert!(matches!(interpret(b"]", || Ok(0), |_| Ok(())), Err(RunError::Program("Unmatched ]"))));
        assert!(matches!(interpret(b"+[]", || Ok(0), |_| Ok(())), Err(RunError::Program("Instruction limit reached"))));
    }
}
