//! Exercise the standard compiler driver in a real guest through Command.
use std::{fs, path::Path, process::Command};

const LINKER: &str = "/tmp0/1/KOSLD.KEX";

fn stage_linker() {
    // Stock IDE executable loading is slow under TCG. Keep the package on IDE
    // but run the repeated driver cases with a byte-checked RAM-disk copy.
    // The standalone linker and minigrep still exercise the packaged IDE path.
    assert!(!Path::new(LINKER).exists());
    let linker = fs::read("/hd0/1/KOSLD.KEX").unwrap();
    fs::write(LINKER, &linker).unwrap();
    assert_eq!(fs::read(LINKER).unwrap(), linker);
}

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
    let spec = Command::new(RUSTC).args(["-Zunstable-options", "--print=target-spec-json"])
        .output().unwrap();
    assert!(spec.status.success() && spec.stderr.is_empty());
    let named = Command::new(RUSTC)
        .args(["-Zunstable-options", "--print=target-spec-json", "--target", "i686-unknown-kolibrios"])
        .output().unwrap();
    assert!(named.status.success() && named.stderr.is_empty());
    assert_eq!(spec.stdout, named.stdout);
    fs::write("/hd0/1/SPEC.JSON", spec.stdout).unwrap();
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
    stage_linker();
    let linker_arg = format!("-Clinker={LINKER}");
    let entry_arg = format!("-Clink-arg={ENTRY}");
    let missing_arg = format!("-Clink-arg={MISSING}");
    let mut args = vec![
        "-Zunstable-options", "-Zcodegen-backend=llvm",
        "--sysroot", "/hd0/1/SYSROOT", "--edition=2024",
        "--crate-name", "link_diagnostic", "-Copt-level=1", "-Ccodegen-units=1",
        "-Clto=off", "-Cembed-bitcode=no", "--emit=link", "-Clinker-flavor=ld.lld",
        &linker_arg, "-Clink-arg=-T/hd0/1/RUSTAPP.LD",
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
    verify_archive_publication(RUSTC);
    verify_fatal_codegen(RUSTC);
    println!("UPSTREAM DRIVER CLI: PASS");
}

fn verify_archive_publication(rustc: &str) {
    let linker_arg = format!("-Clinker={LINKER}");
    const A: &str = "/tmp0/1/ARCHIVE-A.RS";
    const B: &str = "/tmp0/1/ARCHIVE-B.RS";
    const MISSING: &str = "/tmp0/1/ARCHIVE-NOT-THERE.RS";
    const ARCHIVE: &str = "/tmp0/1/libarchive_probe.rlib";
    const ABSENT: &str = "/tmp0/1/libabsent_archive_probe.rlib";
    const APP: &str = "/tmp0/1/ARCHIVE-APP.RS";
    const KEX: &str = "/tmp0/1/ARCHIVE-APP.KEX";
    const RECEIPT: &str = "/hd0/1/ARCHIVE.OK";
    for path in [A, B, MISSING, ARCHIVE, ABSENT, APP, KEX, RECEIPT] {
        assert!(!Path::new(path).exists(), "unexpected prior fixture: {path}");
    }

    fs::write(A, "pub fn winner() -> i32 { 22 }\n").unwrap();
    fs::write(B, "pub fn winner() -> i32 { 33 }\n").unwrap();
    let common = [
        "-Zunstable-options", "-Zcodegen-backend=llvm",
        "--sysroot", "/hd0/1/SYSROOT", "--edition=2024",
        "-Copt-level=1", "-Ccodegen-units=1", "-Clto=off", "-Cembed-bitcode=no",
    ];
    let command = |argfile: &str, extra: &[&str]| {
        let args = common.into_iter().chain(extra.iter().copied()).collect::<Vec<_>>();
        fs::write(argfile, args.join("\n")).unwrap();
        let mut cmd = Command::new(rustc);
        cmd.arg(format!("@{argfile}"));
        // Select the SDK process context even when stdio is inherited.
        cmd.env("KOS_ARCHIVE_REGRESSION", "1");
        cmd
    };
    // Race publication of the final archive, not creation or cleanup of
    // identically named codegen objects. Keep the final -o shared.
    let archive = |argfile, input, output, workspace: &str| {
        assert!(!Path::new(workspace).exists());
        fs::create_dir(workspace).unwrap();
        let temps = format!("-Ztemps-dir={workspace}");
        command(argfile, &[&temps, "--crate-type=rlib", "--crate-name", "archive_probe",
            input, "-o", output])
    };

    let mut left = archive("/tmp0/1/ARC-A.ARG", A, ARCHIVE, "/tmp0/1/CGU-A").spawn().unwrap();
    let mut right = archive("/tmp0/1/ARC-B.ARG", B, ARCHIVE, "/tmp0/1/CGU-B").spawn().unwrap();
    let codes = (left.wait().unwrap().code(), right.wait().unwrap().code());
    let expected = match codes {
        (Some(0), Some(1)) => 22,
        (Some(1), Some(0)) => 33,
        _ => panic!("expected exactly one archive publisher, got {codes:?}"),
    };
    let winning_archive = fs::read(ARCHIVE).unwrap();
    assert!(winning_archive.starts_with(b"!<arch>\n"));

    let repeat = archive("/tmp0/1/ARC-OLD.ARG", if expected == 22 { B } else { A }, ARCHIVE, "/tmp0/1/CGU-OLD")
        .output().unwrap();
    assert_eq!(repeat.status.code(), Some(1));
    assert_eq!(fs::read(ARCHIVE).unwrap(), winning_archive);
    let absent = archive("/tmp0/1/ARC-MISS.ARG", MISSING, ABSENT, "/tmp0/1/CGU-MISS").output().unwrap();
    assert_eq!(absent.status.code(), Some(1));
    assert!(!Path::new(ABSENT).exists());

    fs::write(APP, "fn main() { std::process::exit(archive_probe::winner()); }\n").unwrap();
    let extern_arg = format!("archive_probe={ARCHIVE}");
    let linked = command("/tmp0/1/ARC-APP.ARG", &[
        "--crate-name", "archive_consumer", "--extern", &extern_arg,
        "--emit=link", "-Clinker-flavor=ld.lld", &linker_arg,
        "-Clink-arg=-T/hd0/1/RUSTAPP.LD", "-Clink-arg=/hd0/1/ENTRY.O", APP, "-o", KEX,
    ]).output().unwrap();
    assert_eq!(linked.status.code(), Some(0), "{linked:?}");
    assert!(fs::read(KEX).unwrap().starts_with(b"MENUET01"));
    assert_eq!(Command::new(KEX).output().unwrap().status.code(), Some(expected));
    // The host checks these exact bytes from the guest disk, not a screenshot.
    fs::write(RECEIPT, b"GUEST ARCHIVE PUBLICATION: PASS\n").unwrap();
}

