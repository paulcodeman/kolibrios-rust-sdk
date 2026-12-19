#!/usr/bin/env python3
"""Compile one ordinary Rust binary for KolibriOS using the bundled cross toolchain."""
import argparse
import os
from pathlib import Path
import struct
import subprocess
import tempfile

root = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("source", type=Path)
parser.add_argument("-o", "--output", type=Path)
args = parser.parse_args()
source = args.source.resolve(strict=True)
output = (args.output or source.with_suffix(".kex")).absolute()
if not source.is_file() or source.suffix.lower() != ".rs":
    parser.error("expected a .rs source file")
if output.suffix.lower() != ".kex":
    parser.error("expected a .kex output filename")
if output.exists() or output.is_symlink():
    parser.error(f"output already exists: {output}")

suffix = ".exe" if os.name == "nt" else ""
toolchain = root / "rustc"
rustc = toolchain / "bin" / f"rustc{suffix}"
version = subprocess.check_output([rustc, "-vV"], text=True)
if "commit-hash: 3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1" not in version.splitlines():
    parser.error("rustc does not match the KolibriOS sysroot")
host = next(x.removeprefix("host: ") for x in version.splitlines() if x.startswith("host: "))
linker = toolchain / "lib" / "rustlib" / host / "bin" / f"rust-lld{suffix}"
if not linker.is_file():
    parser.error(f"bundled rust-lld is missing: {linker}")
support = root / "kolibri"
with tempfile.TemporaryDirectory(prefix="kolibri-build-", dir=output.parent) as temp:
    # Exercise the target's normal output naming; only publication uses the user's name.
    built = Path(temp) / "kolibri_app.kex"
    subprocess.run([
        rustc, "-Zunstable-options",
        "--target", "i686-unknown-kolibrios",
        "--sysroot", support / "sysroot",
        "--edition=2024", "--crate-name", "kolibri_app", "--emit=link",
        "-Clto=off", "-Copt-level=1", "-Clinker-flavor=ld.lld", f"-Clinker={linker}",
        "-Clink-arg=--oformat=binary", "-Clink-arg=-m", "-Clink-arg=elf_i386",
        f"-Clink-arg=-T{support / 'RUSTAPP.LD'}", f"-Clink-arg={support / 'ENTRY.O'}",
        source, "--out-dir", temp,
    ], check=True, env=dict(os.environ, RUST_TARGET_PATH=str(support)))
    if not built.is_file():
        parser.error("compiler did not produce the expected .kex filename")
    with built.open("rb") as f:
        header = f.read(36)
    size = built.stat().st_size
    if len(header) != 36 or not header.startswith(b"MENUET01") or size > 16 * 1024 * 1024:
        parser.error("linker did not produce a valid KolibriOS executable")
    _, entry, end, memory, stack, _, _ = struct.unpack_from("<7I", header, 8)
    if not 36 <= entry < end == size <= stack <= memory:
        parser.error("linker produced an invalid KolibriOS executable header")
    # Same-directory hard link does not replace an existing file on either host.
    os.link(built, output)
print(output)
