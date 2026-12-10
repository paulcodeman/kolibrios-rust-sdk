# Building Rust applications with experimental std for KolibriOS

Build a regular Cargo binary **on x86-64 Linux** and run the resulting `.kex`
in KolibriOS. The compiler stays on Linux; the guest needs neither
`RUSTC.BIN` nor an extra runtime file. This is separate from the
[native compiler experiment](../rustc-native/mvp/).

Install Bash, Git, GNU binutils, Python 3 and the pinned Rust nightly:

```sh
rustup toolchain install nightly-2026-11-12 --component rust-src --component llvm-tools-preview
```

From this SDK repository, run with a Cargo project that has a `Cargo.lock`.
Use a fresh output path and the project's Cargo binary name:

```sh
bash ports/cross-std/build-kex.sh /path/to/project/Cargo.toml binary-name /tmp/APP.KEX
```

Copy the KEX to the guest disk. Open `/sys/develop/board` to see CLI output.
When launching, pass absolute guest file paths; use quotes for paths containing
spaces, e.g. `needle "/hd0/1/Текст с пробелами.txt"`.

The [original Rust Book minigrep](https://github.com/rust-lang/book/tree/c976903459e37407cfa6964530ea3469957b3549/listings/ch12-an-io-project/listing-12-24)
builds without changes to its source or manifest. The shared target, startup,
experimental standard library and KEX layout are provided here.

**Scope:** UTF-8 launcher arguments up to 255 bytes (this adapter's limit),
reading files by absolute path, `std::env::current_exe()` for the
loader-supplied executable path, and stdout/stderr to the same debug board.
The executable path can differ from the current directory; it is not taken
from an argument typed by the user. Like on other OSes, it should not be
treated as a security identity.
Environment variables (including `IGNORE_CASE`), working-directory semantics,
subprocesses, sockets, threads and observable exit statuses are not covered by
this stage. Programs with OS-specific dependencies may still need porting.
No changes to the existing `no_std` SDK.

The Linux and Windows cross kits and the native KolibriOS kit build their
sysroot with [stage-sysroot.sh](kit/stage-sysroot.sh) from the current revision.
Both cross jobs use the same staged artifact. They do not download a sysroot
from an earlier release. The Cargo helper also uses this target, startup and
standard-library source.
