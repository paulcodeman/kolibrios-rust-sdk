use std::{
    env, fs,
    io::{self, Read},
    path::Path,
};

fn main() -> io::Result<()> {
    let cwd = Path::new("/hd0/1/project/work dir");
    assert_eq!(env::current_dir()?, cwd);
    assert_eq!(env::current_exe()?, Path::new("/hd0/1/bin/RELATIVE.KEX"));
    assert_eq!(fs::read("input.txt")?, b"working directory");
    assert_eq!(fs::read("/hd0/1/bin/input.txt")?, b"executable directory");
    assert_eq!(fs::read("./input.txt")?, b"working directory");
    assert_eq!(fs::read("../parent.txt")?, b"parent directory");
    let nested = Path::new("данные/имя файла.txt");
    assert!(nested.metadata()?.is_file());
    assert_eq!(fs::read(nested)?, b"nested UTF-8");
    let canonical_dir = fs::canonicalize(".")?;
    assert_eq!(canonical_dir, Path::new("/hd0/1/PROJECT/work dir"));
    let canonical_file = fs::canonicalize("./input.txt")?;
    assert_eq!(canonical_file, canonical_dir.join("INPUT.TXT"));
    assert_eq!(fs::read(&canonical_file)?, b"working directory");
    assert_eq!(fs::canonicalize("INPUT.TXT")?, canonical_file);
    assert_eq!(fs::canonicalize("данные/.././input.txt")?, canonical_file);
    assert_eq!(fs::canonicalize(nested)?, canonical_dir.join(nested));
    assert_eq!(fs::canonicalize("данные/../..")?, Path::new("/hd0/1/PROJECT"));
    assert_eq!(fs::canonicalize("/")?, Path::new("/"));
    assert_eq!(fs::canonicalize("/hd0/1")?, Path::new("/hd0/1"));
    assert_eq!(
        fs::canonicalize("missing/../input.txt").unwrap_err().kind(),
        io::ErrorKind::NotFound,
    );
    for path in ["input.txt/..", "input.txt/.", "input.txt/"] {
        assert_eq!(fs::canonicalize(path).unwrap_err().kind(), io::ErrorKind::NotADirectory);
    }
    assert_eq!(fs::canonicalize("x\0y").unwrap_err().kind(), io::ErrorKind::InvalidInput);
    let st = fs::symlink_metadata("./input.txt")?;
    assert!(st.file_type().is_file());
    assert_eq!(st.len(), b"working directory".len() as u64);
    assert!(fs::symlink_metadata("данные")?.is_dir());
    assert_eq!(env::current_dir()?, cwd);
    let listing = fs::read_dir("данные")?;
    let mut old = fs::File::open("input.txt")?;
    assert_eq!(fs::metadata("").unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!(fs::read("missing.txt").unwrap_err().kind(), io::ErrorKind::NotFound);
    assert!(fs::write("input.txt", b"must not replace file").is_err());

    for (name, kind) in [
        ("missing", io::ErrorKind::NotFound),
        ("input.txt", io::ErrorKind::NotADirectory),
        ("", io::ErrorKind::InvalidInput),
        ("x\0y", io::ErrorKind::InvalidInput),
    ] {
        assert_eq!(env::set_current_dir(name).unwrap_err().kind(), kind);
        assert_eq!(env::current_dir()?, cwd);
    }
    assert_eq!(
        env::set_current_dir("x".repeat(4096)).unwrap_err().kind(),
        io::ErrorKind::InvalidInput,
    );
    assert_eq!(env::current_dir()?, cwd);
    env::set_current_dir("данные").expect("relative UTF-8 chdir");
    assert_eq!(env::current_dir()?, cwd.join("данные"));
    assert_eq!(fs::read("имя файла.txt")?, b"nested UTF-8");
    let mut saved = Vec::new();
    old.read_to_end(&mut saved)?;
    assert_eq!(saved, b"working directory");
    // read_dir prefetches 8 entries. The second page must still come from
    // the same directory after chdir, rather than looking under the new CWD.
    let entries = listing.collect::<io::Result<Vec<_>>>()?;
    assert_eq!(entries.len(), 11);
    assert!(entries.iter().all(|entry| entry.metadata().is_ok_and(|attr| attr.is_file())));
    assert!(entries.iter().any(|entry| entry.path() == nested));

    env::set_current_dir("..").expect("parent chdir");
    assert_eq!(env::current_dir()?, cwd);
    env::set_current_dir(".").expect("dot chdir");
    assert_eq!(env::current_dir()?, cwd);
    env::set_current_dir("/hd0/1/bin").expect("absolute chdir");
    assert_eq!(fs::read("input.txt")?, b"executable directory");
    env::set_current_dir("/").expect("virtual root chdir");
    assert_eq!(env::current_dir()?, Path::new("/"));
    env::set_current_dir("/sys").expect("system alias chdir");
    assert!(fs::read_dir(env::current_dir()?)?.next().is_some());
    env::set_current_dir(cwd)?;
    assert_eq!(fs::read("input.txt")?, b"working directory");
    assert_eq!(env::current_exe()?, Path::new("/hd0/1/bin/RELATIVE.KEX"));
    println!("KOLIBRI WORKING DIR: PASS");
    Ok(())
}
