#!/usr/bin/env bash
# Stage a fixed native minigrep test; do not build either Rust Book source on the host.
set -euo pipefail
opt=0
if [[ ${1:-} == --opt1 ]]; then opt=1; shift; fi
if [[ $# != 2 ]]; then
    echo "Usage: $0 [--opt1] PATH/TO/PREPARED-NATIVE-STD NEW-OUTPUT-DIRECTORY" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
std=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
for f in RUSTC.KEX RUSTC.BIN LINKIT.KEX STARTLLD.KEX ENTRY.O SHIM.O RUSTAPP.LD i686-unknown-kolibrios.json; do
    test -s "$std/$f" || { echo "Missing prepared native std file: $f" >&2; exit 2; }
done
test -d "$std/SYSROOT" || { echo 'Missing prepared SYSROOT' >&2; exit 2; }
if [[ -e "$out" || -L "$out" ]]; then
    echo "Choose a fresh output directory: $out" >&2
    exit 2
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/staged"
cp -R -- "$std/"{RUSTC.KEX,RUSTC.BIN,LINKIT.KEX,STARTLLD.KEX,ENTRY.O,SHIM.O,RUSTAPP.LD,i686-unknown-kolibrios.json,SYSROOT} "$work/staged/"
base=https://raw.githubusercontent.com/rust-lang/book/c976903459e37407cfa6964530ea3469957b3549/listings/ch12-an-io-project/listing-12-24/src
curl -fsSL --retry 2 --max-time 30 "$base/lib.rs" -o "$work/staged/MINILIB.RS"
curl -fsSL --retry 2 --max-time 30 "$base/main.rs" -o "$work/staged/MINIMAIN.RS"
test "$(git hash-object "$work/staged/MINILIB.RS")" = 0c48286dedc4b11780da60886f74c6c9f009b4bc
test "$(git hash-object "$work/staged/MINIMAIN.RS")" = eb49fae032b36b3304335cf71f57b6d4afbea269
printf '\nINPUT("/hd0/1/MINILIB.O")\n' >> "$work/staged/RUSTAPP.LD"
printf '%s\n' 'Only needle wins' 'UPPER NEEDLE must not print' 'Other line must not print' 'Another needle match' > "$work/staged/Текст с пробелами.txt"
for f in "$root/launcher/"*.asm; do
    name=${f##*/}
    fasm -d OPT_LEVEL="$opt" "$f" "$work/staged/${name%.asm}.KEX"
done
mkdir -- "$out"
cp -R -- "$work/staged/." "$out/"
printf 'Guest fixture staged at %s\n' "$out"
