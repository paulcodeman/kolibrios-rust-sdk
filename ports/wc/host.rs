mod logic;

use std::{env, fs::File, io, io::Read};

fn main() -> io::Result<()> {
    let path = env::args_os().nth(1).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "usage: tiny-wc FILE")
    })?;
    let mut file = File::open(path)?;
    let result = logic::count(|buffer| file.read(buffer))?;
    println!("Lines: {}  Words: {}  Bytes: {}", result.lines, result.words, result.bytes);
    Ok(())
}
