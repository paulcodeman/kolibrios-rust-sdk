use std::{env,fs,process::{Command,Stdio}};
use std::io;
use std::path::Path;

const PATH_SEGMENTS: [&str; 4] = ["/sys/lib", "/tmp0/1/Русский путь", "", "/hd0/1/Tool Bin"];
fn main() {
    match env::args().nth(1).as_deref() {
        Some("child") => {
            assert_eq!(env::current_dir().unwrap(),Path::new("/tmp0/1/child dir"));
            assert_eq!(fs::read("see.txt").unwrap(),b"only child");
            assert_eq!(env::var("INHERITED").unwrap(),"из родителя");
            assert_eq!(env::var("CHANGE").unwrap(),"новое значение");
            assert!(env::var_os("REMOVE").is_none());
            assert_eq!(env::var("VALUE").unwrap(),"x".repeat(900));
            assert_eq!(env::var("EMPTY").unwrap(),"");
            let path = env::var_os("PATH").unwrap();
            assert!(env::split_paths(&path).eq(PATH_SEGMENTS.map(std::path::PathBuf::from)));
            println!("captured");
            eprintln!("diagnostics");
            std::process::exit(19);
        }
        Some("cleared") => {
            assert_eq!(env::vars_os().count(),0);
            std::process::exit(21);
        }
        Some("cwd-only") => {
            assert_eq!(env::current_dir().unwrap(), Path::new("/tmp0/1/child dir"));
            assert_eq!(env::vars_os().count(), 0);
            std::process::exit(24);
        }
        Some("must-not-run") => panic!("child body ran with invalid working directory"),
        None => {}
        _ => panic!("unexpected mode"),
    }
    let old=env::current_dir().unwrap();
    let own=env::current_exe().unwrap();
    let childdir="/tmp0/1/child dir";
    fs::create_dir(childdir).unwrap();
    fs::write(format!("{childdir}/see.txt"), b"only child").unwrap();
    env::set_current_dir("/tmp0/1").unwrap();
    unsafe {
        env::set_var("INHERITED","из родителя");
        env::set_var("CHANGE","old value");
        env::set_var("REMOVE","remove me");
    }
    let path = env::join_paths(PATH_SEGMENTS).unwrap();
    assert_eq!(path, "/sys/lib:/tmp0/1/Русский путь::/hd0/1/Tool Bin");
    assert_eq!(env::join_paths(std::iter::empty::<&str>()).unwrap(), "");
    assert_eq!(env::join_paths(["", ""]).unwrap(), ":");
    assert!(env::join_paths(["/sys/lib", "/tmp0/1/segment:separator"]).is_err());
    let parent_path = env::var_os("PATH");
    let mut cmd=Command::new(&own);
    cmd.arg("child").current_dir("child dir")
        .env("CHANGE","новое значение").env_remove("REMOVE")
        .env("VALUE","x".repeat(900)).env("EMPTY","").env("PATH", &path);
    let out=cmd.output().unwrap();
    assert_eq!(out.status.code(),Some(19));
    assert_eq!(out.stdout,b"captured\n"); assert_eq!(out.stderr,b"diagnostics\n");
    let out=cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap().wait_with_output().unwrap();
    assert_eq!(out.status.code(),Some(19));
    assert_eq!(out.stdout,b"captured\n"); assert_eq!(out.stderr,b"diagnostics\n");
    assert_eq!(Command::new(&own).arg("cleared").env_clear().status().unwrap().code(),Some(21));
    assert_eq!(
        Command::new(&own).arg("cwd-only").current_dir("child dir").env_clear().status().unwrap().code(),
        Some(24),
    );
    assert_eq!(
        Command::new(&own).arg("must-not-run").current_dir("missing dir").spawn().unwrap_err().kind(),
        io::ErrorKind::NotFound,
    );
    assert_eq!(Command::new(&own).env("TOO_LONG","x".repeat(4000)).spawn().unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert_eq!(env::var("CHANGE").unwrap(),"old value");
    assert_eq!(env::var("REMOVE").unwrap(),"remove me");
    assert!(env::var_os("VALUE").is_none());
    assert_eq!(env::var_os("PATH"), parent_path);
    assert_eq!(env::current_dir().unwrap(),Path::new("/tmp0/1"));
    env::set_current_dir(old).unwrap();
    println!("KOLIBRI COMMAND CONTEXT: PASS");
}
