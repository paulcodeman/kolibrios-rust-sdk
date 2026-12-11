//! Exercise the standard compiler driver in a real guest through Command.
use std::process::Command;

fn main() {
    const RUSTC: &str = "/hd0/1/RUSTC.KEX";

    let version = Command::new(RUSTC).arg("--version").output().unwrap();
    assert_eq!(version.status.code(), Some(0));
    assert!(version.stderr.is_empty());
    assert!(String::from_utf8(version.stdout).unwrap().starts_with("rustc 1."));

    let usage = Command::new(RUSTC).output().unwrap();
    assert_eq!(usage.status.code(), Some(0));
    assert!(usage.stderr.is_empty());
    let usage = String::from_utf8(usage.stdout).unwrap();
    assert!(usage.lines().any(|line| line.starts_with("Usage: rustc")));

    let error = Command::new(RUSTC).arg("--definitely-not-a-rustc-option").output().unwrap();
    assert_eq!(error.status.code(), Some(1));
    assert!(error.stdout.is_empty());
    assert!(String::from_utf8(error.stderr).unwrap().contains("Unrecognized option"));

    let root = Command::new(RUSTC).arg("--print=sysroot").current_dir("/tmp0/1").output().unwrap();
    assert_eq!(root.status.code(), Some(0));
    assert!(root.stderr.is_empty());
    assert!(String::from_utf8(root.stdout).unwrap().trim().eq_ignore_ascii_case("/hd0/1/SYSROOT"));
    println!("UPSTREAM DRIVER CLI: PASS");
}
