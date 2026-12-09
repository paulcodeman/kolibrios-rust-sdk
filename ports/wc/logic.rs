// Same source is compiled by the host CLI and the KolibriOS adapter.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub lines: u64,
    pub words: u64,
    pub bytes: u64,
    in_word: bool,
}

/// Byte counts, LF lines, and ASCII whitespace-delimited words (C locale).
pub fn count<E>(mut read: impl FnMut(&mut [u8]) -> Result<usize, E>) -> Result<Counts, E> {
    let mut buffer = [0; 1024];
    let mut total = Counts::default();
    loop {
        let n = read(&mut buffer)?;
        if n == 0 {
            return Ok(total);
        }
        total.bytes += n as u64;
        for &byte in &buffer[..n] {
            total.lines += u64::from(byte == b'\n');
            // Include vertical tab, which Rust's is_ascii_whitespace excludes.
            let word = !byte.is_ascii_whitespace() && byte != 0x0b;
            total.words += u64::from(word && !total.in_word);
            total.in_word = word;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn short_reads_keep_word_state_across_chunks() {
        let mut bytes: &[u8] = b"abc def\nxyz\r\n\x0blast";
        let result = count(|b| bytes.read(&mut b[..2])).unwrap();
        assert_eq!((result.lines, result.words, result.bytes), (2, 4, 18));
    }

    #[test]
    fn errors_propagate_instead_of_printing_partial_totals() {
        let mut first = true;
        let result = count(|b| {
            if core::mem::take(&mut first) {
                b[0] = b'a';
                Ok(1)
            } else {
                Err("read failed")
            }
        });
        assert_eq!(result, Err("read failed"));
    }

    #[test]
    fn empty_input() {
        let result = count(|_| Ok::<_, ()>(0)).unwrap();
        assert_eq!(result, Counts::default());
    }
}
