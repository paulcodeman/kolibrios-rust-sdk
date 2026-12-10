use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

const GATE: &str = "/tmp0/1/PIPE.OK";
const BLOCK: usize = 1021;
const BLOCKS: usize = 600;

fn tick() {
    // KolibriOS scheduler delay, one tick.
    unsafe { std::arch::asm!("int 0x40", inlateout("eax") 5u32 => _, inlateout("ebx") 1u32 => _) }
}

fn main() {
    let own = std::env::current_exe().unwrap();
    match std::env::args().nth(1).as_deref() {
        Some("large") => {
            let (mut out, mut err) = (io::stdout().lock(), io::stderr().lock());
            out.write_all(b"ready\n").unwrap();
            out.flush().unwrap();
            for _ in 0..300 {
                if std::fs::exists(GATE).unwrap() {
                    let child = Command::new(&own).arg("short")
                        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
                    let inner = child.wait_with_output().unwrap();
                    assert_eq!(inner.status.code(), Some(23));
                    assert_eq!(inner.stdout, b"nested out\n");
                    assert_eq!(inner.stderr, b"nested err\n");
                    for n in 0..BLOCKS {
                        out.write_all(&[n as u8; BLOCK]).unwrap();
                        err.write_all(&[!(n as u8); BLOCK]).unwrap();
                    }
                    out.flush().unwrap();
                    err.flush().unwrap();
                    std::process::exit(37);
                }
                tick();
            }
            panic!("parent did not read output while child was alive");
        }
        Some("short") => {
            println!("nested out");
            eprintln!("nested err");
            std::process::exit(23);
        }
        Some("drop-output") => {
            let mut out = io::stdout().lock();
            let error = loop {
                if let Err(error) = out.write_all(&[0x41; 1024]) {
                    break error;
                }
            };
            assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
            eprintln!("other pipe open");
            std::process::exit(42);
        }
        Some("without-status") => {
            // Deliberately skip the std runtime's exit report.
            unsafe { std::arch::asm!("int 0x40", in("eax") u32::MAX, options(noreturn)) }
        }
        None => {}
        _ => panic!("unexpected mode"),
    }

    let spawn = |mode: &str| Command::new(&own).arg(mode)
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut large = spawn("large");
    let mut short = spawn("short");
    assert_ne!(large.id(), short.id());
    assert_eq!(short.wait().unwrap().code(), Some(23));
    assert_eq!(short.try_wait().unwrap().unwrap().code(), Some(23));
    let out = short.wait_with_output().unwrap();
    assert_eq!(out.stdout, b"nested out\n");
    assert_eq!(out.stderr, b"nested err\n");

    let mut ready = [0; 6];
    large.stdout.as_mut().unwrap().read_exact(&mut ready).unwrap();
    assert_eq!(&ready, b"ready\n");
    assert_eq!(large.try_wait().unwrap(), None);
    assert!(!std::fs::exists(GATE).unwrap());
    std::fs::write(GATE, b"go").unwrap();
    let out = large.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(37));
    assert_eq!(out.stdout.len(), BLOCKS * BLOCK);
    assert_eq!(out.stderr.len(), BLOCKS * BLOCK);
    for (n, (a, b)) in out.stdout.iter().zip(&out.stderr).enumerate() {
        let expected = (n / BLOCK) as u8;
        assert_eq!((*a, *b), (expected, !expected));
    }

    let mut dropped = spawn("drop-output");
    drop(dropped.stdout.take());
    let out = dropped.wait_with_output().unwrap();
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"other pipe open\n");
    assert_eq!(out.status.code(), Some(42));
    assert!(spawn("without-status").wait_with_output().is_err());
    println!("KOLIBRI COMMAND PIPES: PASS");
}
