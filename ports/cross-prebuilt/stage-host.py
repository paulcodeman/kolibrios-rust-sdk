#!/usr/bin/env python3
"""Assemble the pinned official host rustc and the verified KolibriOS target runtime."""
import argparse
import hashlib
from pathlib import Path
import shutil
import tarfile
import zipfile

pins = {
    "x86_64-unknown-linux-gnu": "67e94fee687d6fc8bbbf515f1bd67cead67334252bff3a015c7dcfb0e5beaa81",
    "x86_64-pc-windows-msvc": "af7023f219d5ce301163382407caa47f90017dc1864a96f4c0b07271e3252fb8",
}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("host", choices=pins)
parser.add_argument("rustc", type=Path)
parser.add_argument("target_zip", type=Path)
parser.add_argument("--target-sha256", required=True)
parser.add_argument("output", type=Path)
a = parser.parse_args()

def sha256(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

if sha256(a.rustc) != pins[a.host]:
    parser.error("official host rustc checksum mismatch")
if sha256(a.target_zip) != a.target_sha256:
    parser.error("KolibriOS target bundle checksum mismatch")
a.output.mkdir()
with tarfile.open(a.rustc) as t:
    t.extractall(a.output, filter="data")
host_tree = a.output / f"rustc-nightly-{a.host}"
assert (host_tree / "rustc" / "bin").is_dir()
shutil.move(host_tree / "rustc", a.output / "rustc")
notice = a.output / "HOST-NOTICES"
notice.mkdir()
for name in ("COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT", "README.md", "version", "git-commit-hash"):
    if (host_tree / name).is_file():
        shutil.copyfile(host_tree / name, notice / name)
shutil.rmtree(host_tree)
for symbols in (a.output / "rustc").rglob("*.pdb"):
    symbols.unlink()

with zipfile.ZipFile(a.target_zip) as z:
    out = a.output / "kolibri"
    out.mkdir()
    for name in ("i686-unknown-kolibrios.json", "ENTRY.O", "RUSTAPP.LD"):
        (out / name).write_bytes(z.read(name))
    prefix = "SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB/"
    libdir = out / "sysroot/lib/rustlib/i686-unknown-kolibrios/lib"
    libdir.mkdir(parents=True)
    for name in z.namelist():
        if not name.startswith(prefix) or name.endswith("/"):
            continue
        filename = name.removeprefix(prefix)
        if "/" in filename or "\\" in filename or Path(filename).suffix not in {".rmeta", ".rlib"}:
            parser.error(f"unexpected target library path: {name}")
        with (libdir / filename).open("xb") as f:
            f.write(z.read(name))
    notices = 0
    for name in z.namelist():
        if not name.startswith("LICENSES/crates/") or name.endswith("/"):
            continue
        parts = name.split("/")
        if len(parts) != 4 or any(p in {"", ".", ".."} or "\\" in p or ":" in p for p in parts):
            parser.error(f"unexpected notice path: {name}")
        dest = a.output.joinpath(*parts)
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as f:
            f.write(z.read(name))
        notices += 1
    if not notices:
        parser.error("target bundle does not contain crate notices")
    if len(list(libdir.glob("libstd-*.rlib"))) != 1 or len(list(libdir.glob("libstd-*.rmeta"))) != 1:
        parser.error("target bundle does not contain a unique std library and metadata")
root = Path(__file__).resolve().parents[2]
shutil.copytree(root / "examples", a.output / "examples", ignore=shutil.ignore_patterns("README.md", "target"))
for name in ("kolibrios-abi", "kolibrios-app-ui", "kolibrios-console"):
    shutil.copytree(root / "crates" / name, a.output / "crates" / name,
                    ignore=shutil.ignore_patterns("target"))
shutil.copyfile(a.output / "examples" / "hello.rs", a.output / "hello.rs")
for name in ("compile-kex.py", "README.md"):
    shutil.copyfile(Path(__file__).with_name(name), a.output / name)
