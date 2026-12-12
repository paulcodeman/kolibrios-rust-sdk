use std::{fs,thread};
use std::io::{self, ErrorKind, Write};
use std::process::{self,Command,Stdio};
use std::sync::atomic::{AtomicU32,Ordering::*};
use std::time::{Duration,Instant};
static STARTED:AtomicU32=AtomicU32::new(0);
unsafe extern "C"{
    fn __rust_kos_probe_exit_requested()->bool;
    fn __rust_kos_process_call(a:u32,b:u32,c:u32,d:u32,s:u32)->u32;
}
fn until(mut f:impl FnMut()->bool){
    let limit=Instant::now()+Duration::from_secs(3);
    while !f(){
        assert!(Instant::now()<limit);
        thread::sleep(Duration::from_millis(10));
    }
}
fn stop()->bool{unsafe{__rust_kos_probe_exit_requested()}}
fn tid()->u32{
    let mut info=[0u8;1024];
    assert_ne!(unsafe{__rust_kos_process_call(9,info.as_mut_ptr() as u32,u32::MAX,0,0)},u32::MAX);
    let id=u32::from_le_bytes(info[30..34].try_into().unwrap());
    assert_ne!(id,0);
    id
}
fn ids()->[u8;8]{
    let mut record=[0;8];
    record[..4].copy_from_slice(&process::id().to_le_bytes());
    record[4..].copy_from_slice(&tid().to_le_bytes());
    record
}
fn read_ids(path:&str)->(u32,u32){
    let record:[u8;8]=fs::read(path).unwrap().try_into().unwrap();
    (u32::from_le_bytes(record[..4].try_into().unwrap()),
     u32::from_le_bytes(record[4..].try_into().unwrap()))
}
fn gone(id:u32)->bool{(unsafe{__rust_kos_process_call(18,21,id,0,0)})==0}
fn peer(path:&'static str,late_spawn:bool){
    let record=ids();
    assert_ne!(process::id(),tid());
    STARTED.store(1,Release);
    until(stop);
    if late_spawn{assert!(thread::Builder::new().spawn(||()).is_err());}
    // Root may not announce a final status until this actual sibling is gone.
    thread::sleep(Duration::from_millis(90));
    fs::write(path,record).unwrap();
}
fn launch_peer(path:&'static str){
    let main_pid=process::id();
    drop(thread::spawn(move||{
        assert_eq!(process::id(),main_pid);
        peer(path,true);
    }));
    until(||STARTED.load(Acquire)==1);
}
const STREAM_LEN:usize=19_457;
fn stream_pattern(offset:usize)->Vec<u8>{
    (0..STREAM_LEN).map(|i|b'!'+((i+offset)%86) as u8).collect()
}
fn both_streams(){
    let stdout=thread::spawn(||io::stdout().write_all(&stream_pattern(0)).unwrap());
    let stderr=thread::spawn(||io::stderr().write_all(&stream_pattern(17)).unwrap());
    stdout.join().unwrap();
    stderr.join().unwrap();
}
fn reader_closed(){
    thread::spawn(||{
        let error=io::stdout().write_all(&vec![b'x';65_536]).unwrap_err();
        assert_eq!(error.kind(),ErrorKind::BrokenPipe);
        io::stderr().write_all(&stream_pattern(17)).unwrap();
    }).join().unwrap();
}
fn check_streams(exe:&std::path::Path){
    for (mode,close) in [("supervised-streams",false),("supervised-reader-close",true)] {
        let mut child=Command::new(exe).arg(mode)
            .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        if close{drop(child.stdout.take().unwrap());}
        let out=child.wait_with_output().unwrap();
        assert_eq!(out.status.code(),Some(0));
        assert_eq!(out.stderr,stream_pattern(17));
        if close{assert!(out.stdout.is_empty());}else{assert_eq!(out.stdout,stream_pattern(0));}
    }
    println!("RUST WORKER STREAM CREDIT AND CLOSE: PASS");
}
fn main(){
    match std::env::args().nth(1).as_deref(){
        Some("supervised-normal")=>{assert_ne!(process::id(),tid());launch_peer("/tmp0/1/SD-NORMAL");return;}
        Some("supervised-exit")=>{
            assert_ne!(process::id(),tid());
            launch_peer("/tmp0/1/SD-EXIT");
            drop(thread::spawn(||{
                fs::write("/tmp0/1/SD-REQUEST",ids()).unwrap();
                std::process::exit(37);
            }));
            until(stop);
            // Returning 0 here must never overwrite the requested 37.
            return;
        }
        Some("supervised-nested")=>{
            let exe=std::env::current_exe().unwrap();
            let missing=Command::new("/tmp0/1/NEVER-EXISTS.KEX").output();
            assert!(missing.is_err());
            let writer=thread::spawn(||{
                until(||fs::exists("/tmp0/1/NEST-BEG").unwrap());
                io::stdout().write_all(b"outer worker stdout\n").unwrap();
                io::stderr().write_all(b"outer worker stderr\n").unwrap();
                fs::write("/tmp0/1/NEST-ACK",b"outer writer finished").unwrap();
            });
            let out=Command::new(exe).arg("nested-leaf")
                .env("NESTED_STATE","owned-context").output().unwrap();
            assert_eq!(out.status.code(),Some(37));
            assert_eq!(out.stdout,stream_pattern(0));
            assert_eq!(out.stderr,stream_pattern(17));
            writer.join().unwrap();
            return;
        }
        Some("nested-leaf")=>{
            assert_eq!(std::env::var("NESTED_STATE").unwrap(),"owned-context");
            fs::write("/tmp0/1/NEST-BEG",b"leaf is running").unwrap();
            until(||fs::exists("/tmp0/1/NEST-ACK").unwrap());

            // Alternate writes so both independent credit paths are exercised.
            let (stdout,stderr)=(stream_pattern(0),stream_pattern(17));
            for (a,b) in stdout.chunks(256).zip(stderr.chunks(256)){
                io::stdout().write_all(a).unwrap();
                io::stderr().write_all(b).unwrap();
            }
            std::process::exit(37);
        }
        Some("supervised-abrupt")=>{
            drop(thread::spawn(||{
                fs::write("/tmp0/1/SD-ABRUPT",ids()).unwrap();
                // Intentionally terminate this controlled task only,
                // without the Rust completion or process-exit handoff.
                unsafe{__rust_kos_process_call(u32::MAX,0,0,0,0);}
                panic!("raw task exit returned");
            }));
            until(||fs::exists("/tmp0/1/SD-ABRUPT").unwrap());
            return;
        }
        Some("supervised-main-exit")=>{
            fs::write("/tmp0/1/SD-MAIN-EXIT",ids()).unwrap();
            process::exit(41);
        }
        Some("supervised-streams")=>{both_streams();return;}
        Some("supervised-reader-close")=>{reader_closed();return;}
        None=>{}
        _=>panic!("invalid fixture mode")
    }
    let exe=std::env::current_exe().unwrap();
    let own=tid();
    assert_eq!(process::id(),own);
    let mut child_ids=[0;2];
    for (i,(mode,code,path)) in [("supervised-normal",0,"/tmp0/1/SD-NORMAL"),("supervised-exit",37,"/tmp0/1/SD-EXIT")].into_iter().enumerate(){
        let now=Instant::now();
        let child=Command::new(&exe).arg(mode).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let launch_id=child.id();
        assert_ne!(launch_id,own);
        child_ids[i]=launch_id;
        let out=child.wait_with_output().unwrap();
        assert_eq!(out.status.code(),Some(code));
        assert!(out.stdout.is_empty()&&out.stderr.is_empty());
        assert!(now.elapsed()>=Duration::from_millis(80));
        let (pid,peer)=read_ids(path);
        assert_eq!(pid,launch_id);
        assert!(peer!=own&&peer!=pid&&gone(peer));
    }
    let (pid,request)=read_ids("/tmp0/1/SD-REQUEST");
    assert_eq!(pid,child_ids[1]);
    assert!(request!=own&&request!=pid&&gone(request));
    assert!(!gone(own));
    check_streams(&exe);
    let out=Command::new(&exe).arg("supervised-nested")
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
        .wait_with_output().unwrap();
    assert_eq!(out.status.code(),Some(0));
    assert_eq!(out.stdout,b"outer worker stdout\n");
    assert_eq!(out.stderr,b"outer worker stderr\n");
    println!("RUST WORKER NESTED COMMAND: PASS");
    let child=Command::new(&exe).arg("supervised-abrupt")
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let launch=child.id();
    let error=child.wait_with_output().unwrap_err();
    assert!(error.to_string().contains("without an unambiguous status report"),"{error}");
    let (pid,worker)=read_ids("/tmp0/1/SD-ABRUPT");
    assert_eq!(pid,launch);
    assert!(worker!=pid&&worker!=own&&gone(worker));
    let child=Command::new(&exe).arg("supervised-main-exit")
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let launch=child.id();
    assert_eq!(child.wait_with_output().unwrap().status.code(),Some(41));
    let (pid,worker)=read_ids("/tmp0/1/SD-MAIN-EXIT");
    assert_eq!(pid,launch);
    assert!(worker!=pid&&worker!=own&&gone(worker)&&!gone(own));
    println!("RUST OWNED WORKER EXIT CLASSIFICATION: PASS");


    println!("RUST SUPERVISED PROCESS EXIT: PASS");
}
