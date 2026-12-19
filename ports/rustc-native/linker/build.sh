#!/usr/bin/env bash
# Build the standalone linker using the already prepared native MVP toolchain.
set -euo pipefail
if [[ $# != 2 ]]; then
    echo "Usage: $0 PATH/TO/NATIVE-MVP-BUILD NEW-OUTPUT.KEX" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
build=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
if [[ -e "$out" || -L "$out" || ${out,,} != *.kex || ! -d $(dirname -- "$out") ]]; then
    echo "Choose a new .kex path in an existing directory" >&2
    exit 2
fi
kit=$build/llvm-build-kit
test -s "$build/toolchain/toolchain.sh" && test -s "$kit/guest/lib/liblldELF.a"
test -s "$kit/guest/lib/liblldCommon.a" && test -s "$kit/rust-ffi/runtime/libstdc++.a"
source "$build/toolchain/toolchain.sh"
builtins=${KOS_BUILTINS_ARCHIVE:-}
if [[ -z "$builtins" ]]; then
    builtins=$(find "$build/target-driver/i686-driver/debug/build/compiler_builtins" \
        -name 'libcompiler_builtins-*.rlib' -type f -print -quit)
fi
test -s "$builtins"
work=$(mktemp -d)
temporary=
trap 'rm -rf -- "$work"; if [[ -n $temporary ]]; then rm -f -- "$temporary"; fi' EXIT
flags=(-m32 -march=i686 -fno-stack-protector -fno-pic -fno-pie -ffunction-sections
    -fdata-sections -Os -DNDEBUG -isystem "$kit/sysroot/usr/include/x86_64-linux-gnu"
    -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14
    -I"$kit/source/llvm/include" -I"$kit/guest/include" -I"$kit/source/lld/include"
    -I"$build/llvm-platform-scratch" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin
    -DLLVM_ON_KOLIBRIOS=1)
g++ "${flags[@]}" -c "$root/native-kosld.cc" -o "$work/kosld.o"
as --32 "$root/start.s" -o "$work/start.o"
KOLIBRI_RUST_TOOLCHAIN_BIN=$(dirname -- "$RUSTC") \
    bash "$root/../../cross-std/kit/stage-sysroot.sh" "$work/staged"
rustlib=i686-unknown-kolibrios
mkdir -p "$work/sysroot/lib/rustlib/$rustlib"
ln -s -- "$work/staged/SYSROOT/LIB/RUSTLIB/$rustlib/LIB" "$work/sysroot/lib/rustlib/$rustlib/lib"
link=(-C link-arg=--oformat=binary -C "link-arg=-T$build/native-gnu-cxx/link.ld"
    -C "link-arg=$work/start.o" -C "link-arg=$work/kosld.o" -C link-arg=--start-group)
for archive in "$kit/guest/lib/"*.a "$kit/rust-ffi/runtime/libstdc++.a" \
    "$kit/libkolibri-math.a" "$kit/libkolibri-pure-c.a" "$builtins"; do
    link+=(-C "link-arg=$archive")
done
link+=(-C link-arg=--end-group)
RUSTC_BOOTSTRAP=1 RUST_TARGET_PATH="$work/staged" "$RUSTC" -Zunstable-options \
    --target "$rustlib" --sysroot "$work/sysroot" \
    --edition=2024 -C opt-level=s "${link[@]}" "$root/cooperative.rs" -o "$work/kosld.raw"
temporary=$(mktemp --tmpdir="$(dirname -- "$out")" .kex.XXXXXXXX)
python3 "$build/pack-driver.py" "$work/kosld.raw" "$temporary"
ln -T -- "$temporary" "$out"
printf 'Built %s (%s bytes)\n' "$out" "$(stat -c '%s' "$out")"
