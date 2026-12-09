#![no_std]
#![no_main]

#[path = "../ports/wc/logic.rs"]
mod logic;

use core::fmt::Write;
use kos::{dll::Console, fs::FileReader, launch};

#[no_mangle]
pub extern "C" fn kol_main() {
    let mut console = Console::import(None).expect("console.obj");
    console.init(u32::MAX, u32::MAX, u32::MAX, u32::MAX, c"Rust tiny-wc");
    match launch::parameters() {
        // A known stock path makes double-clicking the demo useful, too.
        Some(raw) => {
            let path = if raw.to_bytes().is_empty() {
                c"/sys/settings/autorun.dat"
            } else {
                raw
            };
            if path.to_str().is_err() {
                let _ = writeln!(console, "Pass a UTF-8 filename (ASCII is portable).");
            } else {
                let mut file = FileReader::new(path);
                match logic::count(|buffer| file.read(buffer)) {
                    Ok(total) => {
                        let _ = writeln!(
                            console, "Lines: {}  Words: {}  Bytes: {}",
                            total.lines, total.words, total.bytes
                        );
                    }
                    Err(error) => {
                        let _ = writeln!(console, "Read failed: {error:?}");
                    }
                }
            }
        }
        None => {
            let _ = writeln!(console, "Launch parameters are not NUL-terminated.");
        }
    }
    console.exit(false);
}
