#!/usr/bin/env bash
# Stage the sysroot and support files; application compilation is a guest test.
set -euo pipefail
if [[ $# != 2 ]]; then
    echo "Usage: $0 PATH/TO/kolibri-mvp NEW-OUTPUT-DIRECTORY" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
native=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
for f in RUSTC.KEX RUSTC.BIN LINKIT.KEX export-object.kex launch-native-linker.kex; do
    test -s "$native/$f" || { echo "Missing native compiler fixture: $f" >&2; exit 2; }
done
if [[ -e "$out" || -L "$out" ]]; then
    echo "Choose a fresh output directory: $out" >&2
    exit 2
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
bash "$root/../../cross-std/kit/stage-sysroot.sh" "$work/disk"
rel=SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB
cp -- "$native/"{RUSTC.KEX,RUSTC.BIN,LINKIT.KEX} "$work/disk/"
cp -- "$native/export-object.kex" "$work/disk/EXPOBJ.KEX"
cp -- "$native/launch-native-linker.kex" "$work/disk/STARTLLD.KEX"
{
    printf '\nINPUT("/hd0/1/SHIM.O")\nGROUP(\n'
    for f in "$work/disk/$rel/"*.rlib; do printf '"/hd0/1/%s/%s"\n' "$rel" "${f##*/}"; done
    printf ')\n'
} >> "$work/disk/RUSTAPP.LD"
cat > "$work/disk/HELLO.RS" <<'RS'
fn main() {
    println!("NATIVE KOLIBRI STD: PASS");
}
RS
launch="$root/../mvp/kit/llvm-build-kit/rust-ffi/launch-good-ram.asm"
for mode in good bad; do
    if [[ $mode == good ]]; then src=HELLO.RS; name=STARTSTD; else src=BAD.RS; name=STARTBAD; fi
    sed -E "s|^params: db .*$|params: db '-Zunstable-options -Zcodegen-backend=llvm --target /hd0/1/i686-unknown-kolibrios.json --sysroot /hd0/1/SYSROOT --edition=2024 -C opt-level=1 --emit=obj /hd0/1/$src -o /tmp0/1/RESULT.O',0|" "$launch" > "$work/$name.asm"
    fasm "$work/$name.asm" "$work/disk/$name.KEX"
done
cp -- "$work/disk/HELLO.RS" "$work/disk/BAD.RS"
printf 'const _BAD: u32 = "not u32";\n' >> "$work/disk/BAD.RS"
mkdir -- "$out"
cp -R -- "$work/disk/." "$out/"
printf 'Guest fixture staged at %s\n' "$out"
