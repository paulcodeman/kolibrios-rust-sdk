use crate::dll::DLL;
use alloc::string::String;
use core::{ffi::CStr, mem::transmute};

type Init = extern "stdcall" fn(u32, u32, u32, u32, *const u8);
type Gets = extern "stdcall" fn(*mut u8, u32) -> *mut u8;
type Write = extern "stdcall" fn(*const u8, u32);
type Exit = extern "stdcall" fn(u32);

pub struct Console {
    con_init: Init,
    con_gets: Gets,
    con_write_string: Write,
    con_exit: Exit,
}

impl Console {
    pub fn import(path: Option<&CStr>) -> Result<Self, &'static str> {
        let dll = DLL::load_dll(path.unwrap_or(c"/sys/lib/console.obj"))?;
        // These entry points and ABIs are defined by console.obj.
        unsafe {
            Ok(Self {
                con_init: transmute::<*const (), Init>(dll.get_func(c"con_init")?),
                con_gets: transmute::<*const (), Gets>(dll.get_func(c"con_gets")?),
                con_write_string: transmute::<*const (), Write>(dll.get_func(c"con_write_string")?),
                con_exit: transmute::<*const (), Exit>(dll.get_func(c"con_exit")?),
            })
        }
    }

    pub fn init(&self, width: u32, height: u32, buffer_width: u32, buffer_height: u32, title: &CStr) {
        (self.con_init)(width, height, buffer_width, buffer_height, title.as_ptr().cast());
    }

    /// Reads into caller-owned storage. The library produces NUL-terminated
    /// bytes in the system console encoding (typically CP866).
    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> Option<&'a [u8]> {
        if buffer.len() < 2 {
            return None;
        }
        buffer.fill(0);
        if (self.con_gets)(buffer.as_mut_ptr(), buffer.len() as u32).is_null() {
            return None;
        }
        let length = buffer.iter().position(|&b| b == 0)?;
        Some(&buffer[..length])
    }

    /// Convenience for ASCII or UTF-8 console input. Use `read_line` for raw bytes.
    pub fn gets(&self) -> String {
        let mut buffer = [0; 1000];
        let bytes = self.read_line(&mut buffer).unwrap_or_default();
        String::from_utf8_lossy(bytes).into_owned()
    }

    /// Writes console-encoded bytes. ASCII is portable across system encodings.
    pub fn write_bytes(&self, bytes: &[u8]) {
        (self.con_write_string)(bytes.as_ptr(), bytes.len() as u32);
    }

    pub fn write_string(&self, text: &str) {
        self.write_bytes(text.as_bytes());
    }

    pub fn exit(self, close_window: bool) {
        (self.con_exit)(u32::from(close_window));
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
