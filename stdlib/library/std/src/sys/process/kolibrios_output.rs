//! Synchronous capture using the cooperative KEX launch ABI.

use super::{ChildPipe, Command, ExitStatus, Process, Stdio};
use crate::io::{self, ErrorKind};
use crate::os::kolibrios::process::{WaitHandle, run_capture_kex, sleep_tick};
use crate::process::StdioPipes;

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

fn launch_args(cmd: &Command) -> io::Result<(&str, String)> {
    if cmd.cwd.is_some() {
        return Err(unsupported("KolibriOS Command cannot override the working directory"));
    }
    if !cmd.env.is_unchanged() {
        return Err(unsupported("KolibriOS Command cannot override the environment"));
    }
    let program = cmd.program.to_str().ok_or_else(|| {
        io::Error::new(ErrorKind::InvalidInput, "KolibriOS Command requires a UTF-8 KEX path")
    })?;
    if !program.starts_with('/') {
        return Err(unsupported("KolibriOS Command requires an absolute KEX path"));
    }
    let mut payload = String::new();
    for arg in cmd.get_args() {
        let arg = arg.to_str().ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidInput, "KolibriOS Command requires UTF-8 arguments")
        })?;
        if !payload.is_empty() {
            payload.push(' ');
        }
        encode_arg(&mut payload, arg)?;
    }
    Ok((program, payload))
}

pub(super) fn spawn(cmd: &mut Command, default: Stdio) -> io::Result<(Process, StdioPipes)> {
    if !matches!(default, Stdio::Inherit)
        || !matches!(cmd.stdin, None | Some(Stdio::Null | Stdio::Inherit))
        || !matches!(cmd.stdout, None | Some(Stdio::Inherit | Stdio::MakePipe))
        || !matches!(cmd.stderr, None | Some(Stdio::Inherit | Stdio::MakePipe))
    {
        return Err(unsupported("KolibriOS Command::spawn supports closed stdin and inherited or piped output"));
    }
    let mask = u8::from(matches!(cmd.stdout, Some(Stdio::MakePipe)))
        | (u8::from(matches!(cmd.stderr, Some(Stdio::MakePipe))) << 1);
    let (program, payload) = launch_args(cmd)?;
    let handle = WaitHandle::start(program, &payload, mask)?;
    let pid = handle.id();
    let stdout = (mask & 1 != 0).then(|| ChildPipe::new(pid, 0));
    let stderr = (mask & 2 != 0).then(|| ChildPipe::new(pid, 1));
    Ok((Process(handle), StdioPipes { stdin: None, stdout, stderr }))
}

pub(super) fn read_output(
    out: ChildPipe, stdout: &mut Vec<u8>, err: ChildPipe, stderr: &mut Vec<u8>,
) -> io::Result<()> {
    let (mut out_done, mut err_done) = (false, false);
    let mut buffer = [0; 4096];
    while !out_done || !err_done {
        let mut progress = false;
        for (pipe, dest, done) in [(&out, &mut *stdout, &mut out_done), (&err, &mut *stderr, &mut err_done)] {
            if !*done && let Some(n) = pipe.poll_read(&mut buffer)? {
                *done = n == 0;
                progress = true;
                dest.extend_from_slice(&buffer[..n]);
            }
        }
        if !progress {
            sleep_tick();
        }
    }
    Ok(())
}

pub(super) fn output(cmd: &mut Command) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    if !matches!(cmd.stdin, None | Some(Stdio::Null | Stdio::MakePipe))
        || !matches!(cmd.stdout, None | Some(Stdio::MakePipe))
        || !matches!(cmd.stderr, None | Some(Stdio::MakePipe))
    {
        return Err(unsupported("KolibriOS Command::output only supports closed stdin and captured output"));
    }
    let (program, payload) = launch_args(cmd)?;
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
