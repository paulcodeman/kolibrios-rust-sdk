# KolibriOS Rust SDK

Experimental Rust library and examples for KolibriOS. The Cargo package is named
`kos`; the repository slug is `kolibrios-rust-sdk`. Low-level bindings and custom
target support are under development, and a successful build does not establish
that every syscall or application works correctly.

## Choose a build path

- **Linux or Windows host → KolibriOS:** the [cross-compiler kits](ports/cross-prebuilt/)
  compile a regular Rust source with `fn main()` against the shared experimental `std`.
- **Compiler running inside KolibriOS:** download the [native alpha release](https://github.com/paulcodeman/kolibrios-rust-sdk/releases/tag/v0.1.0-alpha.1).
- **Small freestanding applications:** the original examples below use `no_std`
  and the SDK entry point `kol_main`. That entry point is not needed by either
  of the standard-library build paths above.

## Structure

- [src/](src/) — bindings, allocation, modules and syscall assembly.
- [examples/](examples/) — examples declared in [Cargo.toml](Cargo.toml).
- [i686-kolibri.json](i686-kolibri.json) and [link.x](link.x) — target and linker layout.
- [build.rs](build.rs) — invokes FASM and tracks assembly/linker inputs.
- [Makefile.toml](Makefile.toml) — cargo-make build and binary-export tasks.
- [test/](test/) — additional experimental source snippets.

To build an ordinary Cargo app on Linux, see [experimental KolibriOS std](ports/cross-std/).

## Build

```sh
git clone https://github.com/paulcodeman/kolibrios-rust-sdk.git
cd kolibrios-rust-sdk
```

Install [Rustup](https://rustup.rs/), Python 3 and FASM. Put FASM on
your PATH. Rustup reads the checked-in version of nightly and installs
`rust-src` and `llvm-tools-preview`. Run from the repository root:

```sh
python3 tools/build_kex.py --locked
python3 tools/build_kex.py --locked --example hwa
```

All examples are exported to `target/kex/` by default: `hwa`, `dark`,
`console`, `bf`, `fs_demo`, and `tiny_wc`. Use `--debug` for a debug build or
`--out-dir` to choose another folder. Each export checks the MENUET01
header, load size, entry point and stack bounds. The build stops on
FASM errors rather than linking a previous syscall object. The older
cargo-make export commands remain available.

## Native Windows (no WSL)

Install [Rustup](https://rustup.rs/), Python 3, and the x64 MSVC toolchain
from [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio)
(the **Desktop development with C++** workload with a Windows SDK).
The MSVC linker is for the Windows-hosted Cargo build script. Rust's LLD
and LLVM tools produce the KolibriOS executable; Visual Studio is not
the target runtime.

Extract the [console build of FASM](https://flatassembler.net/download.php).
In PowerShell, point the current session to its `FASM.EXE` (not `FASMW.EXE`):

```powershell
$env:FASM = 'C:\Tools\FASM\FASM.EXE'
python tools/build_kex.py --locked
python tools/build_kex.py --locked --example hwa
python test/native-build.py
```

If `FASM.EXE` is already on PATH, omit `$env:FASM`. Outputs are in
`target\kex` and run in KolibriOS, not in Windows. The same PowerShell
command can build a separate project as described below, with `python`
in place of `python3`. The Windows CI job checks an SDK checkout and a
downstream project whose paths contain spaces.

## Build a separate application

1. Run `cargo new --bin --edition 2021 hello-kolibri`. Copy the SDK's
   `rust-toolchain.toml`, `i686-kolibri.json`, `link.x` and
   `.cargo/config.toml` into the corresponding locations in the new project.
2. Add a path dependency on your SDK checkout and abort-on-panic profiles:

```toml
[dependencies]
kos = { path = "../kolibrios-rust-sdk" }

[profile.dev]
panic = "abort"

[profile.release]
panic = "abort"
```

3. Use a freestanding entry point, for example:

```rust
#![no_std]
#![no_main]

use kos::system::debug_write;

#[no_mangle]
pub extern "C" fn kol_main() {
    debug_write("Hello from Rust!\n");
}
```

4. From the new project, run
   `python3 ../kolibrios-rust-sdk/tools/build_kex.py --bin hello-kolibri`.
   Launch `target/kex/hello-kolibri.kex` in KolibriOS and open its debug board.

The SDK aligns the stack before calling `kol_main` and terminates the
process if it returns. Use `core` and `alloc`, not `std`. Libraries that
require a hosted OS, threads or sockets are not automatically portable.
The current heap is for single-threaded applications. The examples cover
windows, input, console and file reads; they do not imply all KolibriOS
syscalls are supported. Console input is system-encoded (typically CP866);
use `Console::read_line` for raw bytes and `fs::read_at` for UTF-8 paths.

Run `sh test/fasm-build.sh` for the host-only FASM regression test and
`sh test/downstream.sh` to check a separate Cargo app. Both scripts use
POSIX shell; the Linux test does not certify Windows.

## Port an existing command-line tool in stages

[Miniature `wc` port](ports/wc/README.md): the same Rust counting code runs in
a host CLI and in KolibriOS. Only the entry point, filename source, reads and
output are adapted. Tools that already isolate their logic from `std` need
fewer changes. For larger programs, port dependencies and OS features one at
a time; this SDK is not a drop-in `std` port.

## Native compiler experiment

[Experimental native compiler and linker MVP](ports/rustc-native/mvp/):
a freestanding Rust sample compiles, links and runs in stock KolibriOS
without a host compiler or linker during the guest run. Normal SDK
cross-compilation is unchanged.

[Direct native linking](ports/rustc-native/direct-link/): let native rustc
invoke the companion linker and write a fresh `.KEX` from one Rust source.

[Earlier std and upstream tokenizer experiment](ports/rustc-native/).

## Contributions and licensing

Use this repository's [issues](https://github.com/paulcodeman/kolibrios-rust-sdk/issues)
and pull requests. The package name, example names and authors in Cargo metadata
are retained for compatibility.

The original README declares MIT. A standalone license file is not present in
the tracked tree; this documentation update does not add or change a license.
