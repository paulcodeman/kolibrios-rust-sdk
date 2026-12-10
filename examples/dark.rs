//! Switch a real KolibriOS window between light and dark client palettes.
mod support;
use support::{button, draw, events, text, Event, CLOSE};

const TOGGLE: u32 = 42;

fn redraw(dark: bool) {
    let (background, foreground, accent, label) = if dark {
        (0x20232b, 0xf2f3f5, 0x59488a, "Light mode")
    } else {
        (0xffffff, 0x141619, 0x6353a1, "Dark mode")
    };
    draw(c"Dark Mode Demo", (340, 170), background, || {
        text(12, 16, foreground, "KolibriOS draws the window frame.");
        text(12, 36, foreground, "The app switches its client colors.");
        button(12, 68, 112, 22, TOGGLE, accent);
        text(20, 74, 0xffffff, label);
    });
}

fn main() {
    let mut dark = false;
    redraw(dark);
    for event in events() {
        match event {
            Event::Redraw => redraw(dark),
            Event::Button(CLOSE) => break,
            Event::Button(TOGGLE) => {
                dark = !dark;
                redraw(dark);
            }
            _ => {}
        }
    }
}
