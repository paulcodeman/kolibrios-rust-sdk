use crate::collections::BTreeMap;
use crate::ffi::{OsStr, OsString};
use crate::io::{self, ErrorKind};
use crate::path::Path;
use crate::sys;

pub(crate) const MAX: usize = 3072;

// Private startup wire status, independent of Rust's ErrorKind layout.
pub(crate) fn report_kind(kind: ErrorKind) -> u32 {
    match kind {
        ErrorKind::NotFound => 1,
        ErrorKind::NotADirectory => 2,
        ErrorKind::PermissionDenied => 3,
        ErrorKind::InvalidInput => 4,
        ErrorKind::TimedOut => 5,
        _ => 6,
    }
}

pub(crate) fn read_kind(value: u32) -> Option<ErrorKind> {
    Some(match value {
        1 => ErrorKind::NotFound,
        2 => ErrorKind::NotADirectory,
        3 => ErrorKind::PermissionDenied,
        4 => ErrorKind::InvalidInput,
        5 => ErrorKind::TimedOut,
        6 => ErrorKind::Other,
        _ => return None,
    })
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, "invalid or oversized KolibriOS launch context")
}

fn write_field(out: &mut Vec<u8>, value: &[u8]) -> io::Result<()> {
    if value.contains(&0) || out.len() + 2 + value.len() > MAX {
        return Err(invalid());
    }
    out.extend_from_slice(&(value.len() as u16).to_le_bytes());
    out.extend_from_slice(value);
    Ok(())
}

pub(crate) fn encode(cwd: Option<&OsStr>, env: BTreeMap<OsString, OsString>) -> io::Result<Option<Vec<u8>>> {
    if cwd.is_none() && env.is_empty() {
        return Ok(None);
    }
    let mut out = Vec::new();
    let dir = match cwd {
        Some(dir) => dir.to_str().filter(|s| !s.is_empty()).ok_or_else(invalid)?,
        None => "",
    };
    write_field(&mut out, dir.as_bytes())?;
    for (key, value) in env {
        let key = key.as_encoded_bytes();
        if key.is_empty() || key.contains(&b'=') {
            return Err(invalid());
        }
        write_field(&mut out, key)?;
        write_field(&mut out, value.as_encoded_bytes())?;
    }
    Ok(Some(out))
}

fn read_field<'a>(input: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let (length, rest) = input.split_at_checked(2).ok_or_else(invalid)?;
    let len = u16::from_le_bytes(length.try_into().unwrap()) as usize;
    let (bytes, tail) = rest.split_at_checked(len).ok_or_else(invalid)?;
    if bytes.contains(&0) {
        return Err(invalid());
    }
    *input = tail;
    Ok(bytes)
}

pub(crate) fn install(bytes: &[u8]) -> io::Result<()> {
    let (dir, env) = decode(bytes)?;
    apply(dir, env)
}

fn decode(mut bytes: &[u8]) -> io::Result<(&str, BTreeMap<OsString, OsString>)> {
    if bytes.len() > MAX {
        return Err(invalid());
    }
    let dir = crate::str::from_utf8(read_field(&mut bytes)?).map_err(|_| invalid())?;
    let mut env = BTreeMap::new();
    while !bytes.is_empty() {
        let key = read_field(&mut bytes)?;
        let value = read_field(&mut bytes)?;
        if key.is_empty() || key.contains(&b'=') {
            return Err(invalid());
        }
        // SAFETY: this is KolibriOS OsString's raw-byte platform encoding.
        let key = unsafe { OsString::from_encoded_bytes_unchecked(key.to_vec()) };
        let value = unsafe { OsString::from_encoded_bytes_unchecked(value.to_vec()) };
        if env.insert(key, value).is_some() {
            return Err(invalid());
        }
    }
    Ok((dir, env))
}

fn apply(dir: &str, env: BTreeMap<OsString, OsString>) -> io::Result<()> {
    if !dir.is_empty() {
        sys::paths::chdir(Path::new(dir))?;
    }
    sys::env::install_child_env(env);
    Ok(())
}

pub(crate) fn encode_wide(ctx: &[u8], args: &[&str]) -> io::Result<Vec<u8>> {
    if ctx.len() > MAX - 4 || args.len() > (MAX - 4) / 2 {
        return Err(invalid());
    }
    let mut out = Vec::new();
    out.extend_from_slice(&(ctx.len() as u16).to_le_bytes());
    out.extend_from_slice(&(args.len() as u16).to_le_bytes());
    out.extend_from_slice(ctx);
    for arg in args {
        write_field(&mut out, arg.as_bytes())?;
    }
    Ok(out)
}

pub(crate) fn install_wide(bytes: &[u8]) -> io::Result<Vec<Vec<u8>>> {
    if bytes.len() > MAX { return Err(invalid()); }
    let (header, bytes) = bytes.split_at_checked(4).ok_or_else(invalid)?;
    let len = u16::from_le_bytes([header[0], header[1]]) as usize;
    let count = u16::from_le_bytes([header[2], header[3]]) as usize;
    let (ctx, mut args) = bytes.split_at_checked(len).ok_or_else(invalid)?;
    if count > args.len() / 2 { return Err(invalid()); }
    let decoded = if ctx.is_empty() { None } else { Some(decode(ctx)?) };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let arg = read_field(&mut args)?;
        crate::str::from_utf8(arg).map_err(|_| invalid())?;
        out.push(arg.to_vec());
    }
    if !args.is_empty() { return Err(invalid()); }
    if let Some((dir, env)) = decoded { apply(dir, env)?; }
    Ok(out)
}
