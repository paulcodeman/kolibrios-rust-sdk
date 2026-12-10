use std::{fs, io, path::Path};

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
    println!("KOLIBRI STD SCRATCH: PASS");
    Ok(())
}
