# Rust for KolibriOS

Build 32-bit KolibriOS applications in Rust with a regular `fn main()`.
The experimental compiler and standard library are available in three kits:
cross-compilers for x64 Linux and Windows, and a compiler that runs directly
inside KolibriOS.

## Quick start: Linux and Windows

Download and extract your archive from
[GitHub Releases](https://github.com/paulcodeman/kolibrios-rust-sdk/releases/tag/v0.1.0-alpha.1).
The cross kits include Rust and the linker. You need Python 3.11 or newer,
but no separate Rust installation, FASM, Visual Studio, or WSL.

**Linux** (from the extracted directory):

```sh
python3 compile-kex.py hello.rs -o HELLO.KEX
```

**Windows** (PowerShell, from the extracted directory):

```powershell
py -3 compile-kex.py hello.rs -o HELLO.KEX
```

Use a new output filename on a local filesystem that supports hard links.
Copy `HELLO.KEX` to KolibriOS, open its debug board (`/sys/develop/board`),
and run the program. It prints `CROSS KOLIBRI STD: PASS`.

## Examples

- [Hello world](examples/hello.rs): a single file with `fn main()` and `println!`.
  This is the same source included in both cross kits.
- [More examples](examples/): system console, Brainfuck, file reading,
  line/word/byte counts, a button counter, and a light/dark toggle. The same
  sources run on Windows and Linux with a terminal UI.
- [Minigrep](ports/rustc-native/direct-link/minigrep/): the unchanged Rust Book
  example. It takes arguments and searches a text file. The native kit includes
  its source and a build launcher; on Linux it also builds with the
  [Cargo cross-build helper](ports/cross-std/).

## Build inside KolibriOS

Extract the native release archive to the root of a FAT disk mounted as
`/hd0/1`. Keep the `SYSROOT` directory and the compiler and linker files
together. Open the debug board and run `MINIBLD.KEX`. It compiles the bundled
Rust sources and creates a fresh `MINIGREP.KEX` inside KolibriOS.
See the [native kit instructions](ports/rustc-native/release/README.TXT)
for the run arguments and expected output.

## What works today

All three kits use the same [target sources and sysroot build](ports/cross-std/).
Fixes to the standard library, startup or linker layout are picked up when
building new kits; they do not change archives already published. The alpha supports regular `fn main()`, formatted output,
launcher arguments and file reads. It is not a full port of `std`:
threads, networking and subprocesses are not covered by this release.
The prebuilt cross wrapper compiles single binaries; the separate Linux
Cargo helper supports Cargo projects. Cargo does not yet run natively.

## Port an existing Rust program

Start with ordinary Rust and `std` for files, arguments, collections and
memory. Keep KolibriOS-specific code behind an adapter. For example,
[app-port](examples/app-port/) uses native windows and consoles on KolibriOS,
and the terminal on Linux and Windows.

Only use the [low-level KolibriOS ABI](crates/kolibrios-abi/) when your
application needs system features the adapter does not cover. The existing
`kos` library remains available to freestanding downstream projects and
shares those native bindings; it is not required for new `std` applications.

For contributors: [shared target and std sources](ports/cross-std/),
[cross-kit packaging](ports/cross-prebuilt/) and
[native compiler packaging](ports/rustc-native/release/).

## Issues and licensing

Report problems in [GitHub Issues](https://github.com/paulcodeman/kolibrios-rust-sdk/issues).
The original SDK README declares MIT. The release archives include notices
for the third-party components they ship.
