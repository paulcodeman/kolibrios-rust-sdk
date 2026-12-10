#!/usr/bin/env bash
# Stage the native compiler, std and startup files; never compile HELLO.RS here.
set -euo pipefail
if (( $# != 2 )); then
    echo "Usage: $0 PATH/TO/KOLIBRI-MVP NEW-DIRECT-LINK-DIRECTORY" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
mvp=$(realpath -e -- "$1")
output=$(realpath -m -- "$2")
test -s "$mvp/KOSLD.KEX"
test ! -e "$output"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
bash "$root/../std-smoke/prepare.sh" "$mvp" "$stage/std"
mkdir "$stage/product"
cp -r -- "$stage/std/"{RUSTC.KEX,RUSTC.BIN,SYSROOT,ENTRY.O,HELLO.RS,BAD.RS,i686-unknown-kolibrios.json} "$stage/product/"
cp -- "$mvp/KOSLD.KEX" "$stage/product/"
# Remove the fixed archive list and allocator shim. The native compiler
# automatically supplies the allocator object and links its own dependencies.
sed '/^INPUT(/,$d' "$stage/std/RUSTAPP.LD" > "$stage/product/RUSTAPP.LD"
fasm -dGOOD=1 -dSTALE=0 "$root/TESTLINK.asm" "$stage/POSITIVE.KEX"
fasm -dGOOD=0 -dSTALE=0 "$root/TESTLINK.asm" "$stage/NEGATIVE.KEX"
fasm -dGOOD=0 -dSTALE=1 "$root/TESTLINK.asm" "$stage/STALE.KEX"
fasm "$root/CHILDNO.asm" "$stage/CHILDNO.KEX"
cp -- "$root/run-qemu.py" "$stage/run-qemu.py"
rm -rf -- "$stage/std"
mv -T -- "$stage" "$output"
trap - EXIT
