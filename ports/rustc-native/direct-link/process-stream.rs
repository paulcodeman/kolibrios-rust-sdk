#![feature(kolibrios_process)]

use std::io::{self, Write};
use std::os::kolibrios::process::{CapturedStream, run_capture_kex, stream_kex};

const READY: &[u8] = b"ready\n";
const GATE: &str = "/tmp0/1/STREAM.OK";
const BLOCK: usize = 1021;
const BLOCKS: usize = 600;

fn fixture_tick() {
    // KolibriOS syscall 5 waits one 10 ms scheduler tick.
    unsafe { std::arch::asm!("int 0x40", inlateout("eax") 5u32 => _, inlateout("ebx") 1u32 => _) }
}

fn child() {
    let (mut out, mut err) = (io::stdout().lock(), io::stderr().lock());
    err.write_all(READY).unwrap();
    err.flush().unwrap();

    // A buffered-only implementation would now deadlock: only the parent
    // receiving this output while we are still alive can create the gate.
    for _ in 0..400 {
        if std::fs::exists(GATE).unwrap() {
            // The producer can itself host a cooperative process, as rustc
            // must do for its native linker.
            let own = std::env::current_exe().unwrap();
            let inner = run_capture_kex(own.to_str().unwrap(), "grandchild").unwrap();
            assert_eq!(inner.code, 23);
            assert_eq!(inner.stdout, b"nested");
            assert!(inner.stderr.is_empty());
            for n in 0..BLOCKS {
                out.write_all(&[n as u8; BLOCK]).unwrap();
                err.write_all(&[!(n as u8); BLOCK]).unwrap();
            }
            out.flush().unwrap();
            err.flush().unwrap();
            drop(out);
            drop(err);
            std::process::exit(37);
        }
        fixture_tick();
    }
    std::process::exit(11);
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("child") => { child(); return; }
        Some("grandchild") => {
            io::stdout().write_all(b"nested").unwrap();
            io::stdout().flush().unwrap();
            std::process::exit(23);
        }
        _ => {}
    }
    let exe = std::env::current_exe().unwrap();
    let exe = exe.to_str().unwrap();
    assert!(!std::fs::exists(GATE).unwrap());
    let mut ready = 0;
    let (mut out, mut err) = (0, 0);
    let status = stream_kex(exe, "child", |stream, mut bytes| {
        if stream == CapturedStream::Stderr && ready < READY.len() {
            let n = bytes.len().min(READY.len() - ready);
            assert_eq!(bytes[..n], READY[ready..ready + n]);
            ready += n;
            bytes = &bytes[n..];
            if ready == READY.len() {
                let reentry = run_capture_kex(exe, "child").err().unwrap();
                assert_eq!(reentry.kind(), io::ErrorKind::WouldBlock);
                std::fs::write(GATE, b"go").unwrap();
            }
        }
        let offset = match stream {
            CapturedStream::Stdout => &mut out,
            CapturedStream::Stderr => &mut err,
        };
        for &value in bytes {
            let expected = (*offset / BLOCK) as u8;
            assert_eq!(value, if stream == CapturedStream::Stdout { expected } else { !expected });
            *offset += 1;
        }
        Ok(())
    }).unwrap();
    assert_eq!(status, 37);
    assert_eq!(out, BLOCK * BLOCKS);
    assert_eq!(err, BLOCK * BLOCKS);
    assert_eq!(ready, READY.len());
    println!("KOLIBRI PROCESS STREAM: PASS");
}
