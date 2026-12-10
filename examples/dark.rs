//! A theme toggle: a native window on KolibriOS and a text view on desktops.
#[path = "../crates/kolibrios-app-ui/src/lib.rs"]
mod app_ui;
use app_ui::View;

fn main() -> std::io::Result<()> {
    let mut dark = false;
    app_ui::run(|activated| {
        if activated {
            dark = !dark;
        }
        let (status, background, foreground, accent, action) = if dark {
            ("Current theme: Dark", 0x20232b, 0xf2f3f5, 0x59488a, "Light mode")
        } else {
            ("Current theme: Light", 0xffffff, 0x141619, 0x6353a1, "Dark mode")
        };
        app_ui::render(View {
            title: c"Dark Mode Demo",
            size: (340, 170),
            lines: &[status, "The app switches its client colors."],
            action,
            background,
            foreground,
            accent,
            action_text: 0xffffff,
        })
    })
}
