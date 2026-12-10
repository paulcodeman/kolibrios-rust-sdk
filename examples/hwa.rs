//! Open a real KolibriOS window and count button presses.
mod support;
use support::{button, draw, events, language, text, Event, CLOSE};

const COUNTER: u32 = 42;

fn main() {
    let mut presses = 0u32;
    let language = language();
    let redraw = |presses| {
        let count = match language {
            3 => format!("Taste gedrückt: {presses} mal"),
            4 => format!("Кнопка нажата: {presses} раз"),
            5 => format!("Bouton pressé : {presses} fois"),
            _ => format!("Button pressed: {presses} times"),
        };
        draw(c"Hey Kolibri", (300, 180), 0xffffff, || {
            text(10, 10, 0x662222, "Hello from Rust!");
            text(10, 30, 0, &count);
            button(10, 65, 110, 22, COUNTER, 0x80ff80);
            text(17, 71, 0, "Count +1");
        });
    };
    redraw(presses);
    for event in events() {
        match event {
            Event::Redraw => redraw(presses),
            Event::Button(CLOSE) => break,
            Event::Button(COUNTER) => {
                presses = presses.saturating_add(1);
                redraw(presses);
            }
            _ => {}
        }
    }
}
