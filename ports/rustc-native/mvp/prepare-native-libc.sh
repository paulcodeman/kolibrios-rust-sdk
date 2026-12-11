#!/usr/bin/env bash
# Install the pinned libc source with a KolibriOS primitive C-type platform entry.
set -euo pipefail
if (( $# < 2 || $# > 3 )); then
    echo "Usage: $0 PINNED-RUST-SOURCE-ROOT NEW-DEPENDENCY-DIR [LOCAL-CRATE]" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
source_tree=$(cd -- "$1" && pwd)
version=0.2.191
checksum=65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a
mkdir -- "$2"
deps=$(cd -- "$2" && pwd)
archive="$deps/libc-$version.crate"
if [[ $# == 3 ]]; then
    cp -- "$3" "$archive"
else
    curl -fLsS --retry 2 --max-time 120 \
        "https://static.crates.io/crates/libc/libc-$version.crate" -o "$archive"
fi
printf '%s  %s\n' "$checksum" "$archive" | sha256sum --strict -c -
tar -xz -f "$archive" -C "$deps"
patch --directory="$deps/libc-$version" -p1 --batch --forward --fuzz=0 < "$root/libc-native-types.patch"

# Cargo locks the local override by name and version, not by registry checksum.
# Change only that exact package entry in the bootstrap's private copy of Rust.
# Leave all other dependencies pinned and keep Cargo --locked in the build.
python3 - "$source_tree/Cargo.lock" "$deps" "$version" "$checksum" <<'PY'
import json
from pathlib import Path
import sys
import tomllib

lock, deps, version, checksum = sys.argv[1:]
lock = Path(lock)
contents = lock.read_text()
prefix = f'[[package]]\nname = "libc"\nversion = "{version}"\n'
registry = 'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
original = prefix + registry + f'checksum = "{checksum}"\n'
packages = [pkg for pkg in tomllib.loads(contents)["package"] if pkg["name"] == "libc"]
if (
    len(packages) != 1
    or packages[0].get("version") != version
    or packages[0].get("checksum") != checksum
    or contents.count(original) != 1
):
    raise SystemExit("Pinned Rust lock does not contain the expected registry libc entry")
lock.write_text(contents.replace(original, prefix, 1))
path = str(Path(deps) / f"libc-{version}")
(Path(deps) / "cargo-patch.toml").write_text(
    "[patch.crates-io]\nlibc = { path = " + json.dumps(path, ensure_ascii=False) + " }\n"
)
PY
