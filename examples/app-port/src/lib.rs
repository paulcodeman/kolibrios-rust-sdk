//! A small portable boundary for the examples; application state lives outside it.
#![allow(dead_code)] // Standalone examples select only the API they use.

use std::{ffi::CStr, io};

#[cfg(target_os = "kolibrios")]
mod kolibri;
#[cfg(not(target_os = "kolibrios"))]
mod terminal;

#[cfg(target_os = "kolibrios")]
use kolibri as platform;
#[cfg(not(target_os = "kolibrios"))]
use terminal as platform;

pub struct Console(platform::Console);

impl Console {
    pub fn open(title: &CStr) -> io::Result<Self> {
        platform::Console::open(title).map(Self)
    }

    pub fn read_line<'a>(&self, buffer: &'a mut [u8]) -> io::Result<Option<&'a [u8]>> {
        self.0.read_line(buffer)
    }

    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        self.0.write(bytes)
    }
}


/// A minimal view model. Desktop terminals display the same text and actions;
/// only KolibriOS draws the window in its native GUI.
pub struct View<'a> {
    pub title: &'a CStr,
    pub size: (u16, u16),
    pub lines: &'a [&'a str],
    pub action: &'a str,
    pub background: u32,
    pub foreground: u32,
    pub accent: u32,
    pub action_text: u32,
}

pub enum Action {
    Activate,
    Redraw,
    Quit,
}


pub fn language() -> u32 {
    platform::language()
}

/// Run one portable state machine. Window repaint never changes app state.
pub fn run(mut view: impl FnMut(bool) -> io::Result<()>) -> io::Result<()> {
    view(false)?;
    for event in platform::events() {
        match event? {
            Action::Activate => view(true)?,
            Action::Redraw => view(false)?,
            Action::Quit => break,
        }
    }
    Ok(())
}

pub fn render(view: View<'_>) -> io::Result<()> {
    platform::render(view)
}
