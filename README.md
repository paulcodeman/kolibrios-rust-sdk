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

The repository pins `nightly-2026-11-12` through `rust-toolchain` (rustc
`3ef0c22cd`). Its custom target uses `build-std` for `core` and `alloc`, so the
Rust source component is required. Check `rustc -Vv` if a directory override
or environment setting selects a different toolchain.
FASM must be on PATH; `cargo-make`, `cargo-binutils` and LLVM tools are needed by
the example export task. With the selected nightly toolchain installed:

```sh
rustup component add rust-src llvm-tools-preview
cargo install --locked cargo-make --version 0.37.24
cargo install --locked cargo-binutils --version 0.4.0
cargo make --profile production example hwa
```

This is the task defined in `Makefile.toml`; it exports `hwa.kex` in the repository
root through `cargo objcopy`. Other declared examples include `console`, `dark`
and `fs_demo`. Check the exported file, not just Cargo's exit code: a valid
`hwa.kex` is nonempty, starts with `MENUET01`, and has an image-size field at
offset 16 (little-endian), matching the file size. The entry address at offset
12 should be inside the image. From the repository root, an optional check is:

```sh
python3 - <<'PYTHON'
from pathlib import Path
import struct
data = Path('hwa.kex').read_bytes()
if len(data) < 36 or data[:8] != b'MENUET01':
    raise SystemExit('Missing or invalid KolibriOS KEX header')
entry, size = struct.unpack_from('<II', data, 12)
if size != len(data) or not 36 <= entry < size:
    raise SystemExit('KEX image size or entry address is invalid')
print(f'hwa.kex: {size} bytes, entry 0x{entry:x}')
PYTHON
```

This checks the file format, not execution under KolibriOS.

## Contributions and licensing

Use this repository's [issues](https://github.com/paulcodeman/kolibrios-rust-sdk/issues)
and pull requests. The package name, example names and authors in Cargo metadata
are retained for compatibility.

The original README declares MIT. A standalone license file is not present in
the tracked tree; this documentation update does not add or change a license.
