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
tool=nightly-2026-11-12
bin=$(dirname -- "$(rustup which --toolchain "$tool" rustc)")
export PATH="$bin:$PATH" RUSTC="$bin/rustc" RUSTC_BOOTSTRAP=1
if [[ $("$RUSTC" -vV | sed -n 's/^commit-hash: //p') != 3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1 ]]; then
    echo "This build requires the pinned Rust nightly $tool" >&2
    exit 2
fi
sysroot=$("$RUSTC" --print sysroot)
library=$sysroot/lib/rustlib/src/rust/library
test -d "$library" || { echo "Install rust-src for $tool" >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cross="$root/../../cross-std"
cp -a -- "$library" "$work/library"
(cd "$work"; git apply --whitespace=nowarn --include='library/*' "$root/../mvp/rust-native-mvp-source.patch")
cp -a -- "$cross/overlay/library/." "$work/library/"
python3 - "$cross/kit/i686-kolibrios-std.json" "$work/i686-unknown-kolibrios.json" <<'PY'
import json,sys
from pathlib import Path
src,dst=map(Path,sys.argv[1:])
target=json.loads(src.read_text())
target['has-rpath']=False
dst.write_text(json.dumps(target,indent=2)+'\n')
PY
as --32 "$cross/kit/entry.s" -o "$work/ENTRY.O"
mkdir "$work/src"
cat > "$work/Cargo.toml" <<'TOML'
[package]
name = "kolibrios-std-support"
version = "0.1.0"
edition = "2024"
TOML
printf 'fn main() {}\n' > "$work/src/main.rs"
export CARGO_TARGET_DIR="$work/target" __CARGO_TESTS_ONLY_SRC_ROOT="$work/library"
export KOLIBRIOS_EXPERIMENTAL_STD=1 CARGO_INCREMENTAL=0
cd -- "$work"
cargo rustc --release --target "$work/i686-unknown-kolibrios.json" -Zjson-target-spec \
    -Zbuild-std=std,panic_abort -Zbuild-std-features=compiler-builtins-mem -- \
    -C opt-level=1 -C save-temps=yes \
    -C "link-arg=-T$cross/kit/application.ld" -C "link-arg=$work/ENTRY.O"
rel=SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB
mkdir -p "$work/disk/$rel"
build="$work/target/i686-unknown-kolibrios/release"
find "$build" -type f \( -name 'lib*.rlib' -o -name 'lib*.rmeta' \) \
    -exec cp -- '{}' "$work/disk/$rel/" \;
shopt -s nullglob
std_metadata=("$work/disk/$rel"/libstd-*.rmeta)
std_rlibs=("$work/disk/$rel"/libstd-*.rlib)
[[ ${#std_metadata[@]} = 1 && ${#std_rlibs[@]} = 1 ]] || { echo 'Missing unique std library and metadata' >&2; exit 1; }
if ! [[ -s ${std_metadata[0]} && -s ${std_rlibs[0]} ]]; then exit 1; fi
# Include only the compiler-generated default allocator forwarders. The host
# bootstrap main is never copied into the guest or linked with its application.
shims=()
while IFS= read -r -d '' object; do
    syms=$(nm -g --defined-only "$object" 2>/dev/null || :)
    if printf '%s\n' "$syms" | grep -q ' T .*__rust_alloc$' &&
       ! printf '%s\n' "$syms" | grep -q ' T main$'; then
        shims+=("$object")
    fi
done < <(find "$build" -name '*.o' -type f -print0)
[[ ${#shims[@]} = 1 ]] || { echo 'Missing unique default allocator shim' >&2; exit 1; }
cp -- "${shims[0]}" "$work/disk/SHIM.O"
cp -- "$work/"{ENTRY.O,i686-unknown-kolibrios.json} "$native/"{RUSTC.KEX,RUSTC.BIN,LINKIT.KEX} "$work/disk/"
cp -- "$native/export-object.kex" "$work/disk/EXPOBJ.KEX"
cp -- "$native/launch-native-linker.kex" "$work/disk/STARTLLD.KEX"
cat "$cross/kit/application.ld" > "$work/disk/RUSTAPP.LD"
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
