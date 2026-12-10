//! Desktop backend: std::io and a text view, no desktop GUI dependencies.
use super::{Action, View};
use std::{
    ffi::CStr,
    io::{self, BufRead, Write},
};

pub struct Console;

impl Console {
    pub fn open(_title: &CStr) -> io::Result<Self> {
        Ok(Self)
    }

    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> io::Result<Option<&'a [u8]>> {
        // Drain the entire line without allocating unbounded memory. An
        // overlong input is truncated to the caller's capacity, like console.obj.
        if buffer.len() < 2 {
            return Ok(None);
        }
        let limit = buffer.len() - 1;
        let mut input = io::stdin().lock();
        let mut seen_any = false;
        let mut copied = 0;
        loop {
            let bytes = input.fill_buf()?;
            if bytes.is_empty() {
                return Ok(seen_any.then_some(&buffer[..copied]));
            }
            seen_any = true;
            let newline = bytes.iter().position(|&b| b == b'\n');
            let length = newline.map_or(bytes.len(), |i| i + 1);
            let take = length.min(limit - copied);
            buffer[copied..copied + take].copy_from_slice(&bytes[..take]);
            copied += take;
            input.consume(length);
            if newline.is_some() {
                return Ok(Some(&buffer[..copied]));
            }
        }
    }

    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut output = io::stdout().lock();
        output.write_all(bytes)?;
        output.flush()
    }
}

pub fn language() -> u32 {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty());
    let locale = locale.as_deref().and_then(|value| value.to_str()).unwrap_or("en");
    match locale.split(['_', '-', '.', '@']).next() {
        Some("de") => 3,
        Some("ru") => 4,
        Some("fr") => 5,
        _ => 1,
    }
}

pub fn render(view: View<'_>) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{}", view.title.to_string_lossy())?;
    for line in view.lines {
        writeln!(output, "{line}")?;
    }
    writeln!(output, "[Enter] {}  [q] Quit", view.action)?;
    output.flush()
}

pub fn events() -> impl Iterator<Item = io::Result<Action>> {
    let console = Console;
    std::iter::from_fn(move || {
        let mut buffer = [0; 256];
        loop {
            match console.read_line(&mut buffer) {
                Ok(None) => return None,
                Err(error) => return Some(Err(error)),
                Ok(Some(line)) => match str::from_utf8(line).map(str::trim) {
                    Ok("") => return Some(Ok(Action::Activate)),
                    Ok("q" | "Q") => return Some(Ok(Action::Quit)),
                    _ => {}
                },
            }
        }
    })
}
