#![feature(core_io_borrowed_buf, read_buf)]

use std::{
    env, fs,
    io::{self, BorrowedBuf, Read, Seek, SeekFrom},
    mem::MaybeUninit,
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
    check_buffered_reads()?;
    println!("KOLIBRI WORKING DIR: PASS");
    Ok(())
}

fn check_buffered_reads() -> io::Result<()> {
    const LEN: usize = 256 * 1024 + 17;
    const OFFSET: usize = 65523;
    const BLOCK: usize = 70000;
    let byte = |i: usize| ((i * 13 + (i >> 7)) & 255) as u8;
    let mut file = fs::File::open("stream.bin")?;
    file.seek(SeekFrom::Start(OFFSET as u64))?;

    let mut no_space = [0u8; 0];
    let mut empty = BorrowedBuf::from(&mut no_space[..]);
    file.read_buf(empty.unfilled())?;
    assert_eq!(file.stream_position()?, OFFSET as u64);

    let mut storage = vec![MaybeUninit::<u8>::uninit(); BLOCK];
    let mut buf = BorrowedBuf::from(&mut storage[..]);
    file.read_buf(buf.unfilled())?;
    assert_eq!(buf.filled().len(), BLOCK);
    assert!(buf.filled().iter().copied().eq((OFFSET..OFFSET + BLOCK).map(byte)));
    assert_eq!(file.stream_position()?, (OFFSET + BLOCK) as u64);

    file.seek(SeekFrom::End(-3))?;
    buf.clear();
    file.read_buf(buf.unfilled())?;
    assert!(buf.filled().iter().copied().eq((LEN - 3..LEN).map(byte)));
    buf.clear();
    file.read_buf(buf.unfilled())?;
    assert!(buf.filled().is_empty());
    assert_eq!(file.stream_position()?, LEN as u64);

    file.rewind()?;
    let mut data = vec![0x5C; 11];
    assert_eq!(file.read_to_end(&mut data)?, LEN);
    assert_eq!(data[..11], [0x5C; 11]);
    assert!(data[11..].iter().copied().eq((0..LEN).map(byte)));

    let scratch = "/tmp0/1/rust-read-buffer-probe.bin";
    let mut not_readable = fs::File::create(scratch)?;
    buf.unfilled().append(b"KEEP");
    assert_eq!(
        not_readable.read_buf(buf.unfilled()).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied,
    );
    assert_eq!(buf.filled(), b"KEEP");
    assert_eq!(not_readable.stream_position()?, 0);
    drop(not_readable);
    fs::remove_file(scratch)?;
    Ok(())
}
