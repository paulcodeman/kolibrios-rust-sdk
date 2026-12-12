use core::sync::atomic::{AtomicU32, Ordering::*};
use std::io::Write;
use std::process::Command;

const N: u32 = 4;
const FRAMES: u32 = 180;
const SIZE: usize = 32768;
const ABORT: u32 = 0xff;
const END: u32 = 0xfe;
static WR: AtomicU32 = AtomicU32::new(0);
static RD: AtomicU32 = AtomicU32::new(0);
static SLOTS: [AtomicU32; N as usize] = [const { AtomicU32::new(0) }; N as usize];
static BLOCKED: AtomicU32 = AtomicU32::new(0);
static REQUEST: AtomicU32 = AtomicU32::new(0);
static ANSWER: AtomicU32 = AtomicU32::new(0);
static CLIENT_OK: AtomicU32 = AtomicU32::new(0);

unsafe extern "C" {
    fn koh_worker_start();
    fn koh_call5(a: u32, b: u32, c: u32, d: u32, e: u32) -> i32;
}
fn sys(a: u32, b: u32, c: u32, d: u32) -> i32 {
    unsafe { koh_call5(a, b, c, d, 0) }
}
fn until(mut f: impl FnMut() -> bool) {
    for _ in 0..800 {
        if f() { return; }
        sys(5, 1, 0, 0);
    }
    assert!(f(), "fixture deadline");
}
fn push(word: u32) {
    let w = WR.load(Relaxed);
    until(|| {
        if w - RD.load(Acquire) < N { return true; }
        BLOCKED.fetch_add(1,Relaxed);
        false
    });
    SLOTS[(w % N) as usize].store(word,Relaxed);
    WR.store(w+1,Release);
}
fn pop() -> Option<u32> {
    let r = RD.load(Relaxed);
    if r == WR.load(Acquire) { return None; }
    let word = SLOTS[(r % N) as usize].load(Relaxed);
    RD.store(r+1,Release);
    Some(word)
}
fn launch_worker(mode: usize) -> (i32,*mut u8) {
    let stack = unsafe { std::alloc::alloc_zeroed(layout()) };
    assert!(!stack.is_null());
    let frame = unsafe { stack.add(SIZE-16).cast::<usize>() };
    unsafe { frame.write(mode) };
    let tid = sys(51,1,koh_worker_start as *const () as u32, frame as u32);
    assert!(tid > 0);
    (tid,stack)
}
fn layout() -> std::alloc::Layout { std::alloc::Layout::from_size_align(SIZE,16).unwrap() }
fn join((tid,stack):(i32,*mut u8)) {
    until(||sys(18,21,tid as u32,0)==0);
    unsafe { std::alloc::dealloc(stack,layout()) };
}
#[unsafe(no_mangle)]
unsafe extern "C" fn koh_rust_worker(mode:usize) {
    if mode == 0 {
        REQUEST.store(1,Release);
        until(||ANSWER.load(Acquire)==1);
        REQUEST.store(2,Release);
        until(||ANSWER.load(Acquire)==2);
        CLIENT_OK.store(1,Release);
        return;
    }
    let count = if mode == 1 { FRAMES } else { 6 };
    for n in 0..count { push(n); }
    // A worker submits a terminal request; it never speaks for the authenticated sender.
    push(if mode==1 { END } else { ABORT });
}
fn frame(n:u32) -> [u8;256] {
    std::array::from_fn(|i| (n as u8).wrapping_mul(3).wrapping_add(i as u8))
}
fn child(mode:usize) -> ! {
    assert_eq!(std::env::var("RUST_RELAY_PROBE").as_deref(),Ok("v2 context"));
    let worker=launch_worker(mode);
    until(||BLOCKED.load(Acquire)>0);
    let mut count=0;
    let terminal=loop {
        let mut word=None;
        until(|| { word=pop(); word.is_some() });
        let word=word.unwrap();
        if matches!(word,END|ABORT) { break word; }
        assert_eq!(word,count);
        let b=frame(count);
        if count%2==0 {
            std::io::stdout().write_all(&b).unwrap();
        } else {
            std::io::stderr().write_all(&b).unwrap();
        }
        count+=1;
    };
    assert_eq!(WR.load(Acquire),RD.load(Acquire));
    assert_eq!(count,if mode==1{FRAMES}else{6});
    join(worker);
    std::io::stdout().flush().unwrap();
    std::io::stderr().flush().unwrap();
    if terminal == END { std::process::exit(37); }
    // Negative control: output is not evidence that an exit status was delivered.
    std::fs::write("/tmp0/1/RELAY.OK", b"sent-without-exit").unwrap();
    sys(u32::MAX,0,0,0);
    unreachable!();
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("success")=>child(1),
        Some("negative")=>child(2),
        None=>{},
        _=>panic!("invalid fixture mode")
    }
    let exe=std::env::current_exe().unwrap();
    let client=launch_worker(0);
    until(|| REQUEST.load(Acquire)==1);
    let output=Command::new(&exe).env("RUST_RELAY_PROBE","v2 context").arg("success").output().unwrap();
    assert_eq!(output.status.code(),Some(37));
    let out:Vec<u8>=(0..FRAMES).step_by(2).flat_map(frame).collect();
    let err:Vec<u8>=(1..FRAMES).step_by(2).flat_map(frame).collect();
    assert_eq!(output.stdout,out);
    assert_eq!(output.stderr,err);
    ANSWER.store(1,Release);
    until(|| REQUEST.load(Acquire)==2);
    let e=Command::new(&exe).env("RUST_RELAY_PROBE","v2 context").arg("negative").output().unwrap_err();
    assert_eq!(e.to_string(),"child exited without an unambiguous status report");
    assert_eq!(std::fs::read("/tmp0/1/RELAY.OK").unwrap(),b"sent-without-exit");
    ANSWER.store(2,Release);
    join(client);
    assert_eq!(CLIENT_OK.load(Acquire),1);
    println!("RUST COMMAND WORKER RELAY: PASS");
}
