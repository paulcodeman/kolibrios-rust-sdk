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
    const LINKED: &str = "/tmp0/1/QUOTED.KEX";
    // These are actual linker operands, not source names or application data.
    const ENTRY: &str = "/tmp0/1/Объект O'Brien.o";
    const MISSING: &str = "/tmp0/1/Нет O'Brien.o";
    assert!(!Path::new(OUTPUT).exists());
    fs::write(SOURCE, "fn main() {}\n").unwrap();
    // The guest loader caps the outer command at 255 bytes. Rustc argfiles
    // use one literal argument per line, not GNU linker response quoting.
    // The guest's fs::copy only accepts RAM-volume source paths.
    let entry = fs::read("/hd0/1/ENTRY.O").unwrap();
    fs::write(ENTRY, &entry).unwrap();
    assert_eq!(fs::read(ENTRY).unwrap(), entry);
    assert!(!Path::new(MISSING).exists());
    let entry_arg = format!("-Clink-arg={ENTRY}");
    let missing_arg = format!("-Clink-arg={MISSING}");
    let mut args = vec![
        "-Zunstable-options", "-Zcodegen-backend=llvm",
        "--target", "/hd0/1/i686-unknown-kolibrios.json",
        "--sysroot", "/hd0/1/SYSROOT", "--edition=2024",
        "--crate-name", "link_diagnostic", "-Copt-level=1", "-Ccodegen-units=1",
        "-Clto=off", "-Cembed-bitcode=no", "--emit=link", "-Clinker-flavor=ld.lld",
        "-Clinker=/hd0/1/KOSLD.KEX", "-Clink-arg=-T/hd0/1/RUSTAPP.LD",
        &entry_arg, SOURCE, "-o", LINKED,
    ];
    // They add real linker arguments beyond the 255-byte loader limit,
    // so the normal rustc launcher must retry via a GNU response file.
    let search: Vec<_> = (0..16).map(|i| format!("-Clink-arg=-L/tmp0/1/Длинный путь {i:02}")).collect();
    assert!(search.iter().map(|arg| arg.strip_prefix("-Clink-arg=").unwrap().len()).sum::<usize>() > 255);
    let source_index = args.len() - 3;
    args.splice(source_index..source_index, search.iter().map(String::as_str));
    const ARGFILE: &str = "/tmp0/1/LINKERR.ARG";
    fs::write(ARGFILE, args.join("\n")).unwrap();
    let linked = Command::new(RUSTC).arg(format!("@{ARGFILE}")).output().unwrap();
    assert_eq!(linked.status.code(), Some(0), "{linked:?}");
    assert!(linked.stdout.is_empty() && linked.stderr.is_empty());
    let image = fs::read(LINKED).unwrap();
    assert!(image.starts_with(b"MENUET01"));
    assert_eq!(Command::new(LINKED).output().unwrap().status.code(), Some(0));

    // Repeat the same rustc invocation with its output still on disk.
    // KOSLD must reject it without changing the existing executable.
    let repeat = Command::new(RUSTC).arg(format!("@{ARGFILE}")).output().unwrap();
    assert_eq!(repeat.status.code(), Some(1), "{repeat:?}");
    assert!(repeat.stdout.is_empty());
    let diagnostic = String::from_utf8_lossy(&repeat.stderr);
    assert!(diagnostic.contains("KOSLD: OUTPUT NOT AVAILABLE"), "{diagnostic}");
    assert_eq!(fs::read(LINKED).unwrap(), image);

    *args.last_mut().unwrap() = OUTPUT;
    args.push(&missing_arg);
    fs::write(ARGFILE, args.join("\n")).unwrap();
    let link = Command::new(RUSTC).arg(format!("@{ARGFILE}")).output().unwrap();
    assert_eq!(link.status.code(), Some(1));
    assert!(link.stdout.is_empty());
    let diagnostic = String::from_utf8_lossy(&link.stderr);
    assert!(diagnostic.contains(&format!("cannot open {MISSING}")), "{diagnostic}");
    assert!(diagnostic.contains("KOSLD: LINK FAILED"), "{diagnostic}");
    assert!(!Path::new(OUTPUT).exists());
    println!("UPSTREAM LINKER RESPONSE: PASS");
    println!("UPSTREAM DRIVER CLI: PASS");
}
