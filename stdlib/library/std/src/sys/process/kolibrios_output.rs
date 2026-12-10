//! Synchronous capture using the cooperative KEX launch ABI.

use super::{Command, ExitStatus, Stdio};
use crate::io::{self, ErrorKind};
use crate::os::kolibrios::process::run_capture_kex;

fn unsupported(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, message)
}

fn encode_arg(out: &mut String, arg: &str) -> io::Result<()> {
    if arg.as_bytes().contains(&0) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "KEX argument contains NUL"));
    }
    out.push('"');
    for c in arg.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    Ok(())
}

pub(super) fn output(cmd: &mut Command) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    if cmd.cwd.is_some() {
        return Err(unsupported("KolibriOS Command::output cannot override the working directory"));
    }
    if !cmd.env.is_unchanged() {
        return Err(unsupported("KolibriOS Command::output cannot override the environment"));
    }
    if !matches!(cmd.stdin, None | Some(Stdio::Null | Stdio::MakePipe))
        || !matches!(cmd.stdout, None | Some(Stdio::MakePipe))
        || !matches!(cmd.stderr, None | Some(Stdio::MakePipe))
    {
        return Err(unsupported("KolibriOS Command::output only supports closed stdin and captured output"));
    }
    let program = cmd.program.to_str().ok_or_else(|| {
        io::Error::new(ErrorKind::InvalidInput, "KolibriOS Command::output requires a UTF-8 KEX path")
    })?;
    if !program.starts_with('/') {
        return Err(unsupported("KolibriOS Command::output requires an absolute KEX path"));
    }
    let mut payload = String::new();
    for arg in cmd.get_args() {
        let arg = arg.to_str().ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidInput, "KolibriOS Command::output requires UTF-8 arguments")
        })?;
        if !payload.is_empty() {
            payload.push(' ');
        }
        encode_arg(&mut payload, arg)?;
    }
    let result = run_capture_kex(program, &payload)?;
    Ok((ExitStatus(result.code), result.stdout, result.stderr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_quotes_backslashes_empty_words_and_utf8() {
        let mut encoded = String::new();
        encode_arg(&mut encoded, "а б\\c\"d'").unwrap();
        assert_eq!(encoded, "\"а б\\\\c\\\"d'\"");
        encoded.clear();
        encode_arg(&mut encoded, "").unwrap();
        assert_eq!(encoded, "\"\"");
        assert!(encode_arg(&mut encoded, "bad\0arg").is_err());
    }
}
