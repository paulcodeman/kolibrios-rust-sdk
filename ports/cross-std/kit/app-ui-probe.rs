use std::io::{self, BufRead, Write};

#[path = "../../../crates/kolibrios-app-ui/src/lib.rs"]
mod app_ui;

fn main() -> io::Result<()> {
    let console = app_ui::SystemConsole::open(c"UI std streams")?;
    let mut line = Vec::new();
    writeln!(console.output(), "Type z and press Enter.")?;
    console.input().read_until(b'\n', &mut line)?;
    assert_eq!(line, b"z\n");
    writeln!(console.output(), "Console streams OK")?;
    drop(console);

    let result = app_ui::run(|activated| {
        if activated {
            println!("KOLIBRI APP UI: PASS");
            // Stop the example immediately after the native button callback.
            return Err(io::Error::other("test complete"));
        }
        app_ui::render(app_ui::View {
            title: c"Rust UI proof",
            size: (250, 140),
            lines: &["Click the native button"],
            action: "Test",
            background: 0xffffff,
            foreground: 0,
            accent: 0x5080c0,
            action_text: 0xffffff,
        })
    });
    match result {
        Err(err) if err.to_string() == "test complete" => Ok(()),
        _ => Err(io::Error::other("native button was not activated")),
    }
}
