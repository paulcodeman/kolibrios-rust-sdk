//! Checks a separate, unchanged upstream CSV KEX through stock guest std.
use std::process::Command;

fn main() {
    const CSV: &str = "/hd0/1/CSV.KEX";
    let good = Command::new(CSV).arg("/hd0/1/Русский файл.csv").output().unwrap();
    assert_eq!(good.status.code(), Some(0));
    assert!(good.stderr.is_empty());
    assert_eq!(
        good.stdout,
        "StringRecord([\"0007\", \"Телефон, X20\", \"line \\\"one\\\"\\r\\nline two\"])\n".as_bytes(),
    );
    let missing = Command::new(CSV).arg("/hd0/1/ABSENT.CSV").output().unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stderr.is_empty() && !missing.stdout.is_empty());

    let ragged = Command::new(CSV).arg("/hd0/1/RAGGED.CSV").output().unwrap();
    assert_eq!(ragged.status.code(), Some(1));
    assert!(ragged.stderr.is_empty());
    let ragged = String::from_utf8(ragged.stdout).unwrap();
    assert!(ragged.contains("found record with 1 fields"));
    assert!(ragged.contains("previous record has 2 fields"));
    println!("UPSTREAM CSV GUEST: PASS");
}
