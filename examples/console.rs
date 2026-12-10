//! Write to the stock KolibriOS console window, rather than the debug board.
mod support;
use support::Console;

fn main() {
    match Console::open(c"Rust console") {
        Ok(console) => console.write(b"Hi from Rust!\n"),
        Err(error) => eprintln!("{error}"),
    }
}
