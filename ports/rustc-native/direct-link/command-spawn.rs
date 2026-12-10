use std::io::{self, Read};
use std::process::{Command, Stdio};

fn tick() {
    // KolibriOS scheduler delay, one tick.
    unsafe { std::arch::asm!("int 0x40", inlateout("eax") 5u32 => _, inlateout("ebx") 1u32 => _) }
}

fn await_path(path: &str) {
    for _ in 0..250 {
        if std::fs::exists(path).unwrap() {
            return;
        }
        tick();
    }
    panic!("scratch file timed out: {path}");
}

fn main() {
    let own = std::env::current_exe().unwrap();
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("worker") => {
            let code = args.next().unwrap();
            assert_eq!(args.next().as_deref(), Some("путь с пробелами"));
            assert_eq!(args.next().as_deref(), Some(""));
            assert_eq!(io::stdin().read(&mut [0]).unwrap(), 0);
            std::fs::write(format!("/tmp0/1/SP{code}"), std::process::id().to_string()).unwrap();
            await_path("/tmp0/1/SPGO");
            if code == "23" {
                let mut grandchild = Command::new(&own).arg("grandchild").spawn().unwrap();
                assert_eq!(grandchild.wait().unwrap().code(), Some(41));
            }
            std::process::exit(code.parse().unwrap());
        }
        Some("grandchild") => std::process::exit(41),
        Some("without-status") => {
            // Deliberately skip the std runtime's exit report.
            unsafe { std::arch::asm!("int 0x40", in("eax") u32::MAX, options(noreturn)) }
        }
        None => {}
        _ => panic!("unexpected mode"),
    }
    assert!(Command::new("/hd0/1/NO-SPAWN.KEX").spawn().is_err());
    assert_eq!(
        Command::new(&own).stdin(Stdio::piped()).spawn().unwrap_err().kind(),
        io::ErrorKind::Unsupported,
    );
    let spawn = |code| Command::new(&own)
        .args(["worker", code, "путь с пробелами", ""])
        .stdin(Stdio::null())
        .spawn().unwrap();
    let (mut first, mut second) = (spawn("23"), spawn("37"));
    assert_ne!(first.id(), second.id());
    for (child, path) in [(&mut first, "/tmp0/1/SP23"), (&mut second, "/tmp0/1/SP37")] {
        await_path(path);
        let expected = child.id().to_string();
        let mut matched = false;
        for _ in 0..250 {
            if std::fs::read_to_string(path).unwrap() == expected {
                matched = true;
                break;
            }
            tick();
        }
        assert!(matched, "child reported a different PID");
        assert_eq!(child.try_wait().unwrap(), None);
    }
    std::fs::write("/tmp0/1/SPGO", b"go").unwrap();
    assert_eq!(first.wait().unwrap().code(), Some(23));
    assert_eq!(second.wait().unwrap().code(), Some(37));
    assert_eq!(second.try_wait().unwrap().unwrap().code(), Some(37));
    let mut missing = Command::new(&own).arg("without-status").spawn().unwrap();
    assert!(missing.wait().is_err());
    assert!(missing.try_wait().is_err());
    drop(Command::new(&own).arg("grandchild").spawn().unwrap());
    assert_eq!(Command::new(&own).arg("grandchild").status().unwrap().code(), Some(41));
    println!("KOLIBRI COMMAND SPAWN: PASS");
}
