//! Count LF lines, ASCII words (C locale), and bytes in a file.
use std::{fs::File, io::{self, Read}};

#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    lines: u64,
    words: u64,
    bytes: u64,
}

fn count(mut input: impl Read) -> io::Result<Counts> {
    let mut counts = Counts::default();
    let mut in_word = false;
    let mut buffer = [0; 1024];
    loop {
        let n = match input.read(&mut buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if n == 0 { return Ok(counts); }
        counts.bytes += n as u64;
        for &byte in &buffer[..n] {
            counts.lines += u64::from(byte == b'\n');
            let word = !byte.is_ascii_whitespace() && byte != 0x0b;
            counts.words += u64::from(word && !in_word);
            in_word = word;
        }
    }
}

fn main() {
    let default = cfg!(target_os = "kolibrios").then_some("/sys/settings/autorun.dat");
    let Some(path) = std::env::args_os().nth(1).map(std::path::PathBuf::from)
        .or_else(|| default.map(std::path::PathBuf::from)) else {
        eprintln!("Usage: tiny_wc PATH");
        return;
    };
    match File::open(&path).and_then(count) {
        Ok(total) => println!("Lines: {}  Words: {}  Bytes: {}", total.lines, total.words, total.bytes),
        Err(error) => eprintln!("Read failed: {}: {error}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_crosses_buffer_boundary() {
        let mut input = vec![b'a'; 1025];
        input.extend_from_slice(b"\x0babc\r\n");
        assert_eq!(count(input.as_slice()).unwrap(), Counts { lines: 1, words: 2, bytes: 1031 });
    }
}
