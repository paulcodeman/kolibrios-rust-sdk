#!/usr/bin/env python3
"""Package a staged native minigrep fixture and upstream notices, without rebuilding it."""
import argparse
import hashlib
from pathlib import Path
import re
import struct
import zipfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("product", type=Path)
parser.add_argument("notices", type=Path)
parser.add_argument("version")
parser.add_argument("source_commit")
parser.add_argument("output", type=Path)
args = parser.parse_args()
if not re.fullmatch(r"v\d+\.\d+\.\d+-alpha\.\d+", args.version):
    parser.error("expected a vMAJOR.MINOR.PATCH-alpha.N version")
if not re.fullmatch(r"[a-f0-9]{40}", args.source_commit):
    parser.error("expected the full source commit SHA")
if args.output.exists() or args.output.is_symlink() or args.output.suffix != ".zip":
    parser.error("choose a fresh .zip path")
required = {
    "RUSTC.KEX", "RUSTC.BIN", "KOSLD.KEX", "RUSTAPP.LD", "ENTRY.O",
    "i686-unknown-kolibrios.json", "MINIBLD.KEX", "MINILIB.RS", "MINIMAIN.RS",
    "MINILIB.ARG", "MINIMAIN.ARG", "Текст с пробелами.txt",
}
files = {}
for name in required:
    p = args.product / name
    assert p.is_file() and not p.is_symlink() and p.stat().st_size, name
    files[name] = p
libs = args.product / "SYSROOT"
for path in libs.rglob("*"):
    assert not path.is_symlink(), path
    if path.is_file():
        assert path.suffix in {".rlib", ".rmeta"} and path.stat().st_size, path
        files[path.relative_to(args.product).as_posix()] = path
assert any(name.endswith(".rlib") and "/libstd-" in name for name in files), "missing std"
assert files["RUSTC.BIN"].stat().st_size > 16 * 1024 * 1024
for name in ("RUSTC.KEX", "KOSLD.KEX", "MINIBLD.KEX"):
    size = files[name].stat().st_size
    with files[name].open("rb") as f:
        header = f.read(36)
    assert 36 < size <= 16 * 1024 * 1024, name
    if name == "KOSLD.KEX" and header[:4] == b"KPCK":
        unpacked, method = struct.unpack_from("<II", header, 4)
        assert method == 1 and size < unpacked <= 64 * 1024 * 1024, name
    else:
        assert header[:8] == b"MENUET01", name
        assert struct.unpack_from("<I", header, 16)[0] == size, name
for name, expected in {
    "MINILIB.RS": "0c48286dedc4b11780da60886f74c6c9f009b4bc",
    "MINIMAIN.RS": "eb49fae032b36b3304335cf71f57b6d4afbea269",
}.items():
    b = files[name].read_bytes()
    assert hashlib.sha1(f"blob {len(b)}\0".encode() + b).hexdigest() == expected, name

for directory in ("rust", "llvm", "gcc", "musl", "rust-book", "crates"):
    root = args.notices / directory
    texts = sorted(p for p in root.rglob("*") if p.is_file())
    assert texts, f"missing notices: {directory}"
    for path in texts:
        assert not path.is_symlink(), path
        files[f"LICENSES/{path.relative_to(args.notices).as_posix()}"] = path
readme = Path(__file__).with_name("README.TXT").read_text(encoding="utf-8")
readme = readme.replace("@VERSION@", args.version).replace("@COMMIT@", args.source_commit)
checksums = []
with zipfile.ZipFile(args.output, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as z:
    def write(name, data):
        info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
        info.create_system = 3
        info.external_attr = 0o100644 << 16
        z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
        checksums.append((name, hashlib.sha256(data).hexdigest()))
    write("README.TXT", readme.encode())
    for name in sorted(files):
        write(name, files[name].read_bytes())
    write("MANIFEST.SHA256", "".join(f"{digest}  {name}\n" for name, digest in checksums).encode())
with zipfile.ZipFile(args.output) as z:
    assert z.testzip() is None
print(args.output)
