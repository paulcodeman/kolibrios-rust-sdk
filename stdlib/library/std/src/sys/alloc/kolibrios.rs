// Minimal correctness-first process-heap backend. One OS allocation per
// request; no claim of the throughput needed by a compiler.
use crate::alloc::Layout;
use crate::ptr::{self, null_mut};
use crate::sync::atomic::{AtomicBool, Ordering};
use crate::sys::pal::kolibrios::__rust_kos_misc as heap;

static READY: AtomicBool = AtomicBool::new(false);

pub unsafe fn alloc(layout: Layout) -> *mut u8 {
    // This target is single-threaded; OS thread creation is not exposed.
    if !READY.load(Ordering::Relaxed) {
        if unsafe { heap(11, 0) } == 0 { return null_mut(); }
        READY.store(true, Ordering::Relaxed);
    }
    let overhead = size_of::<usize>();
    let align = layout.align().max(align_of::<usize>());
    let Some(size) = layout.size().checked_add(overhead + align - 1) else { return null_mut() };
    if size > i32::MAX as usize { return null_mut(); }
    let raw = unsafe { heap(12, size as u32) } as *mut u8;
    if raw.is_null() { return raw; }
    // Leave room for the original pointer before the aligned address.
    let start = unsafe { raw.add(overhead) };
    let padding = start.align_offset(align);
    let aligned = unsafe { start.add(padding) };
    unsafe { aligned.cast::<*mut u8>().sub(1).write(raw) };
    aligned
}

pub unsafe fn dealloc(ptr: *mut u8, _layout: Layout) {
    let raw = unsafe { ptr.cast::<*mut u8>().sub(1).read() };
    unsafe { heap(13, raw as u32) };
}

pub unsafe fn realloc(ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
    unsafe { super::realloc_fallback(ptr, layout, size) }
}

pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
    let p = unsafe { alloc(layout) };
    if !p.is_null() { unsafe { ptr::write_bytes(p, 0, layout.size()) }; }
    p
}
