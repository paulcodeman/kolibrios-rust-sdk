"""Collect the notices for downloaded crates pinned in the supplied Rust lockfiles."""
from pathlib import Path
import shutil
import sys
import tomllib

cargo, out, *locks = map(Path, sys.argv[1:])
pins = set()
out.mkdir(parents=True, exist_ok=True)
for lock in locks:
    if not lock.exists():
        continue
    for p in tomllib.loads(lock.read_text())["package"]:
        if p.get("source") == "registry+https://github.com/rust-lang/crates.io-index":
            pins.add(f"{p['name']}-{p['version']}")
count = 0
for crate in sorted((cargo / "registry/src").glob("*/*")):
    if crate.name not in pins:
        continue
    texts = [
        f for f in crate.iterdir()
        if f.is_file() and not f.is_symlink() and f.stat().st_size <= 1024 * 1024
        and f.name.upper().startswith(("LICENSE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE"))
    ]
    if texts:
        target = out / crate.name
        target.mkdir(exist_ok=True)
        for f in texts:
            shutil.copyfile(f, target / f.name)
        count += 1
assert count > 0, "Cargo registry license sources missing"
print(f"Collected notices for {len(list(out.iterdir()))} pinned crates.")
