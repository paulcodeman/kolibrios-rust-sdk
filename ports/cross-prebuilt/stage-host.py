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
parser.add_argument("native_zip", type=Path)
parser.add_argument("output", type=Path)
a = parser.parse_args()

def sha256(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

if sha256(a.rustc) != pins[a.host]:
    parser.error("official host rustc checksum mismatch")
if sha256(a.native_zip) != "583a1940926aae02bbcfc43ea83ce79e7b029a9681157c58be6119a5ffeab851":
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

with zipfile.ZipFile(a.native_zip) as z:
    out = a.output / "kolibri"
    out.mkdir()
    for name in ("i686-unknown-kolibrios.json", "ENTRY.O", "RUSTAPP.LD"):
        (out / name).write_bytes(z.read(name))
    for name in z.namelist():
        if name.startswith("SYSROOT/"):
            _, _, kind, target, _, filename = name.split("/")
            assert kind == "RUSTLIB" and "/" not in filename
            assert Path(filename).suffix in {".rmeta", ".rlib"}
            p = out / "sysroot/lib/rustlib" / target / "lib" / filename
        elif name.startswith("LICENSES/"):
            parts = name.split("/")
            assert all(x not in {"", ".", ".."} for x in parts)
            p = a.output.joinpath(*parts)
        else:
            continue
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(z.read(name))
for name in ("compile-kex.py", "hello.rs", "README.md"):
    shutil.copyfile(Path(__file__).with_name(name), a.output / name)
