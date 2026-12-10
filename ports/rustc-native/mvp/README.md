# Native Rust and ELF linker: experimental MVP

This is a bootstrap for Rust 1.102.0-nightly and LLVM/LLD 23.1.5 on 32-bit
KolibriOS. The example uses a small freestanding Rust function. It is not
a general KolibriOS `std` or Cargo distribution, and is separate from the
usual SDK workflow for building applications on another system.

For a single-file test that uses the standard library, see the
[native std smoke test](../std-smoke/).

For explicit input and output paths, see the [standalone native linker](../linker/).

## Bootstrap on Linux

Use x86-64 Linux, GCC/G++ 14, GNU binutils, Rustup, Python 3 with pip, curl,
patch, dpkg-deb, and FASM. Install the pinned Rust compiler and its tools:

```sh
rustup toolchain install nightly-2026-11-12 --component rust-src --component llvm-tools-preview
bash rebuild-native.sh ./out-native
```

The script pins the Rust and LLVM source revisions. It downloads the i386
GNU headers for compilation only; it does not link Linux libc into a guest
program. CMake/Ninja build LLVM and LLD with the x86 backend and without
threads. GNU C++ and musl sources used by the bootstrap retain their upstream
licenses; the script fetches them rather than checking copies into the SDK.

Files are placed in `out-native/kolibri-mvp`. The two-file compiler layout is
intentional: `RUSTC.KEX` is a small loader, and `RUSTC.BIN` contains the LLVM
compiler image it reads from the same test partition. A single packed compiler
image does not fit the normal loader's 16 MiB limit.

## Run the sample on KolibriOS

Use a disposable FAT disk mounted at `/hd0/1` in a stock KolibriOS guest.
The verification used QEMU x86 with 512 MiB of guest RAM and no network.
Copy these files from the build output to that partition:

- `RUSTC.KEX`, `RUSTC.BIN`, `LINKIT.KEX`, `ENTRY.O`, and `RUSTAPP.LD`;
- `GOOD.RS` and `BAD.RS`;
- `launch-good-ram.kex`, `launch-bad-ram.kex`, `export-object.kex`,
  and `launch-native-linker.kex`.

Open Board. From a fresh disk without `RESULT.O` or `RUSTAPP.KEX`, launch
the object exporter, the native linker launcher, then the Rust launcher
`launch-good-ram.kex`. Do not wait between launching these helpers: the
exporter and linker wait briefly for their inputs. The compiler writes an
object into the guest RAM disk, the exporter copies it to the disposable
partition, and the native linker produces `RUSTAPP.KEX` and launches it.
Look for `GUEST RUST NATIVE LINK: PASS` and
`GUEST RUST OBJECT EXECUTION: PASS`. Neither the Linux compiler nor the Linux
linker is invoked during this guest run.

To try the negative case, start a new boot with a fresh disk without
`RESULT.O` or `RUSTAPP.KEX`, and use `launch-bad-ram.kex` instead.
Expect a Rust type mismatch and no object or executable on the FAT disk.

## Current limits

This first path is intentionally narrow: static ELF32/i386 objects, a
fixed bootstrap disk layout, a single compiler thread, and no LTO.
Temporary compiler output is restricted to the RAM disk. The SDK's
usual cross-build and examples are not modified by this experiment.
The test helpers are not packaged as general-purpose Cargo commands.
