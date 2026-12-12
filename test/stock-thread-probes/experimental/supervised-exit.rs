use std::{fs,thread};
use std::process::Command;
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
fn tid()->u32{std::process::id()}
fn gone(id:u32)->bool{(unsafe{__rust_kos_process_call(18,21,id,0,0)})==0}
fn peer(path:&'static str,late_spawn:bool){
    let id=tid();
    STARTED.store(1,Release);
    until(stop);
    if late_spawn{assert!(thread::Builder::new().spawn(||()).is_err());}
    // Root may not announce a final status until this actual sibling is gone.
    thread::sleep(Duration::from_millis(90));
    fs::write(path,id.to_le_bytes()).unwrap();
}
fn launch_peer(path:&'static str){drop(thread::spawn(move||peer(path,true)));until(||STARTED.load(Acquire)==1);}
fn main(){
    match std::env::args().nth(1).as_deref(){
        Some("supervised-normal")=>{launch_peer("/tmp0/1/SD-NORMAL");return;}
        Some("supervised-exit")=>{
            launch_peer("/tmp0/1/SD-EXIT");
            drop(thread::spawn(||{
                fs::write("/tmp0/1/SD-REQUEST",tid().to_le_bytes()).unwrap();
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
    for (mode,code,path) in [("supervised-normal",0,"/tmp0/1/SD-NORMAL"),("supervised-exit",37,"/tmp0/1/SD-EXIT")]{
        let now=Instant::now();
        let out=Command::new(&exe).arg(mode).output().unwrap();
        assert_eq!(out.status.code(),Some(code));
        assert!(out.stdout.is_empty()&&out.stderr.is_empty());
        assert!(now.elapsed()>=Duration::from_millis(80));
        let peer=u32::from_le_bytes(fs::read(path).unwrap().try_into().unwrap());
        assert!(peer!=own&&gone(peer));
    }
    let request=u32::from_le_bytes(fs::read("/tmp0/1/SD-REQUEST").unwrap().try_into().unwrap());
    assert!(request!=own&&gone(request));
    assert!(!gone(own));
    println!("RUST SUPERVISED PROCESS EXIT: PASS");
}
