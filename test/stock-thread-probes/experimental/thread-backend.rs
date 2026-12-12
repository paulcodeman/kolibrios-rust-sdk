//! Private MENUET02 spawn/join probe. The exported shutdown is for the test only.
use crate::arch::global_asm;
use crate::cell::UnsafeCell;
use crate::io;
use crate::sync::atomic::{AtomicBool,AtomicU32,Ordering::*};
use crate::thread::ThreadInit;

pub const DEFAULT_MIN_STACK_SIZE:usize=64*1024;
const REAPER_STACK:usize=64*1024;
const CAP:usize=16;
const FREE:u8=0;
const START:u8=1;
const LIVE:u8=2;
const REAP:u8=3;
const DONE:u8=4;
#[derive(Clone,Copy,PartialEq,Eq)]
enum Finish{Pending,Clean,ExitRequest}
#[derive(Clone,Copy)]
struct Entry{ state:u8, generation:u32, tid:u32, stack:usize, detached:bool, finish:Finish }
const EMPTY:Entry=Entry{state:FREE,generation:0,tid:0,stack:0,detached:false,finish:Finish::Pending};
struct State{ slots:[Entry;CAP], reaper_tid:u32, reaper_stack:usize, stop:bool, exit_code:Option<i32>, abrupt:bool }
struct Registry{ busy:AtomicBool, inner:UnsafeCell<State> }
unsafe impl Sync for Registry{}
static REG:Registry=Registry{busy:AtomicBool::new(false),inner:UnsafeCell::new(State{
    slots:[EMPTY;CAP],reaper_tid:0,reaper_stack:0,stop:false,exit_code:None,abrupt:false,
})};
static RELEASED:AtomicU32=AtomicU32::new(0);
static FAIL_LAUNCH:AtomicBool=AtomicBool::new(false);
// Public process identity is the original KEX launch task, not the
// caller's kernel TID. IPC still addresses an actual task, separately.
static PROCESS_ID:AtomicU32=AtomicU32::new(0);
pub(crate) fn register_process_id(){
    let root=crate::os::kolibrios::process::own_pid().expect("querying launch task failed");
    assert!(PROCESS_ID.compare_exchange(0,root,Release,Relaxed).is_ok());
}
pub(crate) fn root_process_id()->u32{
    let id=PROCESS_ID.load(Acquire);
    assert_ne!(id,0);
    id
}


#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_fail_thread_launch(){FAIL_LAUNCH.store(true,Release);}
#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_released_stacks()->u32{RELEASED.load(Acquire)}

struct Guard;
impl Drop for Guard{fn drop(&mut self){REG.busy.store(false,Release);}}
fn with<R>(f:impl FnOnce(&mut State)->R)->R{
    while REG.busy.compare_exchange_weak(false,true,Acquire,Relaxed).is_err(){tick();}
    let _g=Guard;
    f(unsafe{&mut *REG.inner.get()})
}
unsafe extern "C"{
    fn __rust_kos_process_call(a:u32,b:u32,c:u32,d:u32,s:u32)->u32;
    fn __rust_kos_probe_thread_entry();
    fn __rust_kos_probe_tls_cleanup();
}
fn sys(a:u32,b:u32,c:u32,d:u32)->u32{unsafe{__rust_kos_process_call(a,b,c,d,0)}}
fn tick(){sys(5,1,0,0);}
fn gone(tid:u32)->bool{sys(18,21,tid,0)==0}

global_asm!(
    ".global __rust_kos_probe_thread_entry",
    "__rust_kos_probe_thread_entry:",
    "cld", "mov eax,[esp]", "and esp,-16", "sub esp,12", "push eax",
    "call __rust_kos_probe_thread_start",
    "mov eax,-1", "int 0x40", "ud2",
);

