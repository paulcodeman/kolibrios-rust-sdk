use std::cell::Cell;
use std::sync::atomic::{AtomicU32,Ordering::*};
use std::thread::{self, ThreadId};
use std::time::{Duration,Instant};
static RESULT:AtomicU32=AtomicU32::new(0);
static ENTERED:AtomicU32=AtomicU32::new(0);
static GO:AtomicU32=AtomicU32::new(0);
static JOIN_STARTED:AtomicU32=AtomicU32::new(0);
static FIRST:AtomicU32=AtomicU32::new(0);
static SECOND:AtomicU32=AtomicU32::new(0);
static INIT_DROPPED:AtomicU32=AtomicU32::new(0);
struct First(Cell<u32>,Cell<Option<ThreadId>>);
struct Second(Cell<u32>,Cell<Option<ThreadId>>);
struct LaunchState;
impl Drop for LaunchState{fn drop(&mut self){INIT_DROPPED.fetch_add(1,Relaxed);}}
thread_local!{
    static NEXT:Second=const{Second(Cell::new(0),Cell::new(None))};
    static LOCAL:First=const{First(Cell::new(0),Cell::new(None))};
}
unsafe extern "C"{
    fn __rust_kos_probe_fail_thread_launch();
    fn __rust_kos_probe_released_stacks()->u32;
    fn __rust_kos_probe_stop_reaper()->bool;
}
fn until(mut f:impl FnMut()->bool){
    let end=Instant::now()+Duration::from_secs(3);
    while !f(){
        assert!(Instant::now()<end,"thread fixture deadline");
        thread::sleep(Duration::from_millis(10));
    }
}
impl Drop for First {
    fn drop(&mut self){
        let n=self.0.get();
        let id=thread::current().id();
        assert_eq!(self.1.get(),Some(id));
        assert!(LOCAL.try_with(|_| ()).is_err());
        ENTERED.store(n,Release);
        until(||GO.load(Acquire)==n);
        NEXT.with(|slot| {
            assert_eq!(slot.0.get(),0);
            slot.0.set(n);
            slot.1.set(Some(id));
        });
        FIRST.store(n,Release);
    }
}
impl Drop for Second {
    fn drop(&mut self){
        let n=self.0.get();
        assert_eq!(FIRST.load(Acquire),n);
        assert_eq!(self.1.get(),Some(thread::current().id()));
        SECOND.store(n,Release);
    }
}
fn run(n:u32)->u32{
    LOCAL.with(|v|{
        assert_eq!(v.0.get(),0);
        v.0.set(n);
        v.1.set(Some(thread::current().id()));
    });
    RESULT.store(n,Release);
    n*10
}
fn released()->u32{unsafe{__rust_kos_probe_released_stacks()}}
#[inline(never)]
fn many_pages(n: u8) -> u8 {
    // Volatile test of distinct locations in an ordinary, in-bounds Rust array.
    let mut frame=std::mem::MaybeUninit::<[u8; 45_056]>::uninit();
    let p=std::hint::black_box(frame.as_mut_ptr().cast::<u8>());
    let mut sum=0u8;
    for i in 0..11 {
        unsafe { p.add(i*4096).write_volatile(n+i as u8); }
    }
    for i in 0..11 {
        sum=sum.wrapping_add(unsafe {p.add(i*4096).read_volatile()});
    }
    sum
}
fn main(){
    NEXT.with(|t|t.0.set(0xffff));
    // Reserve the secondary key first. It is installed in each worker from
    // the later primary slot, so teardown must scan at least twice.
    let cap=LaunchState;
    unsafe{__rust_kos_probe_fail_thread_launch();}
    let failure=thread::Builder::new().spawn(move||drop(cap));
    assert!(failure.is_err());
    assert_eq!(INIT_DROPPED.load(Relaxed),1);
    assert_eq!(released(),0);
    for n in 1..=4 {
        let start_count=released();
        let worker=thread::spawn(move||run(n));
        until(||RESULT.load(Acquire)==n && ENTERED.load(Acquire)==n && worker.is_finished());
        assert_ne!(FIRST.load(Acquire),n);
        assert_ne!(SECOND.load(Acquire),n);
        assert_eq!(released(),start_count);
        let releaser=thread::spawn(move||{
            until(||JOIN_STARTED.load(Acquire)==n);
            thread::sleep(Duration::from_millis(70));
            GO.store(n,Release);
        });
        let start=Instant::now();
        JOIN_STARTED.store(n,Release);
        assert_eq!(worker.join().unwrap(),n*10);
        assert!(start.elapsed()>=Duration::from_millis(60));
        assert_eq!(FIRST.load(Acquire),n);
        assert_eq!(SECOND.load(Acquire),n);
        releaser.join().unwrap();
        assert_eq!(released(),start_count+2);
    }
    let baseline=released();
    let worker=thread::spawn(||run(5));
    until(||ENTERED.load(Acquire)==5);
    drop(worker);
    assert_eq!(released(),baseline);
    GO.store(5,Release);
    // No new spawn nor join: only the reaper can free this detached stack.
    until(||released()==baseline+1);
    assert_eq!(FIRST.load(Acquire),5);
    assert_eq!(SECOND.load(Acquire),5);
    assert_eq!(NEXT.with(|t|t.0.get()),0xffff);
    assert_eq!(
        thread::Builder::new().stack_size(usize::MAX).spawn(|| ())
            .unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput,
    );
    let large_frame=thread::Builder::new().stack_size(64*1024+1)
        .spawn(||many_pages(13)).unwrap();
    assert_eq!(large_frame.join().unwrap(),198);
    assert!(unsafe{__rust_kos_probe_stop_reaper()});
    println!("RUST STD SPAWN JOIN DETACH: PASS");
}
