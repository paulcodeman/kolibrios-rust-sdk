mod check;
use core::arch::global_asm;
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{self, Write};

global_asm!(
    ".global _start",
    "_start:",
    "cld",
    "and esp, -16",
    "sub esp, 8",
    "push 0",
    "push 0",
    "call main",
    "mov eax, -1",
    "int 0x40",
    "ud2",
);

fn main() {
    println!("RUST STD: START");
    let values: Vec<u32> = (0..4096).collect();
    assert_eq!(values.iter().sum::<u32>(), 8386560);
    let aligned = Layout::from_size_align(31, 128).unwrap();
    unsafe {
        let p = System.alloc_zeroed(aligned);
        assert!(!p.is_null() && (p as usize) % 128 == 0);
        assert!(std::slice::from_raw_parts(p, 31).iter().all(|&b| b == 0));
        System.dealloc(p, aligned);
    }
    let bytes = std::fs::read("/sys/settings/autorun.dat").expect("read test file");
    assert!(bytes.starts_with(b"# Syntaxis is:"));
    assert!(bytes.len() > 1024);
    assert_eq!(std::fs::read("/sys/kolibri-std-no-such-fixture").unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(std::fs::OpenOptions::new().write(true).open("/sys/settings/autorun.dat").unwrap_err().kind(), io::ErrorKind::Unsupported);
    #[cfg(feature = "guest-write-test")]
    verify_writes();
    eprintln!("RUST STDERR: PASS");
    println!("RUST STD: PASS");
    let source = std::fs::read_to_string("/sys/LEXER.RS").unwrap();
    println!("RUSTC LEXER: PASS {} tokens", check::verify_lexing(&source));
    io::stdout().flush().unwrap();
    #[cfg(feature = "guest-write-test")]
    unsafe { __proof_window(c"RUSTC WRITE: PASS".as_ptr().cast()) }
    #[cfg(not(feature = "guest-write-test"))]
    unsafe { __proof_window(c"RUSTC LEXER: PASS".as_ptr().cast()) }
}

global_asm!(
    ".global __proof_window",
    "__proof_window:",
    "push ebx", "push esi", "push edi",
    "mov eax, 0", "mov ebx, 0x0064012c", "mov ecx, 0x00a00060",
    "mov edx, 0x34ffffff", "xor esi, esi", "mov edi, [esp+16]", "int 0x40",
    "mov eax, 4", "mov ebx, 0x000a000a", "mov ecx, 0x80000000",
    "mov edx, [esp+16]", "xor esi, esi", "xor edi, edi", "int 0x40",
    "pop edi", "pop esi", "pop ebx",
    "2:", "mov eax, 10", "int 0x40", "jmp 2b",
);
unsafe extern "C" { fn __proof_window(marker: *const u8) -> !; }


#[cfg(feature = "guest-write-test")]
fn verify_writes() {
    // Opt-in smoke test for the disposable QEMU guest only. Use its RAM disk,
    // never a host share, boot volume, or user disk.
    use std::fs::{File, read, write};
    let path = "/tmp0/1/RUST-STDT.BIN";
    let payload: Vec<u8> = (0..16527).map(|i| (i * 13 + 19) as u8).collect();
    let mut out = File::create(path).expect("create test output on RAM disk");
    for chunk in payload.chunks(257) {
        out.write_all(chunk).expect("write at the next offset");
    }
    out.flush().unwrap();
    drop(out);
    assert_eq!(read(path).unwrap(), payload);
    write(path,b"short").expect("truncate and rewrite");
    assert_eq!(read(path).unwrap(), b"short");
    write(path,b"").expect("truncate to zero");
    assert!(read(path).unwrap().is_empty());
    assert_eq!(write("/tmp0/1/NO SUCH DIR/RUST-STDT.BIN",b"x").unwrap_err().kind(),
        io::ErrorKind::NotFound);
    // The test boot ISO remains read-only. This path is unique to the test.
    assert!(!read("/cd0/1/readme.txt").expect("read test CD file").is_empty());
    let rejected = write("/cd0/1/RUST-STDT.BIN", b"must not create");
    assert!(matches!(rejected.unwrap_err().kind(), io::ErrorKind::Unsupported | io::ErrorKind::PermissionDenied));
    println!("READ-ONLY CD: PASS");
    println!("RUSTC WRITE: PASS");
}
