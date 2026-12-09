#!/bin/sh
# Host logic regression plus KolibriOS cross-build, using the same Rust source.
set -eu
sdk=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$sdk"

"${RUSTC:-rustc}" --edition=2021 --test ports/wc/logic.rs -o "$tmp/logic-tests"
"$tmp/logic-tests"
"${RUSTC:-rustc}" --edition=2021 ports/wc/host.rs -o "$tmp/tiny-wc"
python3 - "$tmp/input.txt" <<'PY'
from pathlib import Path
import sys
keywords = b"f" * 1700 + b"\x0bspace\tand\nwords\r\n" + b"z" * 1400
Path(sys.argv[1]).write_bytes(keywords)
PY
set -- $(LC_ALL=C wc -l -w -c < "$tmp/input.txt")
test "$("$tmp/tiny-wc" "$tmp/input.txt")" = "Lines: $1  Words: $2  Bytes: $3"
python3 tools/build_kex.py --locked --example tiny_wc --out-dir "$tmp/kex"
test -s "$tmp/kex/tiny_wc.kex"
