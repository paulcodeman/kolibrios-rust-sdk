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

// argv[0] is not supplied by the caller: kolibri_start copies the loaded
// executable's path into it, separately from the launch parameter string.
pub(crate) fn startup_executable() -> Option<OsString> {
    STARTUP_ARGS.get()?.first().cloned()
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
    // Function 80 can insert the UTF-8 tag after the initial slash.
    // Strip only the encoding marker, not the root slash it follows.
    let path = if let Some(tail) = path.strip_prefix(b"/\x03") {
        if tail.starts_with(b"/") {
            tail.to_vec()
        } else {
            let mut absolute = vec![b'/'];
            absolute.extend_from_slice(tail);
            absolute
        }
    } else {
        path.to_vec()
    };
    let raw = unsafe { CStr::from_ptr(raw.cast()) }.to_bytes();
    use crate::os::kolibrios::process::{StartupArgs, report_exit, take_parent};
    let Ok(raw) = take_parent(raw) else {
        println!("KOLIBRI STARTUP: invalid status parameters");
        return 2;
    };
    let args = match raw {
        StartupArgs::Wide(args) => args,
        StartupArgs::Loader(raw) => match parse::split_launcher_arguments(raw) {
            Ok(args) => args,
            Err(_) => {
                println!("KOLIBRI STARTUP: invalid launch arguments");
                report_exit(2);
                return 2;
            }
        },
    };
    let mut storage: Vec<Vec<u8>> = Vec::new();
    storage.push(path);
    storage.extend(args);
    let mut pointers: Vec<*const u8> = storage.iter_mut().map(|arg| {
        arg.push(0);
        arg.as_ptr()
    }).collect();
    pointers.push(crate::ptr::null());
    crate::os::kolibrios::process::set_native_c_ready(true);
    let code = unsafe { c_main(storage.len() as isize, pointers.as_ptr()) };
    crate::os::kolibrios::process::set_native_c_ready(false);
    report_exit(code);
    code
}
