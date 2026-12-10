//! Desktop backend: std::io and a text view, no desktop GUI dependencies.
use super::{Action, View};
use std::io::{self, BufRead, Read, Write};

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
    let mut input = io::stdin().lock();
    let mut line = Vec::with_capacity(257);
    std::iter::from_fn(move || loop {
        line.clear();
        match (&mut input).take(257).read_until(b'\n', &mut line) {
            Ok(0) => return None,
            Err(error) => return Some(Err(error)),
            Ok(257) if line.last() != Some(&b'\n') => {
                if let Err(error) = input.skip_until(b'\n') {
                    return Some(Err(error));
                }
            }
            Ok(_) => match str::from_utf8(&line).map(str::trim) {
                Ok("") => return Some(Ok(Action::Activate)),
                Ok("q" | "Q") => return Some(Ok(Action::Quit)),
                _ => {}
            },
        }
    })
}
