# Shared Rust standard library for KolibriOS

This directory is the single source of the KolibriOS changes to Rust's
standard library. It is not a copy of the complete library.

- [library/std/src/sys/](library/std/src/sys/) contains the KolibriOS-specific
  modules for startup arguments, memory, files, paths and time.
- [upstream.patch](upstream.patch) contains the small changes to existing Rust
  files that register or call those modules.
- [prepare.sh](prepare.sh) applies both to a fresh Rust source tree at commit
  `3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1` (nightly 2026-11-12). The
  build scripts check the compiler revision before preparing the sources.

The [Linux Cargo build](../ports/cross-std/), [shared Linux/Windows kit
builder](../ports/cross-std/kit/stage-sysroot.sh) and [native rustc
bootstrap](../ports/rustc-native/mvp/) all call this same script. Compiler and
LLVM changes live in `ports/rustc-native/`, not here. Application code should
use ordinary `std` wherever possible; the separately maintained
[`kolibrios-abi`](../crates/kolibrios-abi/) crate is for KolibriOS-only APIs
such as GUI and events.

The port does not implement all of Rust `std` yet. For example, directory
removal is nonrecursive and limited to the compiler's scratch volume;
ordinary desktop file APIs are not emulated where the OS does not support them.
