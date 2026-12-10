#![allow(dead_code)] // Each standalone example uses only part of this module.

use super::{Action, View};
use std::{arch::global_asm, ffi::CStr, io};

global_asm!(include_str!("syscall.s"));

unsafe extern "C" {
    fn example_kos_call(a: u32, b: u32, c: u32, d: u32, s: u32, i: u32) -> u32;
}

const CLOSE: u32 = 1;
const ACTIVATE: u32 = 42;

pub fn events() -> impl Iterator<Item = io::Result<Action>> {
    // Listen only for redraw and button events; there is no key queue to drain.
    unsafe { example_kos_call(40, 0b101, 0, 0, 0, 0) };
    std::iter::from_fn(|| loop {
        match unsafe { example_kos_call(10, 0, 0, 0, 0, 0) } {
            1 => return Some(Ok(Action::Redraw)),
            3 => {
                let button = unsafe { example_kos_call(17, 0, 0, 0, 0, 0) };
                if button & 0xff == 0 {
                    match button >> 8 {
                        CLOSE => return Some(Ok(Action::Quit)),
                        ACTIVATE => return Some(Ok(Action::Activate)),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    })
}

fn draw(title: &CStr, size: (u16, u16), background: u32, redraw: impl FnOnce()) {
    unsafe {
        example_kos_call(12, 1, 0, 0, 0, 0);
        // Fixed themed window; use client coordinates and a NUL-terminated title.
        example_kos_call(0, pair(50, size.0), pair(50, size.1),
            background | 0x3400_0000, 0, title.as_ptr() as u32);
    }
    redraw();
    unsafe { example_kos_call(12, 2, 0, 0, 0, 0) };
}

fn pair(a: u16, b: u16) -> u32 { (u32::from(a) << 16) | u32::from(b) }

fn text(x: u16, y: u16, color: u32, content: &str) {
    // UTF-8, length supplied explicitly rather than a C string.
    unsafe { example_kos_call(4, pair(x, y), color | 0x3000_0000,
        content.as_ptr() as u32, content.len() as u32, 0) };
}

fn button(x: u16, y: u16, width: u16, height: u16, id: u32, color: u32) {
    unsafe { example_kos_call(8, pair(x, width), pair(y, height), id, color, 0) };
}

pub fn language() -> u32 {
    unsafe { example_kos_call(26, 5, 0, 0, 0, 0) }
}

pub fn render(view: View<'_>) -> io::Result<()> {
    draw(view.title, view.size, view.background, || {
        let mut y = 10;
        for line in view.lines {
            text(10, y, view.foreground, line);
            y += 22;
        }
        let y = y + 10;
        button(10, y, 112, 22, ACTIVATE, view.accent);
        text(17, y + 6, view.action_text, view.action);
    });
    Ok(())
}

#[repr(C)]
struct Export {
    name: *const std::ffi::c_char,
    address: *const (),
}

type Init = unsafe extern "stdcall" fn(u32, u32, u32, u32, *const u8);
type Gets = unsafe extern "stdcall" fn(*mut u8, u32) -> *mut u8;
type Write = unsafe extern "stdcall" fn(*const u8, u32);
type Exit = unsafe extern "stdcall" fn(u32);

pub struct Console {
    gets: Gets,
    write: Write,
    exit: Exit,
}

impl Console {
    pub fn open(title: &CStr) -> io::Result<Self> {
        // Use the std allocator to initialize the process heap before loading
        // console.obj. Calling the heap-init syscall here would bypass std's state.
        let mut heap = Vec::<u8>::new();
        heap.try_reserve_exact(1).map_err(|_| io::ErrorKind::OutOfMemory)?;
        std::hint::black_box(heap.as_ptr());

        let mut table = unsafe {
            example_kos_call(68, 19, c"/sys/lib/console.obj".as_ptr() as u32, 0, 0, 0)
        } as *const Export;
        if table.is_null() || table.addr() == usize::MAX {
            return Err(io::Error::other("Cannot load /sys/lib/console.obj"));
        }
        let (mut init, mut gets, mut write, mut exit) = (None, None, None, None);
        loop {
            // Syscall 68/19 gives a table of name/address pairs ending in a null name.
            let entry = unsafe { &*table };
            if entry.name.is_null() { break; }
            if !entry.address.is_null() {
                match unsafe { CStr::from_ptr(entry.name) }.to_bytes() {
                    b"con_init" => init = Some(entry.address),
                    b"con_gets" => gets = Some(entry.address),
                    b"con_write_string" => write = Some(entry.address),
                    b"con_exit" => exit = Some(entry.address),
                    _ => {}
                }
            }
            table = unsafe { table.add(1) };
        }
        let (Some(init), Some(gets), Some(write), Some(exit)) = (init, gets, write, exit) else {
            return Err(io::Error::other("console.obj is missing an export"));
        };
        // These are the documented stdcall signatures of the stock console.obj.
        unsafe {
            let init = std::mem::transmute::<*const (), Init>(init);
            init(u32::MAX, u32::MAX, u32::MAX, u32::MAX, title.as_ptr().cast());
            Ok(Self {
                gets: std::mem::transmute::<*const (), Gets>(gets),
                write: std::mem::transmute::<*const (), Write>(write),
                exit: std::mem::transmute::<*const (), Exit>(exit),
            })
        }
    }

    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> io::Result<Option<&'a [u8]>> {
        if buffer.len() < 2 { return Ok(None); }
        buffer.fill(0);
        if unsafe { (self.gets)(buffer.as_mut_ptr(), buffer.len() as u32) }.is_null() {
            return Ok(None);
        }
        Ok(buffer.iter().position(|&b| b == 0).map(|end| &buffer[..end]))
    }

    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        if !bytes.is_empty() {
            unsafe { (self.write)(bytes.as_ptr(), bytes.len() as u32) };
        }
        Ok(())
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        unsafe { (self.exit)(0) };
    }
}
