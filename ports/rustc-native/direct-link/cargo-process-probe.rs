//! Run inside stock KolibriOS with a matching rustc and sysroot at /hd0/1.
use std::process::Command;

fn main() {
    let compiler = "/hd0/1/RUSTC.KEX";
    let version = Command::new(compiler).arg("-vV").output().unwrap();
    assert_eq!(version.status.code(), Some(0));
    assert!(version.stderr.is_empty());
    let version = String::from_utf8(version.stdout).unwrap();
    assert!(version.lines().any(|s| s == "host: i686-unknown-kolibrios"));
    assert!(version.lines().any(|s| s.starts_with("release: 1.")));
    println!("RUSTC VERSION CAPTURE: PASS");

    let failure = Command::new(compiler).arg("--definitely-not-a-rustc-option").output().unwrap();
    assert_eq!(failure.status.code(), Some(1));
    assert!(failure.stdout.is_empty());
    assert!(String::from_utf8(failure.stderr).unwrap().contains("Unrecognized option"));
    println!("RUSTC ERROR CAPTURE: PASS");

    // Cargo 0.102.0 target-info probe, with explicit target and sysroot
    // because this alpha portable kit is not system-installed.
    let target = Command::new(compiler).arg("@/hd0/1/CARGO.ARG").output().unwrap();
    let out = String::from_utf8(target.stdout).unwrap();
    let err = String::from_utf8(target.stderr).unwrap();
    if !target.status.success() {
        eprintln!("target probe failed ({}): {err}", target.status);
    }
    assert_eq!(target.status.code(), Some(0));
    assert!(out.lines().any(|s| s == "___.kex"));
    assert!(out.lines().any(|s| s.eq_ignore_ascii_case("/hd0/1/SYSROOT")));
    assert!(out.lines().any(|s| s == "target_os=\"kolibrios\""));
    assert!(!out.contains("unsupported crate type"));
    assert!(err.contains("unsupported crate type") || err.contains("dropping unsupported crate type"));
    println!("CARGO TARGET INFO CAPTURE: PASS");
}
