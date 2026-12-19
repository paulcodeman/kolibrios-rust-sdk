//! Use the standard SDK startup for cooperative Command invocations.
#![feature(rename_noreplace)]

use std::ffi::{CStr, CString, c_char, c_int};
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

unsafe extern "C" {
    fn kosld_link_job(
        job: *const c_char,
        layout_dir: *const c_char,
        emit: extern "C" fn(*const c_char, usize),
        publish: extern "C" fn(*const c_char, *const c_char, usize) -> bool,
    ) -> c_int;
    fn kosld_link_args(
        argv: *const *const c_char,
        count: usize,
        layout_dir: *const c_char,
        emit: extern "C" fn(*const c_char, usize),
        publish: extern "C" fn(*const c_char, *const c_char, usize) -> bool,
    ) -> c_int;
}

extern "C" fn emit_diagnostic(bytes: *const c_char, len: usize) {
    // SAFETY: the C++ linker invokes the callback synchronously with a
    // nonempty slice into its live diagnostic vector.
    let bytes = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), len) };
    let _ = io::stderr().write_all(bytes);
}

extern "C" fn publish(output: *const c_char, bytes: *const c_char, len: usize) -> bool {
    // SAFETY: the linker invokes us synchronously with a live NUL-terminated
    // output path and a nonempty validated KEX byte range.
    let output = unsafe { CStr::from_ptr(output) };
    let bytes = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), len) };
    let result = (|| {
        let output = output.to_str().map_err(|_| io::ErrorKind::InvalidInput)?;
        // One invocation per process; live SDK linker processes have different
        // IDs. Don't reuse pre-existing staging files. As with other PID-named
        // workspace scratch, this assumes cooperating processes on the RAM disk.
        let stage = format!("/tmp0/1/.kosld-{:08x}.tmp", std::process::id());
        if fs::exists(&stage)? {
            return Err(io::Error::other("staging path already exists"));
        }
        let result = fs::write(&stage, bytes).and_then(|()| fs::rename_noreplace(&stage, output));
        if result.is_err() {
            let _ = fs::remove_file(&stage);
        }
        result
    })();
    if let Err(error) = result {
        let _ = writeln!(io::stderr(), "KOSLD: CANNOT PUBLISH OUTPUT: {error}");
        false
    } else {
        true
    }
}

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1)
        .map(|arg| CString::new(arg.as_encoded_bytes()))
        .collect::<Result<Vec<_>, _>>();
    let Ok(args) = args else {
        eprintln!("KOSLD: NUL IN ARGUMENT");
        return ExitCode::FAILURE;
    };
    let layout_dir = match args.as_slice() {
        [flag, flavor, ..] if flag.as_bytes() == b"-flavor" && flavor.as_bytes() == b"gnu" => {
            std::env::current_exe().ok().and_then(|path| {
                let dir = path.parent().filter(|dir| dir.is_absolute())?;
                CString::new(dir.as_os_str().as_encoded_bytes()).ok()
            })
        }
        _ => None,
    };
    let layout_dir_ptr = layout_dir.as_ref().map_or(std::ptr::null(), |dir| dir.as_ptr());
    // SAFETY: all arguments and the optional directory are NUL-terminated and
    // remain live through the synchronous call. argv has exactly args.len() entries.
    let code = match args.as_slice() {
        [job] => unsafe { kosld_link_job(job.as_ptr(), std::ptr::null(), emit_diagnostic, publish) },
        // rustc's standard LLD launcher keeps "-flavor gnu" outside
        // the response file even after it retries an oversized command.
        [flag, flavor, job]
            if flag.as_bytes() == b"-flavor"
                && flavor.as_bytes() == b"gnu"
                && job.as_bytes().starts_with(b"@") =>
        {
            unsafe { kosld_link_job(job.as_ptr(), layout_dir_ptr, emit_diagnostic, publish) }
        }
        [] => {
            eprintln!("KOSLD: EXPECT JOB PATH OR LINKER ARGUMENTS");
            return ExitCode::FAILURE;
        }
        args => {
            let argv = args.iter().map(|arg| arg.as_ptr()).collect::<Vec<_>>();
            unsafe { kosld_link_args(argv.as_ptr(), argv.len(), layout_dir_ptr, emit_diagnostic, publish) }
        }
    };
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
