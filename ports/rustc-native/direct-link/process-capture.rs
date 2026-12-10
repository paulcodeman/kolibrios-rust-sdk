#![feature(kolibrios_process)]

use std::io::{Read, Write};
use std::os::kolibrios::process::run_capture_kex;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("child") {
        assert_eq!(std::io::stdin().read(&mut [0]).unwrap(), 0);
        let mut out = std::io::stdout().lock();
        let mut err = std::io::stderr().lock();
        for n in 0..53 {
            out.write_all(&[n, b'o', 0].repeat(83)).unwrap();
            err.write_all(&[n, b'e', 0xff].repeat(71)).unwrap();
        }
        out.flush().unwrap();
        err.flush().unwrap();
        drop(out);
        drop(err);
        std::process::exit(37);
    }
    let exe = std::env::current_exe().unwrap();
    let result = run_capture_kex(exe.to_str().unwrap(), "child").unwrap();
    let mut expected_out = Vec::new();
    let mut expected_err = Vec::new();
    for n in 0..53 {
        expected_out.extend([n, b'o', 0].repeat(83));
        expected_err.extend([n, b'e', 0xff].repeat(71));
    }
    assert_eq!(result.code, 37);
    assert_eq!(result.stdout, expected_out);
    assert_eq!(result.stderr, expected_err);
    println!("KOLIBRI PROCESS CAPTURE: PASS");
}
