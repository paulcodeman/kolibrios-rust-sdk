//! Interactive Brainfuck interpreter with bounded tape, nesting and execution.
#[cfg(not(test))]
mod support;
#[cfg(not(test))]
use support::Console;

fn interpret(code: &[u8], mut input: impl FnMut() -> u8, mut output: impl FnMut(u8)) -> Result<(), &'static str> {
    let mut tape = [0u8; 30000];
    let (mut cell, mut pc) = (0, 0);
    let mut brackets = [0usize; 16];
    let mut depth = 0;
    for &command in code {
        match command {
            b'[' if depth == brackets.len() => return Err("Too many nested loops"),
            b'[' => depth += 1,
            b']' if depth == 0 => return Err("Unmatched ]"),
            b']' => depth -= 1,
            _ => {}
        }
    }
    if depth != 0 {
        return Err("Unmatched [");
    }

    // Keep an invalid or nonterminating sample from hanging the console demo.
    for _ in 0..1_000_000 {
        let Some(&command) = code.get(pc) else { return Ok(()) };
        match command {
            b'>' => cell = (cell + 1) % tape.len(),
            b'<' => cell = (cell + tape.len() - 1) % tape.len(),
            b'+' => tape[cell] = tape[cell].wrapping_add(1),
            b'-' => tape[cell] = tape[cell].wrapping_sub(1),
            b'.' => output(tape[cell]),
            b',' => tape[cell] = input(),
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
    Err("Instruction limit reached")
}

#[cfg(not(test))]
fn main() {
    let console = match Console::open(c"Brainfuck") {
        Ok(console) => console,
        Err(error) => {
            eprintln!("{error}");
            return;
        }
    };
    let mut input = [0u8; 1000];
    loop {
        console.write(b"Enter BF code: ");
        let Some(line) = console.read_line(&mut input) else { break };
        let end = line.iter().rposition(|b| !matches!(b, b'\r' | b'\n')).map_or(0, |i| i+1);
        if end == 0 {
            break;
        }
        let read_byte = || {
            let mut input = [0; 64];
            console.read_line(&mut input)
                .and_then(|line| line.first().copied())
                .unwrap_or(0)
        };
        if let Err(message) = interpret(&line[..end], read_byte, |byte| console.write(&[byte])) {
            console.write(message.as_bytes());
        }
        console.write(b"\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loops_and_input() {
        let mut bytes = Vec::new();
        interpret(b",>++[<+>-]<.", || b'A', |byte| bytes.push(byte)).unwrap();
        assert_eq!(bytes, b"C");
    }

    #[test]
    fn rejects_bad_programs() {
        assert_eq!(interpret(b"[", || 0, |_| {}), Err("Unmatched ["));
        assert_eq!(interpret(b"]", || 0, |_| {}), Err("Unmatched ]"));
        assert_eq!(interpret(b"+[]", || 0, |_| {}), Err("Instruction limit reached"));
    }
}
