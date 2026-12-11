KolibriOS native Rust compiler @VERSION@ (i686, experimental)
Source: https://github.com/paulcodeman/kolibrios-rust-sdk/tree/@COMMIT@

Quick start
1. Extract this ZIP on the host. Copy the contents to the root of a fresh
   FAT volume mounted as /hd0/1 in KolibriOS, preserving the SYSROOT tree
   and the UTF-8 sample filename. Keep RUSTC.KEX and RUSTC.BIN together.
2. Start a fresh guest. Open /sys/develop/board and run /hd0/1/MINIBLD.KEX.
   Allow a few minutes on QEMU TCG.
3. Look for MINI NATIVE RLIB: PASS, MINI DIRECT KEX: PASS, and the two
   matching lines. The example creates /hd0/1/MINIGREP.KEX. There is no
   prebuilt minigrep application in this archive.

The example compiles two unmodified upstream Rust sources in KolibriOS.
Running RUSTC.KEX without arguments shows the standard rustc help.
Use --version to show the installed compiler version.
The compiler calls KOSLD automatically to create the executable. Use a
fresh boot and new output paths for repeat builds. The included response
files use absolute paths; keep the volume layout for the quick start.

Limitations: this is an alpha, not Cargo or a complete Rust std port.
Tested with QEMU and a stock KolibriOS image, not physical hardware.
This archive does not change the separate Linux/Windows cross-build SDK.

Upstream source and notices
Rust: https://github.com/rust-lang/rust/tree/3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1
LLVM/LLD: https://github.com/rust-lang/llvm-project/tree/0a5579eb649d3634a9c30ac873300cc2944fa070
GCC/libstdc++: https://github.com/gcc-mirror/gcc/tree/releases/gcc-14.2.0
musl: https://musl.libc.org/releases/musl-1.2.5.tar.gz
Rust Book: https://github.com/rust-lang/book/tree/c976903459e37407cfa6964530ea3469957b3549
See LICENSES for upstream notices. Native patches and build recipes are
in ports/rustc-native at the SDK source commit above.
