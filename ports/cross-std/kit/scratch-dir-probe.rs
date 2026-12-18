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

fn attempt_publish(path: &Path, target: &Path) -> bool {
    match fs::rename_noreplace(path, target) {
        Ok(()) => true,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => false,
        Err(error) => panic!("unexpected rename error {error}"),
    }
}

fn stage_tree(path: &Path, payload: &[u8]) {
    fs::create_dir(path).unwrap();
    fs::create_dir(path.join("src")).unwrap();
    fs::write(path.join("src/данные.txt"), payload).unwrap();
    fs::write(path.join(".complete"), b"complete").unwrap();
}

fn check_tree(path: &Path, payload: &[u8]) {
    assert_eq!(fs::read(path.join("src/данные.txt")).unwrap(), payload);
    assert_eq!(fs::read(path.join(".complete")).unwrap(), b"complete");
}

fn rename_witness(side: &str) {
    assert!(matches!(side, "A" | "B"));
    let root = Path::new(RENAME_ROOT);
    fs::write(root.join(format!("READY-{side}")), b"ready").unwrap();
    wait_for_rename_marker(&format!("{RENAME_ROOT}/GO"));
    for n in 0..RENAME_ATTEMPTS {
        let file_won = attempt_publish(
            &root.join(format!("{side}{n}")),
            &root.join(format!("C{n}")),
        );
        let directory_won = attempt_publish(
            &root.join(format!("DIR-{side}{n}")),
            &root.join(format!("DIR-C{n}")),
        );
        fs::write(
            root.join(format!("R{side}{n}")),
            [u8::from(file_won), u8::from(directory_won)],
        )
        .unwrap();
        thread::sleep(Duration::from_millis(10));
    }
}

fn check_rename_noreplace() {
    fs::create_dir(RENAME_ROOT).unwrap();
    for n in 0..RENAME_ATTEMPTS {
        fs::write(format!("{RENAME_ROOT}/A{n}"), b"LEFT").unwrap();
        fs::write(format!("{RENAME_ROOT}/B{n}"), b"RIGHT").unwrap();
    }
    let root = Path::new(RENAME_ROOT);
    // Create each stage before launching the racers: mkdir is not exclusive.
    for n in 0..RENAME_ATTEMPTS {
        stage_tree(&root.join(format!("DIR-A{n}")), b"LEFT TREE");
        stage_tree(&root.join(format!("DIR-B{n}")), b"RIGHT TREE");
    }
    let old_tree = root.join("KEEP-OLD-TREE");
    let new_tree = root.join("KEEP-NEW-TREE");
    stage_tree(&old_tree, b"ORIGINAL");
    stage_tree(&new_tree, b"ALTERNATE");
    assert!(!attempt_publish(&new_tree, &old_tree));
    check_tree(&old_tree, b"ORIGINAL");
    check_tree(&new_tree, b"ALTERNATE");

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
        let result = |side| fs::read(root.join(format!("R{side}{n}"))).unwrap();
        let (a, b) = (result("A"), result("B"));
        let ([a_file, a_dir], [b_file, b_dir]) = (a.as_slice(), b.as_slice()) else {
            panic!("invalid publication result {a:?}, {b:?}");
        };
        let ranks = |left, right| match (left, right) {
            (1, 0) => ("A", "B"),
            (0, 1) => ("B", "A"),
            (x, y) => panic!("unexpected rename results {x:?}, {y:?}"),
        };
        let (winner, loser) = ranks(*a_file, *b_file);
        let value = |side| if side == "A" { b"LEFT".as_slice() } else { b"RIGHT".as_slice() };
        assert_eq!(fs::read(root.join(format!("C{n}"))).unwrap(), value(winner));
        assert!(!fs::exists(root.join(format!("{winner}{n}"))).unwrap());
        assert_eq!(fs::read(root.join(format!("{loser}{n}"))).unwrap(), value(loser));

        let (winner, loser) = ranks(*a_dir, *b_dir);
        let value = |side| {
            if side == "A" { b"LEFT TREE".as_slice() } else { b"RIGHT TREE".as_slice() }
        };
        check_tree(&root.join(format!("DIR-C{n}")), value(winner));
        assert!(!fs::exists(root.join(format!("DIR-{winner}{n}"))).unwrap());
        check_tree(&root.join(format!("DIR-{loser}{n}")), value(loser));
    }
    fs::remove_dir_all(RENAME_ROOT).unwrap();
    println!("KOLIBRI STD RENAME NO REPLACE: PASS");
    println!("KOLIBRI STD DIRECTORY NO REPLACE: PASS");
}

fn check_scratch_mount() -> io::Result<()> {
    for root in ["/tmp0/1", "/tmp0/1/"] {
        let metadata = fs::metadata(root)?;
        assert!(metadata.is_dir() && !metadata.is_file());
        assert_eq!(fs::create_dir(root).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        fs::create_dir_all(root)?;
    }
    assert!(fs::symlink_metadata("/tmp0/1")?.is_dir());
    assert_eq!(fs::File::open("/tmp0/1").unwrap_err().kind(), io::ErrorKind::IsADirectory);
    assert_eq!(fs::remove_dir("/tmp0/1").unwrap_err().kind(), io::ErrorKind::Unsupported);
    assert_eq!(fs::create_dir_all("/hd0/1").unwrap_err().kind(), io::ErrorKind::Unsupported);
    let probe = Path::new("/tmp0/1/rust-mount-probe");
    let empty = probe.join("nested/empty");
    fs::create_dir_all(&empty)?;
    fs::create_dir_all(&empty)?;
    assert!(fs::metadata(&empty)?.is_dir());
    assert!(!fs::read_dir(&empty)?.any(|entry| {
        let name = entry.expect("directory entry").file_name();
        name != "." && name != ".."
    }));
    let file = probe.join("file");
    fs::write(&file, b"keep")?;
    assert_eq!(fs::create_dir_all(&file).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert!(fs::create_dir_all(file.join("child")).is_err());
    assert_eq!(fs::read(&file)?, b"keep");
    fs::remove_dir_all(probe)?;
    println!("KOLIBRI STD SCRATCH MOUNT: PASS");
    Ok(())
}

fn main() -> io::Result<()> {
    if let Some(side)=env::args().nth(1).and_then(|mode| mode.strip_prefix("rename-").map(str::to_owned)) {
        rename_witness(&side);
        return Ok(());
    }
    check_scratch_mount()?;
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
