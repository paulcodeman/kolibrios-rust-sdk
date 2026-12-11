use std::{env, fs, io, path::Path};
use std::io::Write;

fn main() -> io::Result<()> {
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
    println!("KOLIBRI STD SCRATCH: PASS");
    Ok(())
}
