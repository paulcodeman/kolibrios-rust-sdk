// Experimental KolibriOS Rust startup adapter: parse the kernel's single
// parameter string, preserving bytes for OsString. argv[0] comes separately
// from the executable path supplied by the KEX header.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ArgsError {
    InvalidBuffer,
    UnclosedQuote,
    UnfinishedEscape,
}

pub(crate) fn split_launcher_arguments(raw: &[u8]) -> Result<Vec<Vec<u8>>, ArgsError> {
    // This adapter supports only the 256-byte in-image buffer.
    if raw.len() > 255 || raw.contains(&0) {
        return Err(ArgsError::InvalidBuffer);
    }
    let mut args = Vec::new();
    let mut word = Vec::new();
    let mut started = false;
    let mut quote = None;
    let mut i = 0;
    while i < raw.len() {
        let c = raw[i];
        i += 1;
        if let Some(q) = quote {
            if c == q {
                quote = None;
                continue;
            }
            if q != b'"' || c != b'\\' {
                word.push(c);
                continue;
            }
        } else {
            match c {
                b' ' | b'\t' => {
                    if started {
                        args.push(crate::mem::take(&mut word));
                        started = false;
                    }
                    continue;
                }
                b'\'' | b'"' => {
                    quote = Some(c);
                    started = true;
                    continue;
                }
                _ => {}
            }
        }

        started = true;
        if c == b'\\' {
            let Some(&next) = raw.get(i) else {
                return Err(ArgsError::UnfinishedEscape);
            };
            // Escape delimiters; preserve a literal backslash before other bytes.
            if matches!(next, b'\\' | b'"' | b'\'' | b' ' | b'\t') {
                word.push(next);
                i += 1;
            } else {
                word.push(c);
            }
        } else {
            word.push(c);
        }
    }
    if quote.is_some() {
        return Err(ArgsError::UnclosedQuote);
    }
    if started {
        args.push(word);
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_minigrep_with_utf8_filename() {
        let args = split_launcher_arguments(
            "Rust \"/hd0/1/Текст с пробелами.txt\"".as_bytes(),
        ).unwrap();
        assert_eq!(args, [b"Rust".to_vec(), "/hd0/1/Текст с пробелами.txt".as_bytes().to_vec()]);
    }
    #[test]
    fn empty_quoted_words_and_concatenation() {
        let args = split_launcher_arguments(br#"  "" 'two words'o    'x'"#).unwrap();
        assert_eq!(args, [b"".to_vec(), b"two wordso".to_vec(), b"x".to_vec()]);
        assert!(split_launcher_arguments(b" \t ").unwrap().is_empty());
    }
    #[test]
    fn escape_and_literal_backslash() {
        let args = split_launcher_arguments(br#"a\ b x\q "b\\c" 'd\e'"#).unwrap();
        assert_eq!(args, [b"a b".to_vec(), br"x\q".to_vec(), br"b\c".to_vec(), br"d\e".to_vec()]);
    }
    #[test]
    fn invalid_or_truncated_data_is_not_parsed() {
        assert_eq!(split_launcher_arguments(b"x\0y"), Err(ArgsError::InvalidBuffer));
        assert_eq!(split_launcher_arguments(&[b'a'; 256]), Err(ArgsError::InvalidBuffer));
        assert_eq!(split_launcher_arguments(br#""x"#), Err(ArgsError::UnclosedQuote));
        assert_eq!(split_launcher_arguments(b"x\\"), Err(ArgsError::UnfinishedEscape));
        assert_eq!(split_launcher_arguments(&[b'a'; 255]).unwrap().len(), 1);
    }
    #[test]
    fn keeps_non_utf8_as_bytes_for_osstring() {
        assert_eq!(split_launcher_arguments(&[0xC0, b' ', 0xFF]).unwrap(),
                   [vec![0xC0], vec![0xFF]]);
    }
}
