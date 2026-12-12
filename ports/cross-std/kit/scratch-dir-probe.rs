#![feature(rename_noreplace)]

use std::{env, fs, io, path::Path};
use std::io::Write;
use std::{process::Command, thread, time::{Duration, Instant}};

const RENAME_ROOT: &str = "/tmp0/1/RENAME-PROC";
const RENAME_ATTEMPTS: u32 = 24;

fn wait_for_rename_marker(path: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !fs::exists(path).unwrap() {
        assert!(Instant::now() < deadline, "timeout: {path}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn rename_witness(side: &str) {
    assert!(matches!(side, "A" | "B"));
    fs::write(format!("{RENAME_ROOT}/READY-{side}"), b"ready").unwrap();
    wait_for_rename_marker(&format!("{RENAME_ROOT}/GO"));
    for n in 0..RENAME_ATTEMPTS {
        let path = format!("{RENAME_ROOT}/{side}{n}");
        let target = format!("{RENAME_ROOT}/C{n}");
        let won = match fs::rename_noreplace(path, target) {
            Ok(()) => true,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => false,
            Err(error) => panic!("unexpected rename error {error}"),
        };
        fs::write(format!("{RENAME_ROOT}/R{side}{n}"), [u8::from(won)]).unwrap();
        thread::sleep(Duration::from_millis(10));
    }
}

fn check_rename_noreplace() {
    fs::create_dir(RENAME_ROOT).unwrap();
    for n in 0..RENAME_ATTEMPTS {
        fs::write(format!("{RENAME_ROOT}/A{n}"), b"LEFT").unwrap();
        fs::write(format!("{RENAME_ROOT}/B{n}"), b"RIGHT").unwrap();
    }
    let from = format!("{RENAME_ROOT}/KEEP-SRC");
    let to = format!("{RENAME_ROOT}/KEEP-DST");
    fs::write(&from, b"UNMOVED").unwrap();
    fs::write(&to, b"KEEP").unwrap();
    assert_eq!(
        fs::rename_noreplace(&from, &to).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists,
    );
    assert_eq!(fs::read(&to).unwrap(), b"KEEP");
    assert_eq!(fs::read(&from).unwrap(), b"UNMOVED");
    assert_eq!(
        fs::rename_noreplace(&from, "/hd0/1/NOT-WRITTEN").unwrap_err().kind(),
        io::ErrorKind::Unsupported,
    );
    let exe = env::current_exe().unwrap();
    let mut a = Command::new(&exe).arg("rename-A").spawn().unwrap();
    let mut b = Command::new(&exe).arg("rename-B").spawn().unwrap();
    assert_ne!(a.id(), b.id());
    wait_for_rename_marker(&format!("{RENAME_ROOT}/READY-A"));
    wait_for_rename_marker(&format!("{RENAME_ROOT}/READY-B"));
    fs::write(format!("{RENAME_ROOT}/GO"), b"go").unwrap();
    assert!(a.wait().unwrap().success());
    assert!(b.wait().unwrap().success());
    for n in 0..RENAME_ATTEMPTS {
        let result = |side| fs::read(format!("{RENAME_ROOT}/R{side}{n}")).unwrap();
        let (winner, loser, winning_bytes, losing_bytes): (_, _, &[u8], &[u8]) =
            match (result("A").as_slice(), result("B").as_slice()) {
                ([1], [0]) => ("A", "B", b"LEFT", b"RIGHT"),
                ([0], [1]) => ("B", "A", b"RIGHT", b"LEFT"),
                (x, y) => panic!("unexpected rename results {x:?}, {y:?}"),
            };
        assert_eq!(fs::read(format!("{RENAME_ROOT}/C{n}")).unwrap(), winning_bytes);
        assert!(!fs::exists(format!("{RENAME_ROOT}/{winner}{n}")).unwrap());
        assert_eq!(fs::read(format!("{RENAME_ROOT}/{loser}{n}")).unwrap(), losing_bytes);
    }
    fs::remove_dir_all(RENAME_ROOT).unwrap();
    println!("KOLIBRI STD RENAME NO REPLACE: PASS");
}

fn main() -> io::Result<()> {
    if let Some(side)=env::args().nth(1).and_then(|mode| mode.strip_prefix("rename-").map(str::to_owned)) {
        rename_witness(&side);
        return Ok(());
    }
    let dir = Path::new("/tmp0/1/rust-std-dir-probe");
    let file = dir.join("keep.txt");
    fs::create_dir(dir)?;
    fs::write(&file, b"keep")?;
    assert!(fs::remove_dir(dir).is_err());
    assert_eq!(fs::read(&file)?, b"keep");
    fs::remove_file(file)?;
    fs::remove_dir(dir)?;
    assert!(!fs::exists(dir)?);
    assert_eq!(
        fs::remove_dir("/hd0/1").unwrap_err().kind(),
        io::ErrorKind::Unsupported,
    );
    env::set_current_dir("/tmp0/1")?;
    fs::create_dir("rust scratch")?;
    env::set_current_dir("rust scratch")?;
    let mut f=fs::File::create("старый файл.txt")?;
    f.write_all(b"first")?;
    env::set_current_dir("/tmp0/1")?;
    f.write_all(b"-second")?;
    drop(f);
    assert!(!fs::exists("старый файл.txt")?);
    env::set_current_dir("rust scratch")?;
    assert_eq!(fs::read("старый файл.txt")?,b"first-second");
    let bytes=fs::copy("старый файл.txt","copy.txt")?;
    assert_eq!(bytes,12);
    assert!(fs::copy("старый файл.txt","copy.txt").is_err());
    fs::rename("copy.txt","переименован.txt")?;
    assert!(!fs::exists("copy.txt")?);
    assert_eq!(fs::read("переименован.txt")?,b"first-second");
    let mut permissions=fs::metadata("переименован.txt")?.permissions();
    permissions.set_readonly(true);
    let copied = fs::File::open("переименован.txt")?;
    copied.set_permissions(permissions.clone())?;
    assert!(fs::metadata("переименован.txt")?.permissions().readonly());
    permissions.set_readonly(false);
    fs::set_permissions("переименован.txt",permissions)?;
    assert!(!fs::symlink_metadata("переименован.txt")?.permissions().readonly());
    assert_eq!(fs::File::create_new("other.txt").unwrap_err().kind(),io::ErrorKind::Unsupported);
    assert!(!fs::exists("other.txt")?);
    assert_eq!(fs::File::create("../escape.txt").unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert!(!fs::exists("/tmp0/1/escape.txt")?);
    assert!(fs::remove_dir("/tmp0/1/rust scratch").is_err());
    fs::remove_file("переименован.txt")?;
    fs::remove_file("старый файл.txt")?;
    env::set_current_dir("/tmp0/1")?;
    fs::remove_dir("rust scratch")?;
    assert!(!fs::exists("rust scratch")?);
    assert_eq!(env::current_dir()?,Path::new("/tmp0/1"));
    let outside = "/tmp0/1/keep outside.txt";
    fs::write(outside, b"outside")?;
    let tree = "remove tree";
    let leaf = Path::new(tree).join("русский путь").join("leaf");
    fs::create_dir(tree)?;
    fs::create_dir(Path::new(tree).join("русский путь"))?;
    fs::create_dir(&leaf)?;
    fs::create_dir(Path::new(tree).join("empty"))?;
    for i in 0..27 {
        fs::write(Path::new(tree).join(format!("long named file {i}.txt")), b"row")?;
    }
    fs::write(leaf.join("nested.txt"), b"nested")?;
    assert_eq!(fs::remove_dir_all(outside).unwrap_err().kind(), io::ErrorKind::NotADirectory);
    assert_eq!(fs::remove_dir_all("/hd0/1").unwrap_err().kind(), io::ErrorKind::Unsupported);
    assert!(fs::remove_dir_all("/tmp0/1").is_err());
    assert_eq!(fs::remove_dir_all("remove tree/..").unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!(fs::read(outside)?, b"outside");
    assert!(fs::exists(leaf.join("nested.txt"))?);
    fs::remove_dir_all(tree)?;
    assert!(!fs::exists(tree)?);
    assert_eq!(fs::remove_dir_all(tree).unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(fs::read(outside)?, b"outside");
    fs::remove_file(outside)?;
    check_rename_noreplace();
    println!("KOLIBRI STD SCRATCH: PASS");
    Ok(())
}
