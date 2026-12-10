use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("child") {
        assert_eq!(std::env::args().skip(2).collect::<Vec<_>>(), ["путь с пробелами", "", "a\"b\\c'"]);
        assert_eq!(io::stdin().read(&mut [0]).unwrap(), 0);
        std::io::stdout().write_all(b"stdout\0\n").unwrap();
        std::io::stderr().write_all(b"stderr\xff\n").unwrap();
        std::process::exit(37);
    }
    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new(exe);
    child.args(["child", "путь с пробелами", "", "a\"b\\c'"]).stdin(Stdio::null());
    for _ in 0..2 {
        let out = child.output().unwrap();
        assert_eq!(out.status.code(), Some(37));
        assert!(!out.status.success());
        assert_eq!(out.stdout, b"stdout\0\n");
        assert_eq!(out.stderr, b"stderr\xff\n");
    }
    assert_eq!(
        child.env("EXAMPLE", "value").output().unwrap_err().kind(),
        io::ErrorKind::Unsupported,
    );
    assert_eq!(
        Command::new("not-on-path").output().unwrap_err().kind(),
        io::ErrorKind::Unsupported,
    );
    println!("KOLIBRI COMMAND OUTPUT: PASS");
}