#[inline(never)]
fn body(init:Box<ThreadInit>){init.init()();}
struct WorkerInit{slot:usize,generation:u32,init:Box<ThreadInit>}
#[unsafe(no_mangle)]
unsafe extern "C" fn __rust_kos_probe_thread_start(init:*mut WorkerInit){
    if init.is_null(){reap_loop();return;}
    let WorkerInit{slot,generation,init}=*unsafe{Box::from_raw(init)};
    let tid=crate::os::kolibrios::process::own_pid().expect("querying worker task failed");
    with(|s|{
        let entry=&mut s.slots[slot];
        assert_eq!(entry.generation,generation);
        assert!(matches!(entry.state,START|LIVE));
        assert!(entry.tid==0 || entry.tid==tid);
        entry.tid=tid;
    });
    crate::sys::thread_local::key::kolibri_probe_attach();
    body(init);
    unsafe{__rust_kos_probe_tls_cleanup();}
    with(|s|{
        let entry=&mut s.slots[slot];
        assert_eq!(entry.generation,generation);
        assert_eq!(entry.tid,tid);
        entry.finish=Finish::Clean;
    });
}
fn reap_loop(){
    loop{
        let (stop,chosen)=with(|state|{
            if state.stop{return (true,None);}
            for (i,e) in state.slots.iter_mut().enumerate(){
                if e.state==LIVE && gone(e.tid){
                    e.state=REAP;
                    return (false,Some((i,*e)));
                }
            }
            (false,None)
        });
        if stop{return;}
        if let Some((i,claim))=chosen{
            release_stack(claim.stack);
            with(|s|{
                let e=&mut s.slots[i];
                debug_assert!(e.state==REAP && e.generation==claim.generation);
                let detached=e.detached;
                e.stack=0;
                e.state=if detached{FREE}else{DONE};
                // Kernel task disappearance alone is not Rust completion.
                // Never run another task's TLS destructors from the reaper.
                s.abrupt |= claim.finish==Finish::Pending;
                RELEASED.fetch_add(1,Release);
            });
        }else{tick();}
    }
}
const PAGE: usize = 4096;
fn stack_size(len:usize)->io::Result<usize>{
    len.checked_add(PAGE-1).map(|size|size & !(PAGE-1))
        .filter(|&size|size >= PAGE && size <= i32::MAX as usize)
        .ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"invalid stack size"))
}
fn alloc_stack(len:usize)->io::Result<*mut u8>{
    // ThreadInit allocation already initialized the process heap.
    let raw=sys(68,12,len as u32,0) as usize;
    if raw==0{return Err(io::Error::from(io::ErrorKind::OutOfMemory));}
    if raw % PAGE != 0 || raw.checked_add(len).is_none(){
        release_stack(raw);
        return Err(io::Error::other("invalid page-aligned kernel stack"));
    }
    Ok(crate::ptr::with_exposed_provenance_mut(raw))
}
fn release_stack(raw:usize){sys(68,13,raw as u32,0);}
fn launch(stack:*mut u8,len:usize,init:*mut WorkerInit)->u32{
    let frame=unsafe{stack.add(len-16).cast::<*mut WorkerInit>()};
    unsafe{frame.write(init);}
    sys(51,1,__rust_kos_probe_thread_entry as *const () as u32,frame as u32)
}
fn reaper()->io::Result<()>{
    with(|s|{
        if s.stop{return Err(io::Error::other("test reaper stopped"));}
        if s.reaper_tid!=0{return Ok(());}
        let p=alloc_stack(REAPER_STACK)?;
        let tid=launch(p,REAPER_STACK,crate::ptr::null_mut());
        if (tid as i32)<=0{
            release_stack(p.expose_provenance());
            return Err(io::Error::other("could not launch test reaper"));
        }
        s.reaper_stack=p.expose_provenance();
        s.reaper_tid=tid;
        Ok(())
    })
}

