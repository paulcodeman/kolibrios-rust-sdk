# Bootstrap the native Rust compiler and linker

On x86-64 Linux, use GCC/G++ 14, GNU binutils, Rustup, Python 3 with pip, curl,
patch, dpkg-deb, and FASM. Install the pinned Rust compiler and its tools, then
run the bootstrap from the repository root:

```sh
rustup toolchain install nightly-2026-11-12 --component rust-src --component llvm-tools-preview
bash ports/rustc-native/mvp/rebuild-native.sh ./out-native
```

The script pins the Rust and LLVM source revisions. It downloads i386 GNU
headers for compilation only; it does not link Linux libc into a guest
program. CMake and Ninja build LLVM and LLD with the x86 backend and without
threads. GNU C++ and musl sources retain their upstream licenses.
The bootstrap also uses Rust's checksum-pinned `libc` crate with a small
KolibriOS target entry for primitive C types. It provides type definitions,
not a POSIX implementation, and is used by the native compiler build only.

The build places `RUSTC.KEX`, `RUSTC.BIN` and `KOSLD.KEX` in
`out-native/kolibri-mvp`. The two-file compiler layout is intentional:
the LLVM compiler image in `RUSTC.BIN` is too large for the standard KEX
loader's 16 MiB limit.

Next, [stage the shared std and run the direct-link test](../direct-link/).
The [native package test](../release/) also verifies the unchanged two-crate
Rust Book program in stock KolibriOS. Native Cargo is not yet supported.
