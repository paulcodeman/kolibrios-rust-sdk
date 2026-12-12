use core::{pin::Pin, sync::atomic::{AtomicU32,Ordering::*}};
use std::{alloc::{alloc_zeroed,dealloc,Layout},time::{Duration,Instant}};
pub use core::{hint,pin,sync};
pub use std::time;
mod raw_mutex;
mod raw_condvar;
mod raw_parker;
use raw_mutex::Mutex;
use raw_condvar::Condvar;
use raw_parker::Parker;

const STACK:usize=32768;
const LIMIT:Duration=Duration::from_millis(330);
static SEQ:AtomicU32=AtomicU32::new(0);
static HANDLE:AtomicU32=AtomicU32::new(0);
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
    pub type SmallFutex=AtomicU32;
    pub type SmallPrimitive=u32;
    pub fn futex_wait(word:&Futex,expected:u32,timeout:Option<Duration>)->bool {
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
        futex_wake_all(word);
        // This bucket can include other words. Never claim we woke a specific waiter.
        false
    }
    pub fn futex_wake_all(_word:&Futex) {
        SEQ.fetch_add(1,Release);
        if call(77,3,HANDLE.load(Acquire),0x7fff_ffff,0)<0 {ERRORS.fetch_or(2,Relaxed);}
    }
}

struct State {
    id:u32, started:AtomicU32, verdict:AtomicU32, elapsed_ms:AtomicU32,
    word:AtomicU32, mutex:Mutex, cv:Condvar, parker:core::mem::MaybeUninit<Parker>,
}
impl State {
    fn boxed(id:u32)->Box<Self>{
        let mut b=Box::new(Self{id,started:AtomicU32::new(0),verdict:AtomicU32::new(0),
            elapsed_ms:AtomicU32::new(0),word:AtomicU32::new(0),mutex:Mutex::new(),
            cv:Condvar::new(),parker:core::mem::MaybeUninit::uninit()});
        unsafe{Parker::new_in_place(b.parker.as_mut_ptr());}
        b
    }
    fn parker(&self)->Pin<&Parker>{
        // State is held at the same heap address until all threads leave.
        unsafe{Pin::new_unchecked(self.parker.assume_init_ref())}
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn koh_rust_worker(p:*const State){
    let st=unsafe{&*p};
    let now=Instant::now();
    if st.id<=1 {st.mutex.lock();}
    st.started.store(1,Release);
    let woke=match st.id {
        0|1=>unsafe{let r=st.cv.wait_timeout(&st.mutex,LIMIT);st.mutex.unlock();r},
        2|3=>{unsafe{st.parker().park_timeout(LIMIT);}false},
        _=>futex::futex_wait(&st.word,0,Some(LIMIT)),
    };
    st.elapsed_ms.store(now.elapsed().as_millis() as u32,Relaxed);
    st.verdict.store(if woke{1}else{2},Release);
}
fn main(){
    let h=call(77,0,&SEQ as *const AtomicU32 as u32,0,0);
    assert!(h>0);
    HANDLE.store(h as u32,Release);
    let layout=Layout::from_size_align(STACK,16).unwrap();
    let children:Vec<_>=(0..5).map(|id|{
        let state=Box::into_raw(State::boxed(id));
        let stack=unsafe{alloc_zeroed(layout)};
        assert!(!stack.is_null());
        let frame=unsafe{stack.add(STACK-16).cast::<*mut State>()};
        unsafe{frame.write(state);}
        let tid=call(51,1,koh_worker_start as *const () as u32,frame as u32,0);
        assert!(tid>0);
        (tid,state,stack)
    }).collect();
    let state=|i:usize|unsafe{&*children[i].1};
    assert!(until(||children.iter().all(|&(_,p,_)|unsafe{&*p}.started.load(Acquire)==1)
        &&TIMEOUT_SLICES.load(Acquire)>=5));
    // Taking the mutex ensures Condvar 1 has released it and entered its wait protocol.
    state(1).mutex.lock();
    assert!(state(1).verdict.load(Acquire)==0);
    state(1).cv.notify_one();
    unsafe{state(1).mutex.unlock();}
    state(3).parker().unpark();
    // Miss the wake entirely for word 4; bounded slices must notice value change anyway.
    state(4).word.store(1,Release);
    assert!(until(||children.iter().all(|&(tid,_,_)|call(18,21,tid as u32,0,0)==0)));
    for (i,&(_,p,stack)) in children.iter().enumerate(){
        let st=unsafe{Box::from_raw(p)};
        let got=st.verdict.load(Acquire);
        let ms=st.elapsed_ms.load(Relaxed);
        println!("FUTEX case {}: {} {}ms",i,got,ms);
        if i==0||i==2 {
            assert_eq!(got,2);
            assert!(ms>=330 && ms<1000);
        } else {
            assert_eq!(got,if i==3{2}else{1});
            assert!(ms<300);
        }
        unsafe{dealloc(stack,layout);}
    }
    assert!(TIMEOUT_SLICES.load(Acquire)>10);
    assert_eq!(ERRORS.load(Acquire),0);
    let x=AtomicU32::new(2);
    assert!(futex::futex_wait(&x,1,Some(Duration::ZERO)));
    assert!(!futex::futex_wait(&x,2,Some(Duration::ZERO)));
    assert!(!futex::futex_wake(&x));
    assert_eq!(call(77,1,h as u32,0,0),0);
    println!("RUST FUTEX DEADLINE: PASS");
}
