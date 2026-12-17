#![feature(kolibrios_process)]

use std::io::{ErrorKind, Read};
use std::os::kolibrios::process::run_status_kex;
use std::process::{Command, ExitCode};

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
    let missing = "/hd0/1/MISSING.KEX";
    assert_eq!(std::fs::metadata(missing).unwrap_err().kind(), ErrorKind::NotFound);
    let failures = [
        run_status_kex(missing, "").unwrap_err(),
        Command::new(missing).status().unwrap_err(),
        Command::new(missing).spawn().unwrap_err(),
        Command::new(missing).output().unwrap_err(),
        Command::new(missing).env("KOS_PROCESS_TEST", "1").output().unwrap_err(),
    ];
    for err in failures {
        assert_eq!(err.kind(), ErrorKind::NotFound, "{err}");
        assert_eq!(err.to_string(), "child start failed (-5)");
    }

    let data = "/tmp0/1/RS17DATA.TXT";
    std::fs::write(data, b"not a KolibriOS executable").unwrap();
    let failure = Command::new(data).status().unwrap_err();
    std::fs::remove_file(data).unwrap();
    assert_ne!(failure.kind(), ErrorKind::NotFound, "{failure}");

    let status = Command::new(exe)
        .args(["explicit", "путь с пробелами", ""])
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(37));

    for (mode, code) in [("explicit", 37), ("return", 23)] {
        let args = format!("{mode} \"путь с пробелами\" \"\"");
        assert_eq!(run_status_kex(exe, &args).unwrap(), code);
    }
    assert_eq!(run_status_kex(exe, "\"unterminated").unwrap(), 2);
    assert_eq!(
        run_status_kex(exe, &"x".repeat(256)).unwrap_err().kind(),
        std::io::ErrorKind::ArgumentListTooLong,
    );
    println!("KOLIBRI PROCESS STATUS: PASS");
    ExitCode::SUCCESS
}
