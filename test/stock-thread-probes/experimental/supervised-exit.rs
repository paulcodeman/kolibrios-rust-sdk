use std::{fs,thread};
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
    println!("RUST SUPERVISED PROCESS EXIT: PASS");
}
