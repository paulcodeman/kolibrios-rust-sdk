use core::{sync::atomic::{AtomicU32,Ordering::*}};
use std::{alloc::{alloc_zeroed,dealloc,Layout},time::{Duration,Instant}};
pub use core::{cell,hint,sync};
pub use std::time;
mod raw_rwlock;
mod raw_once;
use raw_rwlock::RwLock;
use raw_once::Once;
mod public_fixture {
    pub struct OnceState { pub(crate) inner: crate::raw_once::OnceState }
    pub enum OnceExclusiveState { Incomplete, Poisoned, Complete }
}

const STACK:usize=32768;

static SEQ:AtomicU32=AtomicU32::new(0);
static HANDLE:AtomicU32=AtomicU32::new(0);
static KEY1:AtomicU32=AtomicU32::new(0);
static KEY2:AtomicU32=AtomicU32::new(0);
static TRACK:AtomicU32=AtomicU32::new(1);
static WAKE_ONE:AtomicU32=AtomicU32::new(0);
static WAKE_ALL:AtomicU32=AtomicU32::new(0);
static CALLS:AtomicU32=AtomicU32::new(0);
static TIMEOUT_SLICES:AtomicU32=AtomicU32::new(0);
static ERRORS:AtomicU32=AtomicU32::new(0);

unsafe extern "C" {
    fn koh_call5(a:u32,b:u32,c:u32,d:u32,e:u32)->i32;
    fn koh_worker_start();
}
fn call(a:u32,b:u32,c:u32,d:u32,e:u32)->i32 {unsafe{koh_call5(a,b,c,d,e)}}
fn tick(){call(5,1,0,0,0);}
fn until(mut f:impl FnMut()->bool)->bool{
    for _ in 0..800{if f(){return true;}tick();}
    false
}

mod futex {
    use super::*;
    pub type Futex=AtomicU32;
    pub type Primitive=u32;
    pub fn futex_wait(word:&Futex,expected:u32,timeout:Option<Duration>)->bool {
        if TRACK.load(Relaxed)!=0 {
            let addr=word as *const _ as u32;
            let one=KEY1.compare_exchange(0,addr,AcqRel,Acquire).unwrap_or_else(|x|x);
            if one!=0 && one!=addr { let _=KEY2.compare_exchange(0,addr,AcqRel,Acquire); }
        }
        let start=timeout.map(|_|Instant::now());
        loop {
            let seq=SEQ.load(Acquire);
            if word.load(Relaxed)!=expected {return true;}
            let ticks=if let Some(limit)=timeout {
                let elapsed=start.unwrap().elapsed();
                if elapsed>=limit {return false;}
                let ns=(limit-elapsed).as_nanos().min(20_000_000);
                ns.div_ceil(10_000_000) as u32
            } else {2};
            CALLS.fetch_add(1,Relaxed);
            match call(77,2,HANDLE.load(Acquire),seq,ticks) {
                0|-2=>{},
                -1=>{TIMEOUT_SLICES.fetch_add(1,Relaxed);},
                _=>{ERRORS.fetch_or(1,Relaxed);tick();},
            }
        }
    }
    pub fn futex_wake(word:&Futex)->bool {
        WAKE_ONE.fetch_add(1,Relaxed);
        notify(word);
        // This bucket can include other words. Never claim we woke a specific waiter.
        false
    }
    pub fn futex_wake_all(word:&Futex) {
        WAKE_ALL.fetch_add(1,Relaxed);
        notify(word);
    }
    fn notify(_word:&Futex) {
        SEQ.fetch_add(1,Release);
        if call(77,3,HANDLE.load(Acquire),0x7fff_ffff,0)<0 {ERRORS.fetch_or(2,Relaxed);}
    }
}

