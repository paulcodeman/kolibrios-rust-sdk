#!/usr/bin/env bash
# Stage pinned upstream sources and a prebuilt native toolchain, not the application.
set -euo pipefail
if (( $# != 2 )); then
    echo "Usage: $0 PATH/TO/PREPARED-DIRECT-LINK NEW-OUTPUT-DIRECTORY" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
native=$(realpath -e -- "$1")/product
out=$(realpath -m -- "$2")
test -d "$native/SYSROOT"
if [[ -e "$out" || -L "$out" ]]; then
    echo "Choose a fresh output directory: $out" >&2
    exit 2
fi
work=$(mktemp -d --tmpdir="$(dirname -- "$out")")
trap 'rm -rf -- "$work"' EXIT
disk=$work/product
mkdir "$disk"
for f in RUSTC.KEX RUSTC.BIN KOSLD.KEX RUSTAPP.LD ENTRY.O i686-unknown-kolibrios.json; do
    test -s "$native/$f"
    cp -- "$native/$f" "$disk/"
done
cp -R -- "$native/SYSROOT" "$disk/"
base=https://raw.githubusercontent.com/rust-lang/book/c976903459e37407cfa6964530ea3469957b3549/listings/ch12-an-io-project/listing-12-24/src
curl -fsSL --retry 2 --max-time 30 "$base/lib.rs" -o "$disk/MINILIB.RS"
curl -fsSL --retry 2 --max-time 30 "$base/main.rs" -o "$disk/MINIMAIN.RS"
test "$(git hash-object "$disk/MINILIB.RS")" = 0c48286dedc4b11780da60886f74c6c9f009b4bc
test "$(git hash-object "$disk/MINIMAIN.RS")" = eb49fae032b36b3304335cf71f57b6d4afbea269
shared=(-Zunstable-options -Zcodegen-backend=llvm --target /hd0/1/i686-unknown-kolibrios.json
    --sysroot /hd0/1/SYSROOT --edition=2024 -Copt-level=1 -Ccodegen-units=1 -Clto=off -Cembed-bitcode=no)
printf '%s\n' "${shared[@]}" --crate-name minigrep --crate-type=rlib /hd0/1/MINILIB.RS \
    -o /tmp0/1/libminigrep.rlib > "$disk/MINILIB.ARG"
printf '%s\n' "${shared[@]}" --crate-name minigrep_cli --extern minigrep=/tmp0/1/libminigrep.rlib \
    --emit=link -Clinker-flavor=ld.lld -Clinker=/hd0/1/KOSLD.KEX \
    -Clink-arg=-T/hd0/1/RUSTAPP.LD -Clink-arg=/hd0/1/ENTRY.O \
    /hd0/1/MINIMAIN.RS -o /tmp0/1/MINIGREP.KEX > "$disk/MINIMAIN.ARG"
printf '%s\n' 'Only needle wins' 'UPPER NEEDLE must not print' \
    'Other line must not print' 'Another needle match' > "$disk/Текст с пробелами.txt"
fasm "$root/MINIBLD.asm" "$disk/MINIBLD.KEX"
cp -- "$root/run-qemu.py" "$work/"
mv -T -- "$work" "$out"
trap - EXIT
