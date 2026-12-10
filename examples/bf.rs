//! Interactive Brainfuck interpreter with bounded tape, nesting and execution.
#[cfg(not(test))]
#[path = "app-port/src/lib.rs"]
mod app_port;
#[cfg(not(test))]
use app_port::Console;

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

#[cfg(not(test))]
fn main() -> std::io::Result<()> {
    let console = Console::open(c"Brainfuck")?;
    let mut input = [0u8; 1000];
    loop {
        console.write(b"Enter BF code: ")?;
        let Some(line) = console.read_line(&mut input)? else { break };
        let end = line.iter().rposition(|b| !matches!(b, b'\r' | b'\n')).map_or(0, |i| i + 1);
        if end == 0 {
            break;
        }
        let read_byte = || {
            let mut input = [0; 64];
            Ok(console.read_line(&mut input)?
                .and_then(|line| line.first().copied())
                .unwrap_or(0))
        };
        match interpret(&line[..end], read_byte, |byte| console.write(&[byte])) {
            Ok(()) => {}
            Err(RunError::Program(message)) => console.write(message.as_bytes())?,
            Err(RunError::Io(error)) => return Err(error),
        }
        console.write(b"\n")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