fn verify_fatal_codegen(rustc: &str) {
    use std::process::Stdio;

    const SOURCE: &str = "/tmp0/1/LLVM-FATAL.RS";
    const RECEIPT: &str = "/hd0/1/LLVM.OK";
    const DIAGNOSTIC: &[u8] =
        b"rustc-LLVM ERROR: Must use fast (default) register allocator for unoptimized regalloc.\n";
    assert!(!Path::new(RECEIPT).exists());
    fs::write(SOURCE, "pub fn twice(x: i32) -> i32 { x + x }\nfn main() {}\n").unwrap();
    let common = [
        "-Zunstable-options", "-Zcodegen-backend=llvm",
        "--sysroot", "/hd0/1/SYSROOT", "--edition=2024",
        "--crate-name", "fatal_probe", "-Copt-level=0", "-Ccodegen-units=1",
        "-Clto=off", "-Cembed-bitcode=no", "--emit=obj", SOURCE, "-o",
    ];
    for (mode, file, piped) in [
        ("fast", "FAST", false),
        ("basic", "BASIC", false),
        ("greedy", "GREEDY", true),
        ("fast", "AFTER", false),
    ] {
        let path = format!("/tmp0/1/{file}.O");
        let argfile = format!("/tmp0/1/{file}.ARG");
        assert!(!Path::new(&path).exists());
        let option = format!("-Cllvm-args=-regalloc={mode}");
        let args = common.into_iter().chain([path.as_str(), option.as_str()]).collect::<Vec<_>>();
        fs::write(&argfile, args.join("\n")).unwrap();
        let mut command = Command::new(rustc);
        command.arg(format!("@{argfile}"));
        let output = if piped {
            command.stdout(Stdio::piped()).stderr(Stdio::piped())
                .spawn().unwrap().wait_with_output().unwrap()
        } else {
            command.output().unwrap()
        };
        assert!(output.stdout.is_empty(), "{output:?}");
        if mode == "fast" {
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert!(output.stderr.is_empty(), "{output:?}");
            let obj = fs::read(&path).unwrap();
            assert!(obj.starts_with(b"\x7fELF\x01\x01") && obj.get(18..20) == Some(&[3, 0]));
        } else {
            assert_eq!(output.status.code(), Some(101), "{output:?}");
            assert_eq!(output.stderr, DIAGNOSTIC);
            assert!(!Path::new(&path).exists());
        }
    }
    fs::write(RECEIPT, b"GUEST NATIVE LLVM FATAL: PASS\n").unwrap();
}
