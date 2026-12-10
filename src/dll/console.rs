use crate::allocation;
use alloc::string::String;
use core::ffi::CStr;
use kolibrios_abi::ConsoleBindings;

pub struct Console {
    bindings: ConsoleBindings,
}

impl Console {
    pub fn import(path: Option<&CStr>) -> Result<Self, &'static str> {
        allocation::init();
        let bindings = unsafe {
            ConsoleBindings::load(path.unwrap_or(c"/sys/lib/console.obj"))?
        };
        Ok(Self { bindings })
    }

    pub fn init(&self, width: u32, height: u32, buffer_width: u32, buffer_height: u32, title: &CStr) {
        self.bindings.init(width, height, buffer_width, buffer_height, title);
    }

    /// Reads into caller-owned storage. The library produces NUL-terminated
    /// bytes in the system console encoding (typically CP866).
    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> Option<&'a [u8]> {
        self.bindings.read_line(buffer)
    }

    /// Convenience for ASCII or UTF-8 console input. Use `read_line` for raw bytes.
    pub fn gets(&self) -> String {
        let mut buffer = [0; 1000];
        let bytes = self.read_line(&mut buffer).unwrap_or_default();
        String::from_utf8_lossy(bytes).into_owned()
    }

    /// Writes console-encoded bytes. ASCII is portable across system encodings.
    pub fn write_bytes(&self, bytes: &[u8]) {
        self.bindings.write_bytes(bytes);
    }

    pub fn write_string(&self, text: &str) {
        self.write_bytes(text.as_bytes());
    }

    pub fn exit(self, close_window: bool) {
        self.bindings.exit(close_window);
    }

    pub fn write_char(&self, c: char) {
        let mut buf = [0; 4];
        self.write_string(c.encode_utf8(&mut buf));
    }
}

/// Formatted output via `write!` / `writeln!`, without a hosted `std`.
///
/// The underlying console call does not report I/O errors; `Ok` means the
/// text was passed to the console. Use ASCII or `write_bytes` with the native
/// encoding for predictable rendering.
impl core::fmt::Write for Console {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        self.write_string(text);
        Ok(())
    }
}
