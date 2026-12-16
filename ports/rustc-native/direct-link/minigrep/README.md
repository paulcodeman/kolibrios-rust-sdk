# Build Rust Book minigrep with the native compiler and linker

This fixture stages the original Rust Book `lib.rs` and `main.rs`, pinned
by Git blob ID. Inside KolibriOS, native rustc builds the library as a
real `.rlib`. A second rustc invocation uses it via `--extern` and calls
`KOSLD.KEX` automatically to produce a runnable executable. The host
doesn't compile or link either minigrep source.

## Stage and build

First prepare the pinned compiler and standard library by following the
[parent direct-link guide](../). On Linux, with FASM, Git, and curl on your
PATH, run:

```sh
bash ports/rustc-native/direct-link/minigrep/prepare.sh /tmp/native-direct /tmp/native-minigrep
```

Copy the contents of `/tmp/native-minigrep/product` onto a fresh FAT volume
mounted at `/hd0/1` in KolibriOS. Keep the two `.ARG` response files and the
`SYSROOT` tree intact. Boot a fresh guest, open the debug board, and run
`/hd0/1/MINIBLD.KEX` once. The helper waits for each child to exit and
validates its exit-status packet before checking the output. It does not
use the fixed `LINKIT` linker or prebuilt application objects.

Expect `MINI NATIVE RLIB: PASS`, `MINI DIRECT KEX: PASS`, and the two
matching lines `Only needle wins` and `Another needle match`. The library
and application are compiled to fresh paths on the RAM disk; the helper
copies the outputs to `/hd0/1/MINIGREP.RLB` and `/hd0/1/MINIGREP.KEX`.
The assembly helper runs the RAM-disk executable with a quoted Cyrillic
filename containing spaces.

## Regression runner

Run the staged `run-qemu.py` with its `product` directory, the stock ISO
fixture directory, a FAT32 MBR fixture, a fresh results directory, and
`good` or `missing-crate`. For a standalone negative run, first assemble the
capture harness into the staged product:

```sh
fasm -dMISSING_CRATE=1 ports/rustc-native/direct-link/minigrep/MINIBLD.asm /tmp/native-minigrep/product/MISSBLD.KEX
```

The archive verifier assembles this harness automatically, outside the ZIP.
The negative run points the consumer at a nonexistent archive and requires a
fresh library, no executable, and the missing-library diagnostic from the
actual compiler child's stderr. The runner reads a four-byte outcome and the
diagnostic file from the isolated guest disk. `GOOD` means the compiler and
application returned zero; `MISS` means the library built but the consumer
returned one with the expected diagnostic and no KEX. `FAIL` is unexpected.
The negative verification does not depend on the debug board being visible.
Use separate disposable boots and allow several minutes under QEMU TCG.

This shows native compilation and linkage between two unmodified Rust
crates. It does not install Cargo or establish support for arbitrary
dependencies, Linux-specific APIs, or a full Rust standard library.
