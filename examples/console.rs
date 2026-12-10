//! The same message goes to console.obj on KolibriOS, stdout on desktops.
use std::io::{self, Write};

#[cfg(target_os = "kolibrios")]
#[path = "../crates/kolibrios-console/src/lib.rs"]
mod system_console;

fn main() -> io::Result<()> {
    #[cfg(target_os = "kolibrios")]
    let console = system_console::SystemConsole::open(c"Rust console")?;
    #[cfg(target_os = "kolibrios")]
    let mut output = console.output();
    #[cfg(not(target_os = "kolibrios"))]
    let mut output = io::stdout().lock();
    writeln!(output, "Hi from Rust!")
}
