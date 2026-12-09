# KolibriOS Rust SDK

Experimental Rust library and examples for KolibriOS. The Cargo package is named
`kos`; the repository slug is `kolibrios-rust-sdk`. Low-level bindings and custom
target support are under development, and a successful build does not establish
that every syscall or application works correctly.

## Structure

- [src/](src/) — bindings, allocation, modules and syscall assembly.
- [examples/](examples/) — examples declared in [Cargo.toml](Cargo.toml).
- [i686-kolibri.json](i686-kolibri.json) and [link.x](link.x) — target and linker layout.
- [build.rs](build.rs) — invokes FASM and tracks assembly/linker inputs.
- [Makefile.toml](Makefile.toml) — cargo-make build and binary-export tasks.
- [test/](test/) — additional experimental source snippets.

## Build

```sh
git clone https://github.com/paulcodeman/kolibrios-rust-sdk.git
cd kolibrios-rust-sdk
```

The repository selects nightly Rust through `rust-toolchain`. Its custom target
uses `build-std` for `core` and `alloc`, so the Rust source component is required.
FASM must be on PATH; `cargo-make`, `cargo-binutils` and LLVM tools are needed by
the example export task. With the selected nightly toolchain installed:

```sh
rustup component add rust-src llvm-tools-preview
cargo install cargo-make cargo-binutils
cargo make --profile production example hwa
```

This is the task defined in `Makefile.toml`; it exports `hwa.kex` in the repository
root through `cargo objcopy`. Other declared examples include `console`, `dark`
and `fs_demo`. Toolchain versions and custom-target support may require matching
the development environment. Building or running KolibriOS binaries was not part
of the documentation update.

To check only the FASM build script on a POSIX host, without building the
KolibriOS target, run `sh test/fasm-build.sh` with host `rustc` and FASM
available. An assembler failure stops Cargo before linking; the build does
not reuse the previous syscall object.

## Contributions and licensing

Use this repository's [issues](https://github.com/paulcodeman/kolibrios-rust-sdk/issues)
and pull requests. The package name, example names and authors in Cargo metadata
are retained for compatibility.

The original README declares MIT. A standalone license file is not present in
the tracked tree; this documentation update does not add or change a license.
