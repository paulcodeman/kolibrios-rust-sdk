//! The same message goes to console.obj on KolibriOS, stdout on desktops.
#[path = "app-port/src/lib.rs"]
mod app_port;
use app_port::Console;

fn main() -> std::io::Result<()> {
    Console::open(c"Rust console")?.write(b"Hi from Rust!\n")
}
