use std::{fs, io, path::Path, process::{Command, Stdio}};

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

    // Use real operands whose encoding exceeds the stock loader limit.
    // The failed launch must not start LLD or produce an output.
    let mut args = vec!["-o".to_owned(), GOOD.to_owned(), "-T".to_owned(), SCRIPT.to_owned()];
    for index in 0..15 {
        args.push("-L".to_owned());
        args.push(format!("/hd0/1/search path {index:02}"));
    }
    args.push(OBJECT.to_owned());
    assert!(args.iter().map(|arg| arg.len() + 1).sum::<usize>() > 255);
    let oversize = Command::new(LINKER)
        .args(&args).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().err().expect("oversize direct spawn must fail");
    assert_eq!(oversize.kind(), io::ErrorKind::ArgumentListTooLong);
    let oversize = Command::new(LINKER).args(&args).output().unwrap_err();
    assert_eq!(oversize.kind(), io::ErrorKind::ArgumentListTooLong);
    assert!(!fs::exists(GOOD).unwrap());

    // Retry those exact operands through the GNU response-file path.
    let mut response = String::new();
    for arg in &args {
        for c in arg.chars() {
            if matches!(c, '\\' | ' ' | '\'' | '"') {
                response.push('\\');
            }
            response.push(c);
        }
        response.push('\n');
    }
    fs::write(JOB, response).unwrap();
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

    // This is the outer argv built by rustc's standard LLD retry, not
    // a bare @file (which the pre-existing cases still test).
    let upstream = "/tmp0/1/UPSTREAM.KEX";
    write_job(upstream, OBJECT, "");
    let output = Command::new(LINKER)
        .env_clear().env("LC_ALL", "C")
        .args(["-flavor", "gnu", &job]).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    assert_eq!(check_kex(upstream), original);
    println!("KOSLD UPSTREAM RESPONSE ARGV: PASS");
    let payload = "/hd0/1/PAYLOAD.O";
    let automatic = "/tmp0/1/DEFAULT.KEX";
    let response = "/tmp0/1/DEFAULT-RSP.KEX";
    let no_layout = "/tmp0/1/NO-LAYOUT.KEX";
    let output = Command::new(LINKER)
        .env_clear().args(["-flavor", "gnu", "-o", automatic, payload])
        .output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    let automatic_image = check_kex(automatic);
    // A one-argument response is still an explicitly laid out manual job.
    let opts = format!("-o\n{no_layout}\n{payload}\n");
    fs::write(JOB, &opts).unwrap();
    let no = Command::new(LINKER).env_clear().arg(&job).output().unwrap();
    assert_eq!(no.status.code(), Some(1));
    assert_eq!(no.stderr, b"KOSLD: INVALID JOB\n");
    assert!(!Path::new(no_layout).exists());
    // Same paths in the GNU compiler syntax, above the loader's argv limit.
    let opts = format!("-o\n{response}\n{}\n{payload}\n", " ".repeat(260));
    fs::write(JOB, &opts).unwrap();
    let output = Command::new(LINKER)
        .env_clear().args(["-flavor", "gnu", &job]).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    assert_eq!(check_kex(response), automatic_image);
    println!("KOSLD BUNDLED LAYOUT: PASS");


    // The usual short argv path uses the same real LLD, without a wrapper.
    let direct = "/tmp0/1/DIRECT.KEX";
    let args = ["-flavor", "gnu", "-o", direct, "-T", SCRIPT, OBJECT];
    let ok = Command::new(LINKER).env_clear().args(args).output().unwrap();
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");
    assert!(ok.stdout.is_empty() && ok.stderr.is_empty());
    assert_eq!(check_kex(direct), original);

    let stale = Command::new(LINKER).env_clear().args(args).output().unwrap();
    assert_eq!(stale.status.code(), Some(1));
    assert_eq!(stale.stderr, b"KOSLD: OUTPUT NOT AVAILABLE\n");
    assert_eq!(check_kex(direct), original);

    let bad = Command::new(LINKER).env_clear()
        .args(["-o", BAD, "-T", SCRIPT, MISSING]).output().unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(bad.stdout.is_empty());
    let diag = String::from_utf8_lossy(&bad.stderr);
    assert!(diag.contains("MISSING.O") && diag.contains("KOSLD: LINK FAILED"), "{diag}");
    assert!(!fs::exists(BAD).unwrap());
    let race = "/tmp0/1/RACE.KEX";
    let args = ["-o", race, "-T", SCRIPT, OBJECT];
    // Explicit context selects the SDK argv startup even with inherited
    // stdio. Bare spawn uses KOSLD's legacy one-job status entry.
    let spawn = || Command::new(LINKER).env_clear()
        .env("KOSLD_STOCK_TEST", "concurrent direct argv").args(args).spawn().unwrap();
    let mut left = spawn();
    let mut right = spawn();
    let ids = [left.id(), right.id()];
    assert_ne!(ids[0], ids[1]);
    let mut codes = [left.wait().unwrap().code(), right.wait().unwrap().code()];
    codes.sort();
    assert_eq!(codes, [Some(0), Some(1)]);
    assert_eq!(check_kex(race), original);
    for id in ids {
        assert!(!fs::exists(format!("/tmp0/1/.kosld-{id:08x}.tmp")).unwrap());
    }
    println!("KOSLD DIRECT ARGV: PASS");

    // A status-only launch still takes the legacy path; this line-oriented
    // manual job keeps literal spaces/apostrophes and uses no C++ capture.
    let legacy = "/tmp0/1/old job.lst";
    fs::write(legacy, format!("{OLD}\n{SCRIPT}\n{OBJECT}\n")).unwrap();
    let status = Command::new(LINKER).env_clear().arg(legacy).status().unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(check_kex(OLD), original);
    println!("KOSLD LONG ARGV: PASS");
    println!("KOSLD STOCK: PASS");
    // All behavior above is checked before exporting the exact receipt to
    // the fresh guest disk. The board remains useful for diagnostics, not
    // a source of verdicts vulnerable to clipping or OCR substitutions.
    fs::write("/hd0/1/KOSLD.OK", concat!(
        "KOSLD UPSTREAM RESPONSE ARGV: PASS\n",
        "KOSLD BUNDLED LAYOUT: PASS\n",
        "KOSLD DIRECT ARGV: PASS\n",
        "KOSLD LONG ARGV: PASS\n",
        "KOSLD STOCK: PASS\n",
    )).unwrap();
}
