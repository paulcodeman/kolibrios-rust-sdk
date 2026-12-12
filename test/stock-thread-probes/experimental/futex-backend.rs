//! Private integration of the upstream futex algorithms on a stable kernel word.
use crate::sync::atomic::{AtomicU32, Ordering::*};
use crate::time::{Duration,Instant};
pub type Futex=AtomicU32;
pub type Primitive=u32;
pub type SmallFutex=AtomicU32;
pub type SmallPrimitive=u32;

const CREATING:u32=u32::MAX;
static SEQ:AtomicU32=AtomicU32::new(0);
static HANDLE:AtomicU32=AtomicU32::new(0);
static CREATED:AtomicU32=AtomicU32::new(0);
static WAIT:AtomicU32=AtomicU32::new(0);
static TIMEOUT:AtomicU32=AtomicU32::new(0);
static ERROR:AtomicU32=AtomicU32::new(0);

unsafe extern "C"{fn __rust_kos_process_call(a:u32,b:u32,c:u32,d:u32,s:u32)->u32;}
fn call(a:u32,b:u32,c:u32,d:u32,s:u32)->i32{
    unsafe{__rust_kos_process_call(a,b,c,d,s) as i32}
}
fn get_handle()->Option<u32>{
    match HANDLE.load(Acquire){
        CREATING=>None,
        0=>{
            if HANDLE.compare_exchange(0,CREATING,AcqRel,Acquire).is_err(){return None;}
            let h=call(77,0,SEQ.as_ptr() as u32,0,0);
            if h<=0{HANDLE.store(0,Release);return None;}
            CREATED.fetch_add(1,Relaxed);
            HANDLE.store(h as u32,Release);
            Some(h as u32)
        }
        h=>Some(h),
    }
}
pub fn futex_wait(word:&Futex,expected:u32,timeout:Option<Duration>)->bool{
    let start=timeout.map(|_|Instant::now());
    loop{
        let generation=SEQ.load(Acquire);
        if word.load(Relaxed)!=expected{return true;}
        let ticks=if let Some(limit)=timeout{
            let elapsed=start.unwrap().elapsed();
            if elapsed>=limit{return false;}
            (limit-elapsed).as_nanos().min(20_000_000).div_ceil(10_000_000) as u32
        }else{2};
        if let Some(h)=get_handle(){
            WAIT.fetch_add(1,Relaxed);
            match call(77,2,h,generation,ticks){
                0|-2=>{},
                -1=>{TIMEOUT.fetch_add(1,Relaxed);},
                _=>{ERROR.fetch_add(1,Relaxed);call(5,1,0,0,0);}
            }
        }else{call(5,1,0,0,0);}
    }
}
pub fn futex_wake(word:&Futex)->bool{
    futex_wake_all(word);
    // This shared kernel word cannot acknowledge wake for the requested address.
    false
}
pub fn futex_wake_all(_word:&Futex){
    SEQ.fetch_add(1,Release);
    let h=HANDLE.load(Acquire);
    if h!=0&&h!=CREATING&&call(77,3,h,0x7fff_ffff,0)<0{
        ERROR.fetch_add(1,Relaxed);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_futex_stat(index:u32)->u32{
    match index{
        0=>CREATED.load(Acquire),1=>WAIT.load(Acquire),2=>TIMEOUT.load(Acquire),
        3=>ERROR.load(Acquire),_=>u32::MAX
    }
}
