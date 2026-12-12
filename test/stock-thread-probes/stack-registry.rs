use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::alloc::{alloc_zeroed, dealloc, Layout};
const SIZE: usize = 32768;
const FREE:u32=0;
const RESERVED:u32=1;
const LIVE:u32=2;
const DONE:u32=3;
const CAP:usize=4;
static SLOTS:[Slot;CAP]=[const { Slot::new() };CAP];
static STOP:AtomicBool=AtomicBool::new(false);
static ALLOC:AtomicU32=AtomicU32::new(0);
static FREED:AtomicU32=AtomicU32::new(0);
static EARLY:AtomicU32=AtomicU32::new(0);
struct Slot {
 phase:AtomicU32, generation:AtomicU32, stack:AtomicU32, tid:AtomicU32,
 detached:AtomicBool, release:AtomicBool, result:AtomicU32, reaped:AtomicU32,
}
impl Slot {
 const fn new()->Self { Self {
 phase:AtomicU32::new(FREE),generation:AtomicU32::new(0),stack:AtomicU32::new(0),tid:AtomicU32::new(0),
 detached:AtomicBool::new(false),release:AtomicBool::new(false),result:AtomicU32::new(0),reaped:AtomicU32::new(0)
 } }
}
#[derive(Clone,Copy)]
struct Ticket { idx:usize, generation:u32 }
#[derive(Debug,PartialEq)]
enum Failure { Full, Alloc, Launch }
unsafe extern "C" { fn koh_call5(a:u32,b:u32,c:u32,d:u32,e:u32)->i32; fn koh_worker_start(); }
fn sys(a:u32,b:u32,c:u32,d:u32)->i32 { unsafe { koh_call5(a,b,c,d,0) } }
fn sleep(){ sys(5,1,0,0); }
fn gone(tid:u32)->bool { sys(18,21,tid,0)==0 }
fn until(mut f:impl FnMut()->bool) { for _ in 0..250 { if f(){return} sleep() } assert!(f()); }
fn layout()->Layout { Layout::from_size_align(SIZE,16).unwrap() }
fn stack()->u32 {
 let p=unsafe { alloc_zeroed(layout()) } as u32;
 if p!=0 { ALLOC.fetch_add(1,Relaxed); }
 p
}
fn free(p:u32) {
 assert_ne!(p,0);
 unsafe { dealloc(p as *mut u8,layout()); }
 FREED.fetch_add(1,Relaxed);
}
fn start(p:u32,arg:u32)->i32 {
 let frame=(p as usize+SIZE-16) as *mut u32;
 unsafe { frame.write(arg); }
 sys(51,1,koh_worker_start as *const () as u32,frame as u32)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn koh_rust_worker(arg:u32) {
 if arg==u32::MAX {
  while !STOP.load(Acquire) {
   for s in &SLOTS {
    // Single reaper; no other actor may change LIVE or free its stack.
    if s.phase.load(Acquire)==LIVE && gone(s.tid.load(Relaxed)) {
     free(s.stack.swap(0,Relaxed));
     s.reaped.store(s.generation.load(Relaxed),Release);
     s.phase.store(DONE,Release);
    }
    if s.phase.load(Acquire)==DONE && s.detached.load(Acquire) {
     // The root only requests recycle; it never writes FREE on the success path.
     s.phase.store(FREE,Release);
    }
   }
   sleep();
  }
  return;
 }
 let s=&SLOTS[arg as usize];
 s.result.store(s.generation.load(Relaxed),Release);
 while !s.release.load(Acquire) { sleep(); }
}
// Only the root creates tickets. No publication after a failed launch.
fn spawn(early:bool,inject_launch_failure:bool)->Result<Ticket,Failure> {
 let (idx,s)=SLOTS.iter().enumerate().find(|(_,s)|s.phase.compare_exchange(FREE,RESERVED,AcqRel,Relaxed).is_ok()).ok_or(Failure::Full)?;
 let generation=s.generation.load(Relaxed).checked_add(1).unwrap();
 s.generation.store(generation,Relaxed);
 s.detached.store(false,Relaxed);
 s.release.store(early,Relaxed);
 s.result.store(0,Relaxed);
 let p=stack();
 if p==0 { s.phase.store(FREE,Release);return Err(Failure::Alloc) }
 let tid=if inject_launch_failure {-1} else { start(p,idx as u32) };
 if tid<=0 {
  free(p);
  s.phase.store(FREE,Release);
  return Err(Failure::Launch);
 }
 if early {
  until(||gone(tid as u32)); // Real exit before the positive TID becomes visible to the reaper.
  assert_eq!(s.phase.load(Acquire),RESERVED);
  assert_ne!(s.reaped.load(Acquire),generation);
  EARLY.fetch_add(1,Relaxed);
 }
 s.tid.store(tid as u32,Relaxed);
 s.stack.store(p,Relaxed);
 s.phase.store(LIVE,Release);
 Ok(Ticket{idx,generation})
}
fn valid(t:Ticket)->Option<&'static Slot> {
 let s=&SLOTS[t.idx];
 (s.phase.load(Acquire)!=FREE && s.generation.load(Relaxed)==t.generation).then_some(s)
}
fn join(t:Ticket) {
 let s=valid(t).unwrap();
 assert!(!s.detached.load(Acquire));
 until(||s.phase.load(Acquire)==DONE);
 assert_eq!(s.result.load(Acquire),t.generation);
 assert_eq!(s.reaped.load(Acquire),t.generation);
 s.detached.store(true,Release);
 until(||s.phase.load(Acquire)==FREE);
}
fn main() {
 let p=stack();
 assert_ne!(p,0);
 let reaper=start(p,u32::MAX);
 assert!(reaper>0);
 for _ in 0..12 {
  assert_eq!(spawn(false,true).err(),Some(Failure::Launch));
  let early=spawn(true,false).unwrap();
  join(early);
  let live:[Ticket;CAP]=std::array::from_fn(|_|spawn(false,false).unwrap());
  assert_eq!(spawn(true,false).err(),Some(Failure::Full));
  assert!(valid(early).is_none());
  for t in live {
   let s=valid(t).unwrap();
   until(||s.result.load(Acquire)==t.generation);
   assert!(!gone(s.tid.load(Relaxed)));
   assert_ne!(s.reaped.load(Acquire),t.generation);
  }
  let [joined,detached,late_detach,fourth]=live;
  let s=valid(detached).unwrap();
  s.detached.store(true,Release);
  s.release.store(true,Release);
  // No join and no new spawn before reclamation. The reaper owns the allocation.
  until(||s.phase.load(Acquire)==FREE);
  assert_eq!(s.reaped.load(Acquire),detached.generation);
  let s=valid(late_detach).unwrap();
  s.release.store(true,Release);
  until(||s.phase.load(Acquire)==DONE);
  s.detached.store(true,Release);
  until(||s.phase.load(Acquire)==FREE);
  assert_eq!(s.reaped.load(Acquire),late_detach.generation);
  for t in [joined,fourth] { valid(t).unwrap().release.store(true,Release); join(t); }
 }
 STOP.store(true,Release);
 until(||gone(reaper as u32));
 free(p);
 assert_eq!(EARLY.load(Relaxed),12);
 assert_eq!(ALLOC.load(Relaxed),73);
 assert_eq!(FREED.load(Relaxed),73);
 println!("RUST STACK REGISTRY: PASS");
}
