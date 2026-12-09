#![no_std]
#![no_main]

use kos::dll::Console;

fn interpret(code: &[u8], console: &Console) -> Result<(), &'static str> {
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
            b'.' => console.write_bytes(&tape[cell..cell + 1]),
            b',' => {
                let mut input = [0u8; 64];
                tape[cell] = console.read_line(&mut input)
                    .and_then(|line| line.first().copied()).unwrap_or(0);
            }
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

#[no_mangle]
pub extern "C" fn kol_main() {
    let console = Console::import(None).expect("console.obj");
    console.init(u32::MAX, u32::MAX, u32::MAX, u32::MAX, c"BrainF*ck");
    let mut input = [0u8; 1000];
    loop {
        console.write_string("Enter BF code: ");
        let Some(line) = console.read_line(&mut input) else { break };
        let end = line.iter().rposition(|b| !matches!(b, b'\r' | b'\n')).map_or(0, |i| i+1);
        if end == 0 {
            break;
        }
        if let Err(message) = interpret(&line[..end], &console) {
            console.write_string(message);
        }
        console.write_string("\n");
    }
    console.exit(false);
}
