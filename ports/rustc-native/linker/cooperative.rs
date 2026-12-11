//! Use the standard SDK startup for cooperative Command invocations.
use std::ffi::{CString, c_char, c_int};
use std::io::{self, Write};
use std::process::ExitCode;

unsafe extern "C" {
    fn kosld_link_job(
        job: *const c_char,
        emit: extern "C" fn(*const c_char, usize),
    ) -> c_int;
}

extern "C" fn emit_diagnostic(bytes: *const c_char, len: usize) {
    // SAFETY: the C++ linker invokes the callback synchronously with a
    // nonempty slice into its live diagnostic vector.
    let bytes = unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), len) };
    let _ = io::stderr().write_all(bytes);
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(job) = args
        .next()
        .filter(|_| args.next().is_none())
        .and_then(|job| CString::new(job.as_encoded_bytes()).ok())
    else {
        eprintln!("KOSLD: EXPECT ONE JOB PATH");
        return ExitCode::FAILURE;
    };
    // SAFETY: the argument is NUL terminated and remains live through the call.
    let code = unsafe { kosld_link_job(job.as_ptr(), emit_diagnostic) };
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
