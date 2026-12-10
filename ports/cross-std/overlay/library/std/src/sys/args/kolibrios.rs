use crate::ffi::{CStr, OsString};
use crate::sync::OnceLock;
pub use super::common::Args;

static STARTUP_ARGS: OnceLock<Vec<OsString>> = OnceLock::new();

// Called once before the Rust application main runs. For argc > 0, argv
// must point to argc valid NUL-terminated argument strings.
pub unsafe fn init(argc: isize, argv: *const *const u8) {
    if argc <= 0 || argv.is_null() {
        return;
    }
    // SAFETY: the startup ABI provides a valid C argv array and strings.
    let pointers = unsafe { crate::slice::from_raw_parts(argv, argc as usize) };
    let args = pointers.iter().map(|&ptr| {
        let bytes = unsafe { CStr::from_ptr(ptr.cast()) }.to_bytes().to_vec();
        // KolibriOS OsString uses the raw-bytes platform encoding.
        unsafe { OsString::from_encoded_bytes_unchecked(bytes) }
    }).collect();
    let _ = STARTUP_ARGS.set(args);
}

pub fn args() -> Args {
    Args::new(STARTUP_ARGS.get().cloned().unwrap_or_default())
}

#[path = "kolibrios_parse.rs"]
mod parse;

/// Called by the KEX entry stub using the loader-updated path and parameters.
/// The two pointers must come from the trusted header in this running image.
#[unsafe(no_mangle)]
unsafe extern "C" fn kolibri_start(path: *const u8, raw: *const u8, c_main: unsafe extern "C" fn(isize, *const *const u8) -> i32) -> i32 {
    if path.is_null() || raw.is_null() {
        println!("KOLIBRI STARTUP: missing argv buffers");
        return 2;
    }
    let path = unsafe { CStr::from_ptr(path.cast()) }.to_bytes();
    // Function 80 can tag the absolute executable path as UTF-8.
    let path = path.strip_prefix(b"/\x03").unwrap_or(path);
    let raw = unsafe { CStr::from_ptr(raw.cast()) }.to_bytes();
    let Ok(args) = parse::split_launcher_arguments(raw) else {
        println!("KOLIBRI STARTUP: invalid launch arguments");
        return 2;
    };
    let mut storage: Vec<Vec<u8>> = Vec::new();
    storage.push(path.to_vec());
    storage.extend(args);
    let mut pointers: Vec<*const u8> = storage.iter_mut().map(|arg| {
        arg.push(0);
        arg.as_ptr()
    }).collect();
    pointers.push(crate::ptr::null());
    unsafe { c_main(storage.len() as isize, pointers.as_ptr()) }
}
