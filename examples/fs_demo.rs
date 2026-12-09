#![no_std]
#![no_main]

use kos::{dll::Console, fs::read_at};

#[no_mangle]
pub extern "C" fn kol_main() {
    let console = Console::import(None).expect("console.obj");
    console.init(u32::MAX, u32::MAX, u32::MAX, u32::MAX, c"Rust file demo");
    let mut buffer = [0; 256];
    // This file ships in the boot image used for the example.
    match read_at(c"/sys/settings/autorun.dat", 0, &mut buffer) {
        Ok(len) if len > 0 => console.write_string("File read OK"),
        Ok(_) => console.write_string("File is empty"),
        Err(_) => console.write_string("File read failed: /sys/settings/autorun.dat"),
    }
    console.exit(false);
}
