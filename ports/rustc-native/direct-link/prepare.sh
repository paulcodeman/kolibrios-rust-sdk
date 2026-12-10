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
for f in RUSTC.KEX RUSTC.BIN KOSLD.KEX; do
    test -s "$mvp/$f"
done
test ! -e "$output"
stage=$(mktemp -d --tmpdir="$(dirname -- "$output")")
trap 'rm -rf -- "$stage"' EXIT
bash "$root/../../cross-std/kit/stage-sysroot.sh" "$stage/product"
cp -- "$mvp/"{RUSTC.KEX,RUSTC.BIN,KOSLD.KEX} "$stage/product/"
cat > "$stage/product/HELLO.RS" <<'RS'
fn main() {
    println!("NATIVE KOLIBRI STD: PASS");
}
RS
cp -- "$stage/product/HELLO.RS" "$stage/product/BAD.RS"
printf 'const _BAD: u32 = "not u32";\n' >> "$stage/product/BAD.RS"
fasm -dGOOD=1 -dSTALE=0 "$root/TESTLINK.asm" "$stage/POSITIVE.KEX"
fasm -dGOOD=1 -dSTALE=0 -dRELOCATED_FLAT=1 "$root/TESTLINK.asm" "$stage/FLAT.KEX"
fasm -dGOOD=1 -dSTALE=0 -dRELOCATED_BIN=1 "$root/TESTLINK.asm" "$stage/BIN.KEX"
fasm -dGOOD=0 -dSTALE=0 "$root/TESTLINK.asm" "$stage/NEGATIVE.KEX"
fasm -dGOOD=0 -dSTALE=1 "$root/TESTLINK.asm" "$stage/STALE.KEX"
fasm "$root/CHILDNO.asm" "$stage/CHILDNO.KEX"
cp -- "$root/run-qemu.py" "$stage/run-qemu.py"
mv -T -- "$stage" "$output"
trap - EXIT
