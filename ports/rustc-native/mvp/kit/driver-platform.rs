//! KolibriOS adapter for the upstream compiler driver.
use std::process::ExitCode;

core::arch::global_asm!(include_str!("driver-entry.s"), options(att_syntax));

pub(super) fn main() -> ExitCode {
    // All parameter parsing is performed by the same KolibriOS std startup as
    // normal Rust applications. Preserve raw bytes until diagnostics can report
    // a non-UTF-8 command line without an implicit std::env::args panic.
    let mut args = Vec::new();
    for arg in std::env::args_os() {
        let Ok(value) = arg.into_string() else {
            eprintln!("rustc: launch arguments must be UTF-8");
            return ExitCode::FAILURE;
        };
        args.push(value);
    }
    if args.is_empty() {
        eprintln!("rustc: missing startup arguments");
        return ExitCode::FAILURE;
    }
    if args.len() == 1 {
        // Keep double-clicking RUSTC.KEX useful without changing explicit args.
        args.push("--version".into());
    }
    let mut callbacks = rustc_driver::TimePassesCallbacks::default();
    rustc_driver::compiler_entrypoint(&args, &mut callbacks);
    ExitCode::SUCCESS
}

#[unsafe(no_mangle)]
unsafe fn __getrandom_v03_custom(_dest: *mut u8, _len: usize) -> Result<(), getrandom::Error> {
    Err(getrandom::Error::UNSUPPORTED)
}
