#![feature(kolibrios_process)]

use std::io::Read;
use std::os::kolibrios::process::run_status_kex;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Some(mode) = args.first() {
        assert_eq!(&args[1..], &["путь с пробелами", ""]);
        assert_eq!(std::io::stdin().read(&mut [0]).unwrap(), 0);
        if mode == "explicit" {
            std::process::exit(37);
        }
        assert_eq!(mode, "return");
        return ExitCode::from(23);
    }
    let exe = std::env::current_exe().unwrap();
    let exe = exe.to_str().unwrap();
    for (mode, code) in [("explicit", 37), ("return", 23)] {
        let args = format!("{mode} \"путь с пробелами\" \"\"");
        assert_eq!(run_status_kex(exe, &args).unwrap(), code);
    }
    assert_eq!(run_status_kex(exe, "\"unterminated").unwrap(), 2);
    assert!(run_status_kex("/hd0/1/MISSING.KEX", "").is_err());
    assert_eq!(
        run_status_kex(exe, &"x".repeat(256)).unwrap_err().kind(),
        std::io::ErrorKind::ArgumentListTooLong,
    );
    println!("KOLIBRI PROCESS STATUS: PASS");
    ExitCode::SUCCESS
}
