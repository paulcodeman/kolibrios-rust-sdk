use std::sync::{Arc,Condvar,Mutex,Once,RwLock};
use std::sync::atomic::{AtomicU32,Ordering::*};
use std::thread;
use std::time::{Duration,Instant};
const TICK:Duration=Duration::from_millis(10);
const NOTIFY_LIMIT:Duration=Duration::from_millis(800);
static INIT:Once=Once::new();
static INIT_COUNT:AtomicU32=AtomicU32::new(0);
unsafe extern "C"{
    fn __rust_kos_probe_futex_stat(index:u32)->u32;
    fn __rust_kos_probe_tls_stat(which:u32)->u32;
    fn __rust_kos_probe_released_stacks()->u32;
    fn __rust_kos_probe_stop_reaper()->bool;
}
fn stat(index:u32)->u32{unsafe{__rust_kos_probe_futex_stat(index)}}
fn released()->u32{unsafe{__rust_kos_probe_released_stacks()}}
fn until(mut f:impl FnMut()->bool){
    let end=Instant::now()+Duration::from_secs(3);
    while !f(){
        assert!(Instant::now()<end,"synchronization fixture deadline");
        thread::sleep(TICK);
    }
}
fn mutex_once_rwlock(){
    let shared=Arc::new((Mutex::new(0u32),RwLock::new(0u32),AtomicU32::new(0)));
    let workers:Vec<_>=(0..4).map(|id|{
        let shared=shared.clone();
        thread::spawn(move||{
            INIT.call_once(||{
                thread::sleep(Duration::from_millis(70));
                INIT_COUNT.fetch_add(1,Relaxed);
            });
            assert_eq!(INIT_COUNT.load(Relaxed),1);
            for _ in 0..18 {
                let mut m=shared.0.lock().unwrap();
                assert_eq!(shared.2.fetch_add(1,AcqRel),0);
                let before=*m;
                thread::sleep(TICK);
                *m=before+1;
                assert_eq!(shared.2.fetch_sub(1,AcqRel),1);
                drop(m);
                if id%2==0 {
                    let mut w=shared.1.write().unwrap();
                    let before=*w;
                    thread::sleep(TICK);
                    *w=before+1;
                }else{
                    let r=shared.1.read().unwrap();
                    let before=*r;
                    thread::sleep(TICK);
                    assert_eq!(*r,before);
                }
            }
        })
    }).collect();
    for h in workers{h.join().unwrap();}
    assert_eq!(*shared.0.lock().unwrap(),72);
    assert_eq!(*shared.1.read().unwrap(),36);
    // Moving an unlocked mutex must not invalidate any kernel futex address.
    let (moved,_,_)=Arc::try_unwrap(shared).unwrap();
    assert_eq!(*moved.lock().unwrap(),72);
}
fn condvars(){
    for wake in [true,false]{
        let pair=Arc::new((Mutex::new(false),Condvar::new(),AtomicU32::new(0)));
        let p=pair.clone();
        let limit=if wake{NOTIFY_LIMIT}else{Duration::from_millis(180)};
        let h=thread::spawn(move||{
            let guard=p.0.lock().unwrap();
            let start=Instant::now();
            p.2.store(1,Release);
            let (g,r)=p.1.wait_timeout_while(guard,limit,|v| !*v).unwrap();
            (*g,r.timed_out(),start.elapsed())
        });
        until(||pair.2.load(Acquire)!=0);
        if wake {
            *pair.0.lock().unwrap()=true;
            pair.1.notify_one();
        }else{
            // A real notification without changing the user predicate must not
            // end wait_timeout_while or reset its overall budget.
            for _ in 0..3{thread::sleep(TICK);pair.1.notify_all();}
        }
        let (ready,timed,elapsed)=h.join().unwrap();
        assert_eq!((ready,timed),(wake,!wake));
        if wake{assert!(elapsed<limit);}else{assert!(elapsed>=limit);}
    }
}
fn parkers(){
    let ready=Arc::new(AtomicU32::new(0));
    let r=ready.clone();
    let h=thread::spawn(move||{
        r.store(1,Release);
        let start=Instant::now();
        thread::park_timeout(NOTIFY_LIMIT);
        start.elapsed()
    });
    until(||ready.load(Acquire)!=0);
    thread::sleep(Duration::from_millis(30));
    h.thread().unpark();
    let elapsed=h.join().unwrap();
    assert!(elapsed<NOTIFY_LIMIT);
    let elapsed=thread::spawn(||{
        let limit=Duration::from_millis(150);
        let start=Instant::now();
        thread::park_timeout(limit);
        start.elapsed()
    }).join().unwrap();
    assert!(elapsed>=Duration::from_millis(150));
}
fn tls_stat(which:u32)->u32{unsafe{__rust_kos_probe_tls_stat(which)}}
fn stress(){
    let retired=tls_stat(2);
    assert_eq!(tls_stat(0),1);
    let stacks=released();
    assert_eq!(stat(0),1);
    for n in 0..420{
        let h=thread::spawn(move||n+1);
        if n%2==0{assert_eq!(h.join().unwrap(),n+1);}else{drop(h);}
        until(||released()==stacks+n+1);
        if (n+1)%70==0{assert_eq!(stat(0),1);assert_eq!(tls_stat(0),1);assert_eq!(tls_stat(2),retired+n+1);}
    }
    assert_eq!(released(),stacks+420);
    assert_eq!(stat(3),0);
    assert!((2..=5).contains(&tls_stat(1)));
}
fn main(){
    mutex_once_rwlock();
    condvars();
    parkers();
    assert!(stat(1)>0&&stat(2)>0);
    stress();
    assert!(unsafe{__rust_kos_probe_stop_reaper()});
    println!("RUST OWNED TLS RESOURCE STRESS: PASS");
}
