use std::{fs, path::Path, process::Command};

const LINKER: &str = "/hd0/1/KOSLD.KEX";
const SCRIPT: &str = "/hd0/1/KEX.LD";
const OBJECT: &str = "/hd0/1/obj O'Brien.o";
const MISSING: &str = "/hd0/1/MISSING.O";
const JOB: &str = "/tmp0/1/job O'Brien.rsp";
const GOOD: &str = "/tmp0/1/KOSGOOD.KEX";
const BAD: &str = "/tmp0/1/KOSBAD.KEX";
const OLD: &str = "/tmp0/1/KOSOLD.KEX";

fn write_job(out: &str, input: &str, option: &str) {
    // Whitespace makes the actual response file exceed the stock 255-byte
    // loader parameter limit without introducing irrelevant LLD arguments.
    let job = format!("-o\n\"{out}\"\n-T\n\"{SCRIPT}\"\n{}\n{option}\n\"{input}\"\n", " ".repeat(260));
    assert!(job.len() > 255);
    fs::write(JOB, job).unwrap();
}

fn check_kex(path: &str) -> Vec<u8> {
    let bytes = fs::read(path).unwrap();
    assert!(bytes.len() > 36 && bytes.starts_with(b"MENUET01"));
    assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize, bytes.len());
    bytes
}

fn main() {
    for output in [GOOD, BAD, OLD] {
        assert!(!Path::new(output).exists());
    }
    let job = format!("@{JOB}");

    write_job(GOOD, OBJECT, "");
    let ok = Command::new(LINKER)
        .env("KOSLD_STOCK_TEST", "cooperative context")
        .arg(&job).output().unwrap();
    assert_eq!(ok.status.code(), Some(0), "{:?}", ok);
    assert!(ok.stdout.is_empty() && ok.stderr.is_empty());
    let original = check_kex(GOOD);

    let stale = Command::new(LINKER).env_clear().arg(&job).output().unwrap();
    assert_eq!(stale.status.code(), Some(1));
    assert_eq!(stale.stderr, b"KOSLD: OUTPUT NOT AVAILABLE\n");
    assert_eq!(check_kex(GOOD), original);

    write_job(BAD, MISSING, "");
    let bad = Command::new(LINKER).env_clear().arg(&job).output().unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(bad.stdout.is_empty());
    let diag = String::from_utf8_lossy(&bad.stderr);
    assert!(diag.contains("MISSING.O") && diag.contains("KOSLD: LINK FAILED"), "{diag}");
    assert!(!Path::new(BAD).exists());

    write_job(BAD, OBJECT, "--kosld-invalid-option");
    let invalid = Command::new(LINKER).env_clear().arg(&job).output().unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    assert_eq!(invalid.stderr, b"KOSLD: UNSUPPORTED ARG: --kosld-invalid-option\nKOSLD: INVALID JOB\n");
    assert!(!Path::new(BAD).exists());

    // A status-only launch still takes the legacy path; this line-oriented
    // manual job keeps literal spaces/apostrophes and uses no C++ capture.
    let legacy = "/tmp0/1/old job.lst";
    fs::write(legacy, format!("{OLD}\n{SCRIPT}\n{OBJECT}\n")).unwrap();
    let status = Command::new(LINKER).env_clear().arg(legacy).status().unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(check_kex(OLD), original);
    println!("KOSLD STOCK: PASS");
}
