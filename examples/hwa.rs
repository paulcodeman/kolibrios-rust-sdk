//! Localized button counter with no platform-specific application state.
#[path = "../crates/kolibrios-app-ui/src/lib.rs"]
mod app_ui;
use app_ui::View;

#[derive(Default)]
struct Counter(u32);

impl Counter {
    fn activate(&mut self) {
        self.0 = self.0.saturating_add(1);
    }

    fn label(&self, language: u32) -> String {
        let presses = self.0;
        match language {
            3 => format!("Taste gedrückt: {presses} mal"),
            4 => format!("Кнопка нажата: {presses} раз"),
            5 => format!("Bouton pressé : {presses} fois"),
            _ if presses == 1 => "Button pressed: 1 time".into(),
            _ => format!("Button pressed: {presses} times"),
        }
    }
}

fn main() -> std::io::Result<()> {
    let mut counter = Counter::default();
    let language = app_ui::language();
    app_ui::run(|activated| {
        if activated {
            counter.activate();
        }
        app_ui::render(View {
            title: c"Hey Kolibri",
            size: (300, 180),
            lines: &["Hello from Rust!", &counter.label(language)],
            action: "Count +1",
            background: 0xffffff,
            foreground: 0x141619,
            accent: 0x80ff80,
            action_text: 0,
        })
    })
}

#[test]
fn action_only_changes_the_count_once() {
    let mut counter = Counter::default();
    assert_eq!(counter.label(1), "Button pressed: 0 times");
    counter.activate();
    assert_eq!(counter.label(1), "Button pressed: 1 time");
    assert_eq!(counter.label(4), "Кнопка нажата: 1 раз");
}
