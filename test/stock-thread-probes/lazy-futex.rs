use core::{marker::PhantomData,sync::atomic::{AtomicU32,Ordering::*}};
use std::alloc::{alloc_zeroed,dealloc,Layout};

const STACK: usize = 32768;
const LOOPS: u32 = 128;
// Intentionally use a single bucket: two distinct mutex predicates collide.
static SEQ: AtomicU32 = AtomicU32::new(0);
static HANDLE: AtomicU32 = AtomicU32::new(0);
const INIT: u32 = u32::MAX;
static ATTEMPTS: AtomicU32 = AtomicU32::new(0);
static CREATED: AtomicU32 = AtomicU32::new(0);
static FALLBACK: AtomicU32 = AtomicU32::new(0);
static CREATING: AtomicU32 = AtomicU32::new(0);
static ALLOW_CREATE: AtomicU32 = AtomicU32::new(0);
static WAKE_CALLS: AtomicU32 = AtomicU32::new(0);
static TIMEOUTS: AtomicU32 = AtomicU32::new(0);
static WAITED: AtomicU32 = AtomicU32::new(0);
static FIRST: AtomicU32 = AtomicU32::new(0);
static GO: AtomicU32 = AtomicU32::new(0);
static ERROR: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" {
    fn koh_call5(a:u32,b:u32,c:u32,d:u32,e:u32)->i32;
    fn koh_worker_start();
}
fn call(a:u32,b:u32,c:u32,d:u32,e:u32)->i32 { unsafe { koh_call5(a,b,c,d,e) } }
fn tick() { call(5,1,0,0,0); }
fn until(mut f:impl FnMut()->bool)->bool {
    for _ in 0..800 { if f() { return true; } tick(); }
    false
}
fn get_handle(try_fail:bool)->Option<u32> {
    match HANDLE.load(Acquire) {
        0 => {},
        INIT => return None,
        n => return Some(n),
    }
    if HANDLE.compare_exchange(0,INIT,AcqRel,Acquire).is_err() {return None;}
    ATTEMPTS.fetch_add(1,Relaxed);
    // Inject a single failure without making a real syscall with invalid data.
    let result=if try_fail {-1} else {
        CREATING.store(1,Release);
        if !until(||ALLOW_CREATE.load(Acquire)!=0) {-1}
        else {call(77,0,&SEQ as *const AtomicU32 as u32,0,0)}
    };
    if result<=0 {
        HANDLE.store(0,Release);
        None
    } else {
        CREATED.fetch_add(1,Relaxed);
        HANDLE.store(result as u32,Release);
        Some(result as u32)
    }
}
struct Lock { held:AtomicU32 }
struct Guard<'a> { l:&'a Lock, _not_send:PhantomData<*mut()> }
impl Lock {
    fn new()->Self { Self { held:AtomicU32::new(0) } }
    fn acquire(&self,first_wait:u32)->Option<Guard<'_>> {
        // Per-operation cap is for the test only, not a Mutex API policy.
        for _ in 0..400 {
            let generation = SEQ.load(Acquire);
            if self.held.compare_exchange(0,1,Acquire,Relaxed).is_ok() {
                return Some(Guard {l:self,_not_send:PhantomData});
            }
            WAITED.fetch_or(first_wait,Release);
            let Some(handle)=get_handle(false) else {
                FALLBACK.fetch_add(1,Relaxed);
                tick();
                continue;
            };
            let waited = call(77,2,handle,generation,2);
            match waited {
                0|-2 => {},
                -1 => { TIMEOUTS.fetch_add(1,Relaxed); },
                _ => {ERROR.fetch_or(1,Relaxed); return None;}
            }
        }
        None
    }
    fn release(&self,notify:bool) {
        self.held.store(0,Release);
        SEQ.fetch_add(1,Release);
        let handle=HANDLE.load(Acquire);
        if notify && handle!=0 && handle!=INIT {
            WAKE_CALLS.fetch_add(1,Relaxed);
            if call(77,3,handle,0x7fff_ffff,0)<0 { ERROR.fetch_or(2,Relaxed); }
        }
    }
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {self.l.release(true);}
}
struct Counter { l:Lock, value:AtomicU32, inside:AtomicU32 }
impl Counter {
    fn new()->Self {Self {l:Lock::new(),value:AtomicU32::new(0),inside:AtomicU32::new(0)}}
    fn inc(&self,delay:bool)->bool {
        let Some(_g) = self.l.acquire(0) else {return false;};
        let exclusive = self.inside.fetch_add(1,Relaxed)==0;
        let old = self.value.load(Relaxed);
        if delay {tick();}
        self.value.store(old+1,Relaxed);
        exclusive && self.inside.fetch_sub(1,Relaxed)==1
    }
}
struct Shared{ counters:[Counter;2], done:AtomicU32 }
struct State{ shared:*const Shared, id:u32 }
#[unsafe(no_mangle)]
unsafe extern "C" fn koh_rust_worker(state:*const State) {
    let st = unsafe {&*state};
    let sh = unsafe {&*st.shared};
    let flag=1u32<<st.id;
    {
        let Some(_g) = sh.counters[st.id as usize].l.acquire(flag) else {
            ERROR.fetch_or(4,Relaxed); return;
        };
        FIRST.fetch_or(flag,Release);
        if !until(||GO.load(Acquire)!=0) { ERROR.fetch_or(8,Relaxed); return; }
    }
    for i in 0..LOOPS {
        for c in &sh.counters {
            if !c.inc(i < 6) {ERROR.fetch_or(16,Relaxed); return;}
        }
    }
    sh.done.fetch_or(flag,Release);
}
fn main() {
    assert_eq!(get_handle(true),None);
    assert_eq!(HANDLE.load(Acquire),0);
    let ptr=Box::into_raw(Box::new(Shared{
        counters:[Counter::new(),Counter::new()],done:AtomicU32::new(0),
    }));
    let sh=unsafe {&*ptr};
    let layout=Layout::from_size_align(STACK,16).unwrap();
    // Initial holds are managed explicitly so A can simulate a missed notification.
    assert!(sh.counters[0].l.held.compare_exchange(0,1,Acquire,Relaxed).is_ok());
    assert!(sh.counters[1].l.held.compare_exchange(0,1,Acquire,Relaxed).is_ok());
    let spawn=|id|{
        let state=Box::into_raw(Box::new(State{shared:ptr,id}));
        let stack=unsafe{alloc_zeroed(layout)};
        assert!(!stack.is_null());
        unsafe{
            let frame=stack.add(STACK-16).cast::<*mut State>();
            frame.write(state);
            (call(51,1,koh_worker_start as *const () as u32,frame as u32,0),stack,state)
        }
    };
    let children=[spawn(0),spawn(1)];
    assert!(children[0].0>0&&children[1].0>0&&children[0].0!=children[1].0);
    assert!(until(||WAITED.load(Acquire)==3 && CREATING.load(Acquire)==1 && FALLBACK.load(Acquire)>0));
    assert_eq!(HANDLE.load(Acquire),INIT);
    assert_eq!(ATTEMPTS.load(Acquire),2);
    // Unlock a separate held lock while the kernel handle is not yet published.
    let held = Lock { held: AtomicU32::new(1) };
    let seq = SEQ.load(Acquire);
    held.release(true);
    assert_eq!(SEQ.load(Acquire),seq+1);
    assert_eq!(WAKE_CALLS.load(Acquire),0);
    ALLOW_CREATE.store(1,Release);
    assert!(until(||TIMEOUTS.load(Acquire)>0));
    sh.counters[0].l.release(false);
    assert!(until(|| FIRST.load(Acquire)==1));
    assert_eq!(WAKE_CALLS.load(Acquire),0);
    assert!(TIMEOUTS.load(Acquire)>0);
    sh.counters[1].l.release(true);
    assert!(until(||FIRST.load(Acquire)==3));
    GO.store(1,Release);
    assert!(until(||children.iter().all(|&(tid,_,_)|call(18,21,tid as u32,0,0)==0)));
    for (_,stack,state) in children {
        unsafe {drop(Box::from_raw(state));dealloc(stack,layout);}
    }
    assert_eq!(sh.done.load(Acquire),3);
    assert_eq!(ERROR.load(Acquire),0);
    assert!(sh.counters.iter().all(|x|x.value.load(Acquire)==2*LOOPS&&x.inside.load(Acquire)==0));
    let old=&sh.counters[0].l as *const Lock as usize;
    let moved=unsafe{*Box::from_raw(ptr)};
    assert_ne!(&moved.counters[0].l as *const Lock as usize,old);
    assert!(moved.counters[0].inc(false));
    assert_eq!(moved.counters[0].value.load(Acquire),2*LOOPS+1);
    assert_eq!(ATTEMPTS.load(Acquire),2);
    assert_eq!(CREATED.load(Acquire),1);
    // Retire only in a quiescent test, not while callers could hold a loaded handle.
    let handle=HANDLE.swap(0,AcqRel);
    assert!(handle>0 && handle!=INIT);
    assert_eq!(call(77,1,handle,0,0),0);
    assert_eq!(HANDLE.load(Acquire),0);
    println!("RUST LAZY FUTEX: PASS");
}
