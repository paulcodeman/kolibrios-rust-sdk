#![allow(dead_code)] // Each standalone example uses only part of this module.

use super::{Action, View};
use std::{ffi::CStr, io};

#[cfg(feature = "cargo-abi")]
use kolibrios_abi as abi;
#[cfg(not(feature = "cargo-abi"))]
#[path = "../../../crates/kolibrios-abi/src/native.rs"]
mod abi;

const CLOSE: u32 = 1;
const ACTIVATE: u32 = 42;

pub fn events() -> impl Iterator<Item = io::Result<Action>> {
    // Listen only for redraw and button events; there is no key queue to drain.
    unsafe { abi::set_event_mask(0b101) };
    std::iter::from_fn(|| loop {
        match unsafe { abi::wait_event() } {
            1 => return Some(Ok(Action::Redraw)),
            3 => {
                let button = unsafe { abi::get_button_id() };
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
        abi::start_window_draw();
        // Fixed themed window; use client coordinates and a NUL-terminated title.
        abi::define_window(pair(50, size.0), pair(50, size.1),
            background | 0x3400_0000, 0, title.as_ptr() as u32);
    }
    redraw();
    unsafe { abi::end_window_draw() };
}

fn pair(a: u16, b: u16) -> u32 { (u32::from(a) << 16) | u32::from(b) }

fn text(x: u16, y: u16, color: u32, content: &str) {
    // UTF-8, length supplied explicitly rather than a C string.
    unsafe { abi::display_message(pair(x, y), color | 0x3000_0000,
        content.as_ptr() as u32, content.len() as u32, 0) };
}

fn button(x: u16, y: u16, width: u16, height: u16, id: u32, color: u32) {
    unsafe { abi::define_button(pair(x, width), pair(y, height), id, color) };
}

pub fn language() -> u32 {
    unsafe { abi::get_lang() }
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

pub struct Console(abi::ConsoleBindings);

impl Console {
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

    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> io::Result<Option<&'a [u8]>> {
        Ok(self.0.read_line(buffer))
    }

    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        self.0.write_bytes(bytes);
        Ok(())
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        self.0.exit(false);
    }
}
