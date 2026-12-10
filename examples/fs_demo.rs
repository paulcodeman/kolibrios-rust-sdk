//! Inspect the first 256 bytes using the regular Rust file API.
use std::{fs::File, io::Read};

fn main() {
    let default = cfg!(target_os = "kolibrios").then_some("/sys/settings/autorun.dat");
    let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from)
        .or_else(|| default.map(std::path::PathBuf::from)) else {
        eprintln!("Usage: fs_demo PATH");
        return;
    };
    let mut bytes = [0; 256];
    match File::open(&path).and_then(|mut file| file.read(&mut bytes)) {
        Ok(0) => println!("File is empty: {}", path.display()),
        Ok(n) => println!("File read OK: {n} bytes from {}", path.display()),
        Err(error) => eprintln!("File read failed: {}: {error}", path.display()),
    }
}
