use super::abi;
use std::{
    ffi::CStr,
    io::{self, BufRead, Read, Write},
};

/// A native console.obj window. Desktop applications can use std::io directly.
pub struct SystemConsole(abi::ConsoleBindings);

impl SystemConsole {
    pub fn open(title: &CStr) -> io::Result<Self> {
        // Initialize the process heap via std; do not install the SDK allocator.
        let mut heap = Vec::<u8>::new();
        heap.try_reserve_exact(1).map_err(|_| io::ErrorKind::OutOfMemory)?;
        std::hint::black_box(heap.as_ptr());

        let bindings = unsafe { abi::ConsoleBindings::load(c"/sys/lib/console.obj") }
            .map_err(io::Error::other)?;
        bindings.init(u32::MAX, u32::MAX, u32::MAX, u32::MAX, title);
        Ok(Self(bindings))
    }

    /// Borrow the native input stream; lines retain or receive a newline.
    pub fn input(&self) -> impl BufRead + '_ {
        ConsoleInput { bindings: &self.0, buffer: [0; 1001], start: 0, end: 0 }
    }

    /// Borrow the native output stream using the standard Rust Write trait.
    pub fn output(&self) -> impl Write + '_ {
        ConsoleOutput(&self.0)
    }
}

impl Drop for SystemConsole {
    fn drop(&mut self) {
        self.0.exit(false);
    }
}

struct ConsoleInput<'a> {
    bindings: &'a abi::ConsoleBindings,
    buffer: [u8; 1001],
    start: usize,
    end: usize,
}

impl BufRead for ConsoleInput<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.start == self.end {
            self.start = 0;
            self.end = 0;
            if let Some(line) = self.bindings.read_line(&mut self.buffer[..1000]) {
                self.end = line.len();
                if line.last() != Some(&b'\n') {
                    self.buffer[self.end] = b'\n';
                    self.end += 1;
                }
            }
        }
        Ok(&self.buffer[self.start..self.end])
    }

    fn consume(&mut self, amount: usize) {
        self.start += amount.min(self.end - self.start);
    }
}

impl Read for ConsoleInput<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        let count = self.fill_buf()?.read(output)?;
        self.consume(count);
        Ok(count)
    }
}

struct ConsoleOutput<'a>(&'a abi::ConsoleBindings);

impl Write for ConsoleOutput<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write_bytes(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
