//! Inspect the first 256 bytes using the regular Rust file API.
use std::{env, fs::File, io::Read, path::PathBuf};

fn main() {
    let path = env::args_os().nth(1).map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/sys/settings/autorun.dat"));
    let mut bytes = [0; 256];
    match File::open(&path).and_then(|mut file| file.read(&mut bytes)) {
        Ok(0) => println!("File is empty: {}", path.display()),
        Ok(n) => println!("File read OK: {n} bytes from {}", path.display()),
        Err(error) => eprintln!("File read failed: {}: {error}", path.display()),
    }
}
