# Build the original Rust Book minigrep inside KolibriOS

For the newer workflow using a native `.rlib` and automatic linking by rustc,
see [native direct minigrep](../direct-link/minigrep/).

This fixed test builds two crates in a single guest boot. KolibriOS-hosted
`rustc` compiles the original `lib.rs` and `main.rs`, the native ELF linker
combines their output with a prebuilt standard library, and the resulting
`.kex` searches a file with Cyrillic characters and spaces in its name.
Linux prepares the fixture and the standard library but does not compile
either minigrep source or link its executable.

## Prepare and run

1. On Linux, follow the [native std smoke-test preparation](../std-smoke/).
   Save the resulting directory, including `SYSROOT`. Keep FASM, Git and
   curl on your PATH.
2. Run the following from the SDK repository. It downloads the two pinned
   [Rust Book sample files](https://github.com/rust-lang/book/tree/c976903459e37407cfa6964530ea3469957b3549/listings/ch12-an-io-project/listing-12-24/src)
   and verifies the original Git blob IDs before staging them.

   ```sh
   bash ports/rustc-native/minigrep/prepare.sh /tmp/kolibri-native-std /tmp/kolibri-native-minigrep
   ```

   Add `--opt1` before the two paths to optimize both Rust crates. The
   default leaves optimization off. Allow more time for `--opt1` under QEMU.

3. Copy the contents to the root of a fresh FAT volume mounted as `/hd0/1`
   in KolibriOS. The QEMU test used a 256 MiB FAT32 partition and 512 MiB of
   RAM. Start a fresh guest so the RAM scratch disk is clean.
4. Open `/sys/develop/board` and run `/hd0/1/RUNMINI.KEX` once. The helper
   waits for both library outputs before starting the binary compile, then
   starts the linker only after the main object has been exported.
   Look for `GUEST RUST NATIVE LINK: PASS`, then these two output lines:

   ```text
   Only needle wins
   Another needle match
   ```

The output is `/hd0/1/RUSTAPP.KEX`. The current linker helper starts it once
without arguments, so an initial “not enough arguments” message is expected.
The test then launches the complete executable with the actual search
arguments. Restart with a fresh volume and boot for another build; the
launcher refuses to reuse intermediate output.

The test uses single-codegen-unit objects (with optional level 1 optimization) and separate Rust
metadata rather than native `.rlib` creation. It is not a native Cargo
distribution or a complete `std` port. The separate [rlib fixture](../rlib/)
checks native archive creation. For ordinary Cargo projects built
on Linux, see [cross-builds with experimental std](../../cross-std/).
