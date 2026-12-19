# Standalone native KolibriOS linker

`KOSLD.KEX` links ELF32/i386 inputs into a flat KolibriOS executable using
the ported LLVM LLD. It takes explicit input and output names and does not
run the application it creates.

## Build and use

First prepare the pinned [native Rust and LLVM build](../mvp/).
From the SDK repository, pass its build directory (the parent directory
containing `llvm-build-kit` and `target-driver`) and a new output filename:

```sh
bash ports/rustc-native/linker/build.sh /path/to/out-native /tmp/KOSLD.KEX
```

In KolibriOS, open the debug board and launch `KOSLD.KEX` with the absolute
path to a text job file as its one launch parameter. For example, a job
stored at `/hd0/1/job.txt` could contain:

```text
/hd0/1/my app.KEX
/hd0/1/my layout.ld
/hd0/1/start.o
/hd0/1/main.o
```

Lines are: new output path ending in `.kex`, linker script, then the input
files. Put each path on its own line, using absolute guest paths. Spaces
in paths are literal; do not add quotes in the job file. A successful job
prints `KOSLD: PASS`. Link errors and invalid executable headers do not
publish an output. Use a fresh output name and do not have another program
writing to that path concurrently; this port does not implement atomic
exclusive creation.

Alternatively, prefix an absolute GNU response-file name with `@`, for
example `@/hd0/1/job.rsp`. Put `-o` and the fresh absolute `.kex` path in
that file along with `-T`, the absolute linker script, and input paths.
LLVM's GNU response tokenizer supports quoting, backslash escapes, and
UTF-8 paths. KOSLD accepts one bounded response file (16 KiB) and validates
its arguments before calling LLD; it does not expand nested `@files`.
The original job formats continue to work with the new KOSLD.
In the cooperative `-flavor gnu` compiler invocation only, omitting
`-T` selects `RUSTAPP.LD` and `ENTRY.O` beside KOSLD. An explicit
script retains the original inputs and must provide its own startup
object. A legacy one-argument job still needs its explicit layout.

The native compiler now sends a GNU response file to its companion KOSLD.
Keep both executables from the same kit: older KOSLD versions do not accept
this new invocation. The parent still requires an explicit completion
report from the expected linker PID. This is not a general process API
or a complete LLD command line, and does not add LTO or native Cargo.

For the compiler-driven protocol, see [native direct linking](../direct-link/).

The same binary also accepts a single job path (or `@response-file`) via
`std::process::Command` in the matching KolibriOS SDK. When capturing output,
linker diagnostics are on stderr and the exit status is the linker's real
result. The existing status-only and manual job formats remain supported.
Native rustc still stages its output and verifies the link before publication.
