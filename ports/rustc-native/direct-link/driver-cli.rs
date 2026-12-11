//! Exercise the standard compiler driver in a real guest through Command.
use std::{fs, path::Path, process::Command};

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
    const SOURCE: &str = "/tmp0/1/diag O'Brien.rs";
    const OUTPUT: &str = "/tmp0/1/BADLINK.KEX";
    assert!(!Path::new(OUTPUT).exists());
    fs::write(SOURCE, "fn main() {}\n").unwrap();
    // The guest loader caps the outer command at 255 bytes. Rustc argfiles
    // use one literal argument per line, not GNU linker response quoting.
    let args = [
        "-Zunstable-options", "-Zcodegen-backend=llvm",
        "--target", "/hd0/1/i686-unknown-kolibrios.json",
        "--sysroot", "/hd0/1/SYSROOT", "--edition=2024",
        "--crate-name", "link_diagnostic", "-Copt-level=1", "-Ccodegen-units=1",
        "-Clto=off", "-Cembed-bitcode=no", "--emit=link", "-Clinker-flavor=ld.lld",
        "-Clinker=/hd0/1/KOSLD.KEX", "-Clink-arg=-T/hd0/1/RUSTAPP.LD",
        "-Clink-arg=/hd0/1/ENTRY.O", "-Clink-arg=/hd0/1/ABSENT-LINK-INPUT.o",
        SOURCE, "-o", OUTPUT,
    ];
    const ARGFILE: &str = "/tmp0/1/LINKERR.ARG";
    fs::write(ARGFILE, args.join("\n")).unwrap();
    let link = Command::new(RUSTC).arg(format!("@{ARGFILE}")).output().unwrap();
    assert_eq!(link.status.code(), Some(1));
    assert!(link.stdout.is_empty());
    let diagnostic = String::from_utf8_lossy(&link.stderr);
    assert!(diagnostic.contains("cannot open /hd0/1/ABSENT-LINK-INPUT.o"), "{diagnostic}");
    assert!(diagnostic.contains("KOSLD: LINK FAILED"), "{diagnostic}");
    assert!(!Path::new(OUTPUT).exists());
    println!("UPSTREAM DRIVER CLI: PASS");
}
