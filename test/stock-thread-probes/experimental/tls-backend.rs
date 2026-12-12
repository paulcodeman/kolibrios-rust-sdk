//! Private experimental Rust-owned TLS registry. Never accesses FS.
use crate::cell::UnsafeCell;
use crate::ptr;
use crate::sync::atomic::{AtomicBool, Ordering::*};
pub type Key=usize;
type Dtor=unsafe extern "C" fn(*mut u8);
const KEYS:usize=64;
const ROWS:usize=17;
const MASK:usize=KEYS-1;
const MAX_GEN:usize=usize::MAX/KEYS;
#[derive(Clone,Copy)]
struct Meta{generation:usize,dtor:Option<Dtor>}
#[derive(Clone,Copy)]
struct Cell{key:Key,value:usize}
const EMPTY:Cell=Cell{key:0,value:0};
#[derive(Clone,Copy)]
struct Row{tid:u32,cells:[Cell;KEYS]}
const EMPTY_ROW:Row=Row{tid:0,cells:[EMPTY;KEYS]};
struct State{keys:[Meta;KEYS],rows:[Row;ROWS],high:u32,retires:u32}
struct Registry{busy:AtomicBool,state:UnsafeCell<State>}
unsafe impl Sync for Registry{}
static REG:Registry=Registry{busy:AtomicBool::new(false),state:UnsafeCell::new(State{
    keys:[Meta{generation:0,dtor:None};KEYS],rows:[EMPTY_ROW;ROWS],high:0,retires:0,
})};
struct Guard;
impl Drop for Guard{fn drop(&mut self){REG.busy.store(false,Release);}}
unsafe extern "C"{fn __rust_kos_process_call(a:u32,b:u32,c:u32,d:u32,s:u32)->u32;}
fn tick(){unsafe{__rust_kos_process_call(5,1,0,0,0);}}
fn with<R>(f:impl FnOnce(&mut State)->R)->R{
    while REG.busy.compare_exchange_weak(false,true,Acquire,Relaxed).is_err(){tick();}
    let _g=Guard;
    f(unsafe{&mut *REG.state.get()})
}
fn tid()->u32{
    // Function 9/current task requires a complete output buffer.
    let mut info=[0u8;1024];
    let status=unsafe{__rust_kos_process_call(9,info.as_mut_ptr() as u32,u32::MAX,0,0)};
    if status==u32::MAX{rtabort!("could not query the current Kolibri TLS owner");}
    let mut bytes=[0u8;4];
    unsafe{ptr::copy_nonoverlapping(info.as_ptr().add(30),bytes.as_mut_ptr(),4);}
    let tid=u32::from_le_bytes(bytes);
    if tid==0{rtabort!("Kolibri TLS got zero task identifier");}
    tid
}
pub(crate) fn attach(){
    let owner=tid();
    let ok=with(|s|{
        if s.rows.iter().any(|r|r.tid==owner){return false;}
        if let Some(row)=s.rows.iter_mut().find(|r|r.tid==0){
            *row=Row{tid:owner,cells:[EMPTY;KEYS]};
            s.high=s.high.max(s.rows.iter().filter(|r|r.tid!=0).count() as u32);
            true
        }else{false}
    });
    if !ok{rtabort!("cannot attach Kolibri TLS row");}
}
pub fn create(dtor:Option<Dtor>)->Key{
    let key=with(|s|{
        for (i,m) in s.keys.iter_mut().enumerate(){
            if m.generation%2==0&&m.generation<MAX_GEN-1{
                m.generation+=1;
                m.dtor=dtor;
                return m.generation*KEYS+i;
            }
        }
        0
    });
    if key==0{rtabort!("Kolibri TLS key table exhausted");}
    key
}
pub unsafe fn destroy(key:Key){
    let ok=with(|s|{
        let Some(m)=s.keys.get_mut(key&MASK)else{return false;};
        if m.generation!=key/KEYS||m.generation%2==0{return false;}
        m.generation+=1;
        m.dtor=None;
        true
    });
    if !ok{rtabort!("invalid Kolibri TLS key");}
}
pub unsafe fn get(key:Key)->*mut u8{
    let owner=tid();
    let value=with(|s|{
        let row=s.rows.iter().find(|r|r.tid==owner)?;
        let cell=row.cells.get(key&MASK)?;
        Some(if cell.key==key{cell.value}else{0})
    });
    let Some(value)=value else{rtabort!("unattached thread tried to read Rust TLS");};
    ptr::with_exposed_provenance_mut(value)
}
pub unsafe fn set(key:Key,value:*mut u8){
    let owner=tid();
    let ok=with(|s|{
        let Some(row)=s.rows.iter_mut().find(|r|r.tid==owner)else{return false;};
        let Some(cell)=row.cells.get_mut(key&MASK)else{return false;};
        *cell=if value.is_null(){EMPTY}else{Cell{key,value:value.expose_provenance()}};
        true
    });
    if !ok{rtabort!("unattached thread tried to write Rust TLS");}
}
#[inline(never)]
fn run_dtors(owner:u32){
    for _ in 0..5{
        let mut ran=false;
        for i in 0..KEYS{
            let claim=with(|s|{
                let row=s.rows.iter_mut().find(|r|r.tid==owner)?;
                let cell=row.cells.get_mut(i)?;
                let meta=s.keys.get(i)?;
                if cell.key==0||cell.key/KEYS!=meta.generation||cell.value==0{return None;}
                let callback=meta.dtor?;
                let value=cell.value;
                *cell=EMPTY;
                Some((callback,value))
            });
            if let Some((callback,value))=claim{
                ran=true;
                unsafe{callback(ptr::with_exposed_provenance_mut(value));}
            }
        }
        if !ran{break;}
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_tls_cleanup(){
    let owner=tid();
    run_dtors(owner);
    crate::rt::thread_cleanup();
    let removed=with(|s|{
        let Some(row)=s.rows.iter_mut().find(|r|r.tid==owner)else{return false;};
        *row=EMPTY_ROW;
        s.retires+=1;
        true
    });
    if !removed{rtabort!("Kolibri TLS row did not retire");}
}
#[unsafe(no_mangle)]
pub extern "C" fn __rust_kos_probe_tls_stat(which:u32)->u32{
    with(|s|match which{
        0=>s.rows.iter().filter(|r|r.tid!=0).count() as u32,
        1=>s.high,2=>s.retires,_=>u32::MAX,
    })
}
