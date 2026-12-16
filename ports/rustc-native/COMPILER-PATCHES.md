# Reducing the native compiler patch set

Linux and Windows use the pinned upstream host compiler with the shared
KolibriOS target runtime. The native toolchain additionally needs to run the
compiler and its dependencies *on* KolibriOS. Keep these two jobs separate:
don't require a patched desktop compiler to introduce a native OS feature.

## Stock system components

The stock image used for QEMU tests contains `console.obj`, `libio.obj`,
`proc_lib.obj`, `libc.obj` and `dll.obj` in its system library directory.
Presence is not a guarantee of Rust API compatibility:

- [console.obj](https://github.com/KolibriOS/kolibrios/blob/02e71473c3ffcfa750029cd5716546c9b5411926/programs/develop/libraries/console_coff/console.asm)
  has input and length-based output. It is already used by the SDK's system
  console. Use it for interactive I/O; don't treat it as a parent's captured
  child stdout or stderr.
- [libio.obj](https://github.com/KolibriOS/kolibrios/blob/02e71473c3ffcfa750029cd5716546c9b5411926/programs/develop/libraries/libs-dev/libio/libio.asm)
  wraps file access, including seek and directory iteration. Its open-or-create
  path looks up a file and separately calls syscall 70 create, so it is not
  an implementation of exclusive atomic creation.
- [proc_lib.obj](https://github.com/KolibriOS/kolibrios/blob/02e71473c3ffcfa750029cd5716546c9b5411926/programs/develop/libraries/proc_lib/proc_lib.asm)
  exposes file and color dialogs, not a general child wait/status interface.
- [dll.obj](https://github.com/KolibriOS/kolibrios/blob/02e71473c3ffcfa750029cd5716546c9b5411926/programs/develop/libraries/dll/dll.asm)
  exposes the system COFF-object loader and symbol lookup. This is worth testing
  for dependencies whose ABI matches it; it does not by itself establish
  compatibility with Rust proc-macro artifacts or `rustc_driver` dylibs.

## Shared cooperative process status

The Rust startup and exit paths can report a numeric completion code to the
parent that started them. The experimental `std::os::kolibrios::process`
helper also accepts the existing KOSLD status protocol, so `rustc` no longer
owns the start, wait, IPC buffer, or message validation. A child that exits
without a verifiable report is an error, not success. The `--status=` prefix
is reserved for cooperating processes and is not included in their argv.

Run the shared-status probe in `direct-link/process-status.rs` against the
matching sysroot, then verify the resulting KEX using
`KOS_KEX_CASE=process-status`. The higher-level linker tests cover missing
reports and preservation of an existing output.

The opt-in capture variant keeps stdout and stderr separate and uses EOF
for stdin. `std::process::Command::output` uses that capture path for
cooperating SDK Rust KEX binaries specified by an absolute UTF-8 path.
Arguments use the loader's short parameter buffer; longer rustc invocations
can put options in a response file. Cooperating SDK Rust children support
`Command::spawn`, `status`, explicit environment and working directory.
That does not provide generic redirection for third-party KEX files or piped
stdin. Output is bounded; missing terminal reports and incomplete streams
fail closed. The cross-compiler CI exercises
binary data larger than the IPC mailbox. The native
`direct-link/cargo-process-probe.rs` fixture supports checking `rustc -vV`,
a fatal CLI diagnostic, and the pinned Cargo target-info invocation. Build
that probe with the matching cross kit, put it next to the native compiler
and its sysroot on `/hd0/1`, copy `cargo-process.ARG` as `CARGO.ARG`, and
run the probe. This does not run Cargo itself.

The platform interprets both filesystem calendar timestamps and the
machine RTC as UTC, matching the companion KolibriOS Go SDK. The stock
clock interface has one-second resolution and supplies only two year
digits; the Rust wall clock uses the 2000–2099 range for those digits.
File timestamps use full years where the filesystem provides them.

## Patch retirement gates

| Current adaptation | Preferred replacement | Don't remove the exception until |
| --- | --- | --- |
| [Archive writer](mvp/rust-native-archive.patch) | Real exclusive creation in the shared runtime; `TempDir::close` already uses scoped FAT scratch cleanup | Two guest creators racing on one path produce one success; existing bytes survive; native rustc builds and consumes a fresh rlib. |
| [Generic linker response-file compatibility](mvp/rust-native-kosld.patch) | Upstream portable argument-limit error and GNU quoting fixes; use the standard rustc linker launcher on KolibriOS | An actual stock-native compile crosses the 255-byte parameter limit, preserves spaces/Cyrillic and quotes, and does not overwrite or create stale output on failure. |
| Compiler entry and sysroot overrides | Reuse the normal startup/runtime and standard self-location where supported | Native rustc finds its own matching sysroot from a different working directory, including paths containing spaces. |
| Serial codegen and LLVM host changes | Reuse existing portable compiler paths where possible and keep OS-specific dependencies in the platform runtime | Runtime threading/TLS/synchronization and LLVM's host needs have independent tests; unsupported features fail explicitly. |
| mmap, libc types and dynamic loading | Use portable buffered reads where appropriate; use real platform support for mapping or dynamic loading and generic C ABI types where equivalent | Semantics and ABI are verified; no dummy success or fake memory mapping is exposed to applications. |

The packaged-compiler guest test starts two native archive builds for the same
destination and requires one winner. A subsequent build must leave the
winning bytes untouched, a missing input must leave no new archive, and a
fresh KEX must link against the winner and return its value. This tests
archive publication, not atomic `File::create_new` in the shared runtime.

The JSON target, KEX packaging and KolibriOS `std` implementations are platform
support, not per-program workarounds. An upstream target and upstream support
for native host tools are separate milestones. When a prerequisite is missing
on the stock OS, retain the smallest honest exception and record the reason.
