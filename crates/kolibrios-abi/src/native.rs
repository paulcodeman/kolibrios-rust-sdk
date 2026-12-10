//! Shared x86 KolibriOS window, event, and object-library boundary.
#![allow(dead_code)] // Standalone builds use only some of these bindings.

use core::ffi::{CStr, c_char};

core::arch::global_asm!(include_str!("syscall.s"));

unsafe extern "C" {
    fn __kolibrios_abi_call(a: u32, b: u32, c: u32, d: u32, s: u32, i: u32) -> u32;
}

macro_rules! syscall {
    ($fn:ident($($arg:ident: $ty:ty),*) -> $ret:ty, $symbol:literal, $($reg:expr),+ $(,)?) => {
        /// # Safety
        /// Follow KolibriOS's syscall contract, including any pointer/buffer
        /// requirements and the register packing expected by the OS.
        #[unsafe(export_name = $symbol)]
        pub unsafe extern "C" fn $fn($($arg: $ty),*) -> $ret {
            unsafe { __kolibrios_abi_call($($reg),+) as $ret }
        }
    };
    ($fn:ident($($arg:ident: $ty:ty),*), $symbol:literal, $($reg:expr),+ $(,)?) => {
        /// # Safety
        /// Follow KolibriOS's syscall contract, including any pointer/buffer
        /// requirements and the register packing expected by the OS.
        #[unsafe(export_name = $symbol)]
        pub unsafe extern "C" fn $fn($($arg: $ty),*) {
            unsafe { __kolibrios_abi_call($($reg),+) };
        }
    };
}

syscall!(define_window(x: u32, y: u32, flags: u32, style: u32, title: u32),
    "_define_window", 0, x, y, flags, style, title);
syscall!(put_pixel(x: u32, y: u32, color: u32), "_put_pixel", 1, x, y, color, 0, 0);
syscall!(pressed_key() -> u32, "_pressed_key", 2, 0, 0, 0, 0, 0);
syscall!(display_message(pos: u32, color: u32, message: u32, len: u32, background: u32),
    "_display_message", 4, pos, color, message, len, background);
syscall!(define_button(x: u32, y: u32, id: u32, color: u32),
    "_define_button", 8, x, y, id, color, 0);
syscall!(wait_event() -> u32, "_wait_event", 10, 0, 0, 0, 0, 0);
syscall!(start_window_draw(), "_start_window_draw", 12, 1, 0, 0, 0, 0);
syscall!(end_window_draw(), "_end_window_draw", 12, 2, 0, 0, 0, 0);
syscall!(get_button_id() -> u32, "_get_button_id", 17, 0, 0, 0, 0, 0);
syscall!(get_lang() -> u32, "_get_lang", 26, 5, 0, 0, 0, 0);
syscall!(set_event_mask(mask: u32) -> u32, "_set_event_mask", 40, mask, 0, 0, 0, 0);
syscall!(load_dll(name: *const u8) -> *const u32, "_load_dll", 68, 19, name as u32, 0, 0, 0);

#[repr(C)]
struct Export {
    name: *const c_char,
    address: *const (),
}

/// The export table of a loaded KolibriOS COFF object.
pub struct Object(*const Export);

impl Object {
    /// # Safety
    /// The process heap must be initialized. Only load a trusted library with
    /// valid, terminated export names and a valid export table.
    pub unsafe fn load(name: &CStr) -> Result<Self, &'static str> {
        let table = unsafe { load_dll(name.as_ptr().cast()) }.cast::<Export>();
        if table.is_null() || table.addr() == usize::MAX {
            return Err("Library load error");
        }
        Ok(Self(table))
    }

    /// Look up an export without assuming its signature or calling convention.
    pub fn get_func(&self, name: &CStr) -> Result<*const (), &'static str> {
        let mut row = self.0;
        loop {
            let item = unsafe { &*row };
            if item.name.is_null() {
                return Err("Function not found");
            }
            if unsafe { CStr::from_ptr(item.name) } == name {
                return (!item.address.is_null())
                    .then_some(item.address)
                    .ok_or("Function address is null");
            }
            row = unsafe { row.add(1) };
        }
    }
}

type Init = unsafe extern "stdcall" fn(u32, u32, u32, u32, *const u8);
type Gets = unsafe extern "stdcall" fn(*mut u8, u32) -> *mut u8;
type Write = unsafe extern "stdcall" fn(*const u8, u32);
type Exit = unsafe extern "stdcall" fn(u32);

/// Shared bindings to console.obj, independent of Rust's allocator and std.
pub struct ConsoleBindings {
    init: Init,
    gets: Gets,
    write: Write,
    exit: Exit,
}

impl ConsoleBindings {
    /// # Safety
    /// The heap must be initialized and the library must implement the
    /// stock console.obj ABI at the named exports.
    pub unsafe fn load(path: &CStr) -> Result<Self, &'static str> {
        let object = unsafe { Object::load(path)? };
        unsafe {
            Ok(Self {
                init: core::mem::transmute::<*const (), Init>(object.get_func(c"con_init")?),
                gets: core::mem::transmute::<*const (), Gets>(object.get_func(c"con_gets")?),
                write: core::mem::transmute::<*const (), Write>(object.get_func(c"con_write_string")?),
                exit: core::mem::transmute::<*const (), Exit>(object.get_func(c"con_exit")?),
            })
        }
    }

    pub fn init(&self, width: u32, height: u32, buffer_width: u32, buffer_height: u32, title: &CStr) {
        unsafe { (self.init)(width, height, buffer_width, buffer_height, title.as_ptr().cast()) };
    }

    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> Option<&'a [u8]> {
        if buffer.len() < 2 {
            return None;
        }
        buffer.fill(0);
        if unsafe { (self.gets)(buffer.as_mut_ptr(), buffer.len() as u32) }.is_null() {
            return None;
        }
        let length = buffer.iter().position(|&b| b == 0)?;
        Some(&buffer[..length])
    }

    pub fn write_bytes(&self, bytes: &[u8]) {
        if !bytes.is_empty() {
            unsafe { (self.write)(bytes.as_ptr(), bytes.len() as u32) };
        }
    }

    pub fn exit(&self, close_window: bool) {
        unsafe { (self.exit)(u32::from(close_window)) };
    }
}
