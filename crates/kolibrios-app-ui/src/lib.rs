//! Native KolibriOS windows and consoles with a terminal view on desktop hosts.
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

#[cfg(target_os = "kolibrios")]
#[cfg_attr(not(feature = "cargo-abi"), allow(unused_imports))]
pub use kolibri::SystemConsole;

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

enum Action {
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