pub struct Thread{slot:usize,generation:u32,joined:bool}
impl Thread{
    pub unsafe fn new(stack:usize,init:Box<ThreadInit>)->io::Result<Self>{
        let len=stack_size(stack.max(DEFAULT_MIN_STACK_SIZE))?;
        reaper()?;
        let (slot,generation)=with(|s|{
            if s.exit_code.is_some() || s.abrupt{return None;}
            for (i,e) in s.slots.iter_mut().enumerate(){
                if e.state==FREE && let Some(generation)=e.generation.checked_add(1){
                    *e=Entry{state:START,generation,..EMPTY};
                    return Some((i,generation));
                }
            }
            None
        }).ok_or_else(||io::Error::new(io::ErrorKind::WouldBlock,"test registry full"))?;
        let p=match alloc_stack(len){
            Ok(p)=>p,
            Err(error)=>{
                with(|s|s.slots[slot].state=FREE);
                return Err(error);
            }
        };
        let init=Box::into_raw(Box::new(WorkerInit{slot,generation,init}));
        let tid=if FAIL_LAUNCH.swap(false,AcqRel){u32::MAX}else{launch(p,len,init)};
        if (tid as i32)<=0{
            unsafe{drop(Box::from_raw(init));} release_stack(p.expose_provenance());
            with(|s|s.slots[slot].state=FREE);
            return Err(io::Error::other("failed to launch thread"));
        }
        with(|s|{
            let e=&mut s.slots[slot];
            assert_eq!(e.generation,generation);
            assert!(e.tid==0 || e.tid==tid);
            // The worker may start/finish before the syscall return is published.
            e.state=LIVE;
            e.tid=tid;
            e.stack=p.expose_provenance();
        });
        Ok(Self{slot,generation,joined:false})
    }
    pub fn join(mut self){
        loop{
            let finish=with(|s|{
                let e=&mut s.slots[self.slot];
                debug_assert!(e.generation==self.generation && !e.detached);
                if e.state==DONE {e.state=FREE;Some(e.finish)}else{None}
            });
            if let Some(finish)=finish{
                self.joined=true;
                if finish!=Finish::Clean{rtabort!("Kolibri worker exited without Rust thread completion");}
                return;
            }
            tick();
        }
    }
}
impl Drop for Thread{
    fn drop(&mut self){
        if self.joined{return;}
        with(|s|{
            let e=&mut s.slots[self.slot];
            debug_assert_eq!(e.generation,self.generation);
            if e.state==DONE{e.state=FREE;}else{e.detached=true;}
        });
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_stop_reaper()->bool{
    let v=with(|s|{
        if s.slots.iter().any(|e|e.state!=FREE) || s.reaper_tid==0 || s.stop{return None;}
        s.stop=true;
        Some((s.reaper_tid,s.reaper_stack))
    });
    let Some((tid,stack))=v else{return false};
    for _ in 0..250{
        if gone(tid) {
            release_stack(stack);
            return true;
        }
        tick();
    }
    false
}

// Private supervisor: all participants in this fixture cooperate. No task is forcibly killed.
static SUPERVISED:AtomicBool=AtomicBool::new(false);
pub(crate) fn supervised()->bool{SUPERVISED.load(Acquire)}
fn request_exit(code:i32){with(|s|{if s.exit_code.is_none(){s.exit_code=Some(code);}});}
fn requested()->Option<i32>{with(|s|s.exit_code)}
#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_exit_requested()->bool{requested().is_some()}
pub(crate) fn exit_from_worker(code:i32)->!{
    let tid=crate::os::kolibrios::process::own_pid().expect("querying exiting worker failed");
    with(|s|{
        let entry=s.slots.iter_mut().find(|e|matches!(e.state,START|LIVE) && e.tid==tid)
            .expect("exiting task is not a managed worker");
        entry.finish=Finish::ExitRequest;
        if s.exit_code.is_none(){s.exit_code=Some(code);}
    });
    // No unwinding of user stack for process::exit. The experimental table is
    // process-owned; managed thread completion is still checked by the reaper.
    sys(u32::MAX,0,0,0);
    rtabort!("Kolibri exit syscall returned");
}
// Preview only: one owned request is outstanding at a time. Its submitting
// thread cannot lose the result to another writer because admission stays
// closed until that same call consumes the result. The launch task performs
// the kernel calls, preserving the actual IPC sender and credit mailbox.
const STREAM_CHUNK:usize=256;
enum StreamWork{
    Idle,
    Waiting{stderr:bool,len:usize,data:[u8;STREAM_CHUNK]},
    Sending,
    Result(io::Result<usize>),
    Closed,
}
static STREAM:crate::sync::Mutex<StreamWork>=crate::sync::Mutex::new(StreamWork::Idle);
pub(crate) fn submit_stream(stderr:bool,bytes:&[u8])->io::Result<usize>{
    if bytes.is_empty(){return Ok(0);}
    let len=bytes.len().min(STREAM_CHUNK);
    let mut data=[0;STREAM_CHUNK];
    data[..len].copy_from_slice(&bytes[..len]);
    loop{
        {
            let mut work=STREAM.lock().unwrap();
            match *work{
                StreamWork::Idle=>{*work=StreamWork::Waiting{stderr,len,data};break;}
                StreamWork::Closed=>return Err(io::Error::from(io::ErrorKind::BrokenPipe)),
                _=>{}
            }
        }
        tick();
    }
    loop{
        {
            let mut work=STREAM.lock().unwrap();
            match *work{
                StreamWork::Result(_)=>{
                    let StreamWork::Result(result)=crate::mem::replace(&mut *work, StreamWork::Idle) else {unreachable!()};
                    return result;
                }
                StreamWork::Closed=>return Err(io::Error::from(io::ErrorKind::BrokenPipe)),
                _=>{}
            }
        }
        tick();
    }
}
fn drain_stream(){
    let (stderr,len,data)={
        let mut work=STREAM.lock().unwrap();
        if !matches!(*work,StreamWork::Waiting{..}){return;}
        let StreamWork::Waiting{stderr,len,data}=crate::mem::replace(&mut *work,StreamWork::Sending) else {unreachable!()};
        (stderr,len,data)
    };
    let result=crate::os::kolibrios::process::write_stream(stderr,&data[..len]);
    *STREAM.lock().unwrap()=StreamWork::Result(result);
}

// Only the launch task owns the IPC receiver. The worker hands over
// owned launch data and waits for a verified child status and two EOFs.
use crate::os::kolibrios::process::{CapturedOutput, ChildPipe, WaitHandle};
struct CommandRequest { program:String, payload:String, context:Option<Vec<u8>> }
enum CommandWork {
    Idle,
    Waiting(CommandRequest),
    Active,
    Result(io::Result<CapturedOutput>),
    Closed,
}
static COMMAND:crate::sync::Mutex<CommandWork>=crate::sync::Mutex::new(CommandWork::Idle);
pub(crate) fn submit_command(program:String,payload:String,context:Option<Vec<u8>>)
    ->io::Result<CapturedOutput>
{
    let request=CommandRequest{program,payload,context};
    loop{
        {
            let mut work=COMMAND.lock().unwrap();
            match *work{
                CommandWork::Idle=>{*work=CommandWork::Waiting(request);break;}
                CommandWork::Closed=>return Err(io::Error::from(io::ErrorKind::BrokenPipe)),
                _=>{}
            }
        }
        tick();
    }
    loop{
        {
            let mut work=COMMAND.lock().unwrap();
            match *work{
                CommandWork::Result(_)=>{
                    let CommandWork::Result(result)=crate::mem::replace(&mut *work,CommandWork::Idle) else {unreachable!()};
                    return result;
                }
                CommandWork::Closed=>return Err(io::Error::from(io::ErrorKind::BrokenPipe)),
                _=>{}
            }
        }
        tick();
    }
}
struct NestedCapture {
    handle:WaitHandle,
    pipes:[ChildPipe;2],
    eof:[bool;2],
    output:[Vec<u8>;2],
}
impl NestedCapture {
    fn new(request:CommandRequest)->io::Result<Self>{
        let handle=WaitHandle::start(&request.program,&request.payload,3,request.context.as_deref())?;
        let pid=handle.id();
        Ok(Self{handle,pipes:[ChildPipe::new(pid,0),ChildPipe::new(pid,1)],
            eof:[false;2],output:[Vec::new(),Vec::new()]})
    }
    fn poll(&mut self)->io::Result<Option<CapturedOutput>>{
        let mut bytes=[0u8;4096];
        for i in 0..2{
            if self.eof[i]{continue;}
            if let Some(n)=self.pipes[i].poll_read(&mut bytes)?{
                self.eof[i]=n==0;
                if self.output[0].len()+self.output[1].len()+n>1024*1024{
                    return Err(io::Error::other("nested child output exceeds capture limit"));
                }
                self.output[i].extend_from_slice(&bytes[..n]);
            }
        }
        if self.eof==[true,true] && let Some(code)=self.handle.try_wait()? {
            let [stdout,stderr]=crate::mem::take(&mut self.output);
            return Ok(Some(CapturedOutput{code,stdout,stderr}));
        }
        Ok(None)
    }
}
fn drain_command(active:&mut Option<NestedCapture>){
    if active.is_none(){
        let request={
            let mut work=COMMAND.lock().unwrap();
            if !matches!(*work,CommandWork::Waiting(_)){return;}
            let CommandWork::Waiting(request)=crate::mem::replace(&mut *work,CommandWork::Active) else {unreachable!()};
            request
        };
        match NestedCapture::new(request){
            Ok(child)=>*active=Some(child),
            Err(error)=>{
                *COMMAND.lock().unwrap()=CommandWork::Result(Err(error));
                return;
            }
        }
    }
    let result=match active.as_mut().unwrap().poll(){
        Ok(None)=>return,
        Ok(Some(output))=>Ok(output),
        Err(error)=>Err(error),
    };
    *active=None;
    *COMMAND.lock().unwrap()=CommandWork::Result(result);
}

pub(crate) fn run_supervised(f:impl FnOnce()->i32+Send+'static)->Option<i32>{
    SUPERVISED.store(true,Release);
    static MAIN_RETURNED:AtomicBool=AtomicBool::new(false);
    let work=crate::thread::Builder::new().spawn(move||{
        let code=f();
        MAIN_RETURNED.store(true,Release);
        request_exit(code);
    }).ok()?;
    // Only the original launched task can send the authenticated final frame.
    // Wait for every tracked live/reserved allocation before publishing it.
    let mut nested=None;
    for _ in 0..350{
        drain_stream();
        drain_command(&mut nested);
        let (ready,abrupt)=with(|s|{
            ((s.exit_code.is_some() || s.abrupt) && s.slots.iter().all(|e|matches!(e.state,FREE|DONE)),s.abrupt)
        });
        if ready{
            if abrupt || !MAIN_RETURNED.load(Acquire){
                // If main used process::exit, it has no Rust join result.
                // An unreported kernel exit never becomes a success status.
                drop(work);
            }else if work.join().is_err(){return None;}
            return if __rust_kos_probe_stop_reaper() && !abrupt{requested()}else{None};
        }
        tick();
    }
    *STREAM.lock().unwrap()=StreamWork::Closed;
    *COMMAND.lock().unwrap()=CommandWork::Closed;
    None // No success/status publication for a failed shutdown.
}
