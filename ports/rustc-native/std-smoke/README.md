# Compile, link and run a Rust std smoke test inside KolibriOS

This is a fixed `println!` fixture for the [native compiler MVP](../mvp/).
The standard library and startup support are built on Linux once. The sample
Rust source itself is compiled, linked and run **inside stock KolibriOS**.
For ordinary Cargo builds on Linux, use the separate [cross-build guide](../../cross-std/).

For an unchanged two-crate example, see [native minigrep](../minigrep/).

## Prepare the guest files on Linux

Complete the [native compiler bootstrap](../mvp/) first. Use the same pinned
Rustup toolchain with `rust-src`; have FASM, GNU binutils, Git and Python 3 on
your PATH. From the repository root:

```sh
bash ports/rustc-native/std-smoke/prepare.sh /path/to/kolibri-mvp /tmp/kolibri-native-std
```

Copy the **contents** of the new directory to the root of a fresh FAT volume
mounted at `/hd0/1` in the guest. Keep the `SYSROOT` tree and the target JSON
filename and bytes unchanged. The test used QEMU x86 with a 256 MiB FAT32
partition, 512 MiB of guest RAM and no network. Do not copy any old
`RESULT.O` or `RUSTAPP.KEX` files.

1. Open `/sys/develop/board`.
2. Run `EXPOBJ.KEX`, `STARTLLD.KEX`, then `STARTSTD.KEX` without waiting
   between the launches. The first two wait for fresh compiler output.
3. Look for `RUSTC OBJECT EXPORT: PASS`, `GUEST RUST NATIVE LINK: PASS`,
   and `NATIVE KOLIBRI STD: PASS`. The output is `/hd0/1/RUSTAPP.KEX`.

For the negative case, start a separate clean boot with a fresh copy of the
guest files, and use `STARTBAD.KEX` instead of `STARTSTD.KEX`. Expect the
type error `E0308` and no `RESULT.O` or `RUSTAPP.KEX`.

This is not a native Cargo distribution or a complete `std` port. The
launchers, default allocator, filename layout and single-file test are fixed.
The test does not establish support for custom allocators, threads, sockets
or arbitrary crates.
