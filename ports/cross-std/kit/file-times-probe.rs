use std::{
    fs::{self, File, FileTimes},
    io::{self, ErrorKind},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn instant(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn run(root: &str) -> io::Result<()> {
    let path = format!("{root}/rust-times-fixture.txt");
    let content = b"unchanged by setting times\n";
    fs::write(&path, content)?;
    let file = File::open(&path)?;
    let before = file.metadata()?;
    let created = before.created()?;

    // 2000-02-29 12:34:57.987 UTC: leap day, odd seconds, fractional seconds.
    file.set_modified(instant(951_827_697) + Duration::from_millis(987))?;
    let modified = file.metadata()?;
    assert_eq!(modified.modified()?, instant(951_827_696));
    assert_eq!(modified.accessed()?, before.accessed()?);
    assert_eq!(modified.created()?, created);
    assert_eq!(modified.permissions(), before.permissions());
    assert_eq!(modified.len(), before.len());

    // 2100 is not a leap year; FAT access time is rounded down to the date.
    fs::set_times(&path, FileTimes::new().set_accessed(instant(4_107_546_125)))?;
    let accessed = fs::metadata(&path)?;
    assert_eq!(accessed.accessed()?, instant(4_107_542_400));
    assert_eq!(accessed.modified()?, modified.modified()?);
    assert_eq!(accessed.created()?, created);
    let entry = fs::read_dir(root)?.filter_map(Result::ok)
        .find(|entry| entry.file_name() == "rust-times-fixture.txt").expect("fixture entry");
    assert_eq!(entry.metadata()?.modified()?, modified.modified()?);

    // Empty updates and out-of-range values must not change any field.
    file.set_times(FileTimes::new())?;
    for stamp in [instant(4_354_819_200), instant(315_532_799)] {
        let err = file.set_times(FileTimes::new()
            .set_modified(stamp).set_accessed(instant(315_532_800))).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        let same = file.metadata()?;
        assert_eq!(same.accessed()?, accessed.accessed()?);
        assert_eq!(same.modified()?, accessed.modified()?);
        assert_eq!(same.created()?, created);
    }
    assert_eq!(fs::read(&path)?, content);
    file.set_times(FileTimes::new()
        .set_modified(instant(4_354_819_199)).set_accessed(instant(315_532_800)))?;
    let limit = file.metadata()?;
    assert_eq!(limit.modified()?, instant(4_354_819_198));
    assert_eq!(limit.accessed()?, instant(315_532_800));
    assert_eq!(limit.created()?, created);
    Ok(())
}

fn directory(root: &str) -> io::Result<()> {
    let dir = format!("{root}/TIMEDIR");
    if root == "/tmp0/1" {
        fs::create_dir(&dir)?;
    }
    let file = format!("{dir}/sentinel");
    fs::write(&file, b"sentinel")?;
    let before = fs::metadata(&dir)?;
    let created = before.created()?;
    fs::set_times(&dir, FileTimes::new().set_modified(instant(951_827_697)))?;
    let after = fs::metadata(&dir)?;
    assert!(after.is_dir());
    assert_eq!(after.created()?, created);
    assert_eq!(after.accessed()?, before.accessed()?);
    assert_eq!(after.modified()?, instant(951_827_696));
    assert_eq!(fs::read(&file)?, b"sentinel");
    assert_eq!(
        fs::set_times(root, FileTimes::new().set_modified(instant(951_827_696)))
            .unwrap_err().kind(),
        ErrorKind::Unsupported,
    );
    let dot = format!("{dir}/../TIMEDIR");
    assert!(fs::set_times(&dot, FileTimes::new().set_modified(instant(951_827_696))).is_err());
    Ok(())
}

fn main() {
    match run("/tmp0/1")
        .and_then(|_| run("/hd0/1"))
        .and_then(|_| directory("/tmp0/1"))
        .and_then(|_| directory("/hd0/1"))
    {
        Ok(()) => eprintln!("KOLIBRI FILE TIMES: PASS"),
        Err(err) => eprintln!("KOLIBRI FILE TIMES: FAIL {err:?}"),
    }
}