const LOOPS:usize=48;
const MAGIC:u32=0x5a31_06fa;
struct Shared {
    rw:RwLock, once:Once, users:AtomicU32, count:AtomicU32, readiness:AtomicU32,
    once_entered:AtomicU32, once_release:AtomicU32, once_approach:AtomicU32, value:AtomicU32,
    done:AtomicU32,
}
struct Arg {id:u32,p:*const Shared}
#[unsafe(no_mangle)]
unsafe extern "C" fn koh_rust_worker(arg:*const Arg){
    let a=unsafe{&*arg};
    let s=unsafe{&*a.p};
    let bit=1<<a.id;
    s.readiness.fetch_or(bit,Release);
    for j in 0..LOOPS {
        if a.id<2 {
            s.rw.read();
            let before=s.users.fetch_add(1,AcqRel);
            let value=s.count.load(Relaxed);
            if j<4{tick();}
            if before>=2||s.count.load(Relaxed)!=value||s.users.fetch_sub(1,AcqRel)>=3 {
                ERRORS.fetch_or(4,Relaxed);
            }
            unsafe{s.rw.read_unlock();}
        }else{
            s.rw.write();
            let users=s.users.swap(9,AcqRel);
            let count=s.count.load(Relaxed);
            if j<4{tick();}
            s.count.store(count+1,Relaxed);
            if users!=0||s.users.swap(0,AcqRel)!=9 {ERRORS.fetch_or(8,Relaxed);}
            unsafe{s.rw.write_unlock();}
        }
    }
    s.once_approach.fetch_or(bit,Release);
    s.once.call(false,&mut |state|{
        if state.inner.is_poisoned()||s.once_entered.fetch_add(1,AcqRel)!=0 {
            ERRORS.fetch_or(16,Relaxed);
        }
        if !until(||s.once_release.load(Acquire)==1) {ERRORS.fetch_or(32,Relaxed);}
        s.value.store(MAGIC,Relaxed);
    });
    if s.value.load(Relaxed)!=MAGIC||!s.once.is_completed(){ERRORS.fetch_or(64,Relaxed);}
    s.done.fetch_or(bit,Release);
}
fn main(){
    let h=call(77,0,&SEQ as *const AtomicU32 as u32,0,0);
    assert!(h>0);
    HANDLE.store(h as u32,Release);
    let s=Box::new(Shared{rw:RwLock::new(),once:Once::new(),users:AtomicU32::new(0),
        count:AtomicU32::new(0),readiness:AtomicU32::new(0),once_entered:AtomicU32::new(0),
        once_release:AtomicU32::new(0),once_approach:AtomicU32::new(0),value:AtomicU32::new(0),
        done:AtomicU32::new(0)});
    s.rw.write();
    let layout=Layout::from_size_align(STACK,16).unwrap();
    let children:Vec<_>=(0..4).map(|id|{
        let state=Box::into_raw(Box::new(Arg{id,p:&*s}));
        let stack=unsafe{alloc_zeroed(layout)};
        assert!(!stack.is_null());
        let frame=unsafe{stack.add(STACK-16).cast::<*mut Arg>()};
        unsafe{frame.write(state);}
        let tid=call(51,1,koh_worker_start as *const () as u32,frame as u32,0);
        assert!(tid>0);
        (tid,state,stack)
    }).collect();
    assert!(until(||s.readiness.load(Acquire)==15 && KEY2.load(Acquire)!=0 && TIMEOUT_SLICES.load(Acquire)>2));
    assert_ne!(KEY1.load(Acquire),KEY2.load(Acquire));
    assert_eq!(s.count.load(Relaxed),0);
    TRACK.store(0,Relaxed);
    // Both RwLock words queued behind main. The runtime must make progress
    // even though our wake-one deliberately returns false.
    unsafe{s.rw.write_unlock();}
    assert!(WAKE_ONE.load(Relaxed)>0 && WAKE_ALL.load(Relaxed)>0);
    assert!(until(||s.once_approach.load(Acquire)==15 && s.once_entered.load(Acquire)==1));
    let calls=CALLS.load(Relaxed);
    assert!(until(||CALLS.load(Relaxed)>=calls+3));
    assert_eq!(s.done.load(Acquire),0);
    assert_eq!(s.value.load(Relaxed),0);
    s.once_release.store(1,Release);
    assert!(until(||children.iter().all(|&(tid,_,_)|call(18,21,tid as u32,0,0)==0)));
    for (_,p,stack) in children {
        unsafe {drop(Box::from_raw(p));dealloc(stack,layout);}
    }
    assert_eq!(s.done.load(Acquire),15);
    assert_eq!(s.users.load(Relaxed),0);
    assert_eq!(s.count.load(Relaxed),(2*LOOPS) as u32);
    assert_eq!(s.once_entered.load(Acquire),1);
    assert_eq!(ERRORS.load(Relaxed),0);
    let forced=Once::new();
    forced.call(false,&mut |x|{assert!(!x.inner.is_poisoned()); x.inner.poison();});
    assert!(!forced.is_completed());
    forced.call(true,&mut |x|assert!(x.inner.is_poisoned()));
    assert!(forced.is_completed());
    assert_eq!(call(77,1,h as u32,0,0),0);
    println!("RUST SHARED RW ONCE: PASS");
}
