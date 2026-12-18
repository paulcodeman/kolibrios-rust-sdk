fn main() -> std::io::Result<()> {
    assert_eq!(std::env::consts::OS, "kolibrios");
    assert_eq!(std::env::consts::FAMILY, "");
    assert_eq!(std::env::consts::ARCH, "x86");
    assert_eq!(std::env::consts::EXE_SUFFIX, ".kex");
    assert_eq!(std::env::consts::EXE_EXTENSION, "kex");
    assert_eq!(std::env::consts::DLL_SUFFIX, "");
    let path = std::env::current_exe()?;
    assert_eq!(
        path,
        std::path::Path::new("/hd0/1/Run with spaces.KEX"),
        "current_exe must return the actual loaded path"
    );
    assert!(path.is_absolute());
    assert!(std::fs::metadata(&path)?.is_file());
    assert!(std::path::Path::new("Run with spaces.KEX").is_relative());
    let mut args = std::env::args_os();
    assert_eq!(args.next().as_deref(), Some(path.as_os_str()));
    assert_eq!(args.next().as_deref(), Some(std::ffi::OsStr::new("not the executable")));
    assert_eq!(args.next(), None);
    println!("KOLIBRI CURRENT EXE: PASS");
    Ok(())
}
