use crate::io::{self, Write};
use crate::os::kolibrios::process::write_stream;

#[path = "unsupported.rs"]
#[allow(dead_code)]
mod unsupported;
pub use unsupported::{STDIN_BUF_SIZE, Stdin, panic_output};

pub struct Stdout;
pub struct Stderr;

impl Stdout {
    pub const fn new() -> Self { Self }
}

impl Stderr {
    pub const fn new() -> Self { Self }
}

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        write_stream(false, buf)
    }

    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

impl Write for Stderr {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        write_stream(true, buf)
    }

    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

// Capture transport failures are real I/O errors, not closed standard fds.
pub fn is_ebadf(_: &io::Error) -> bool { false }
