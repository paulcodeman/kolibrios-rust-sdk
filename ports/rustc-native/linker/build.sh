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
toolchain=$("$RUSTC" --print sysroot)
host=$("$RUSTC" -vV | sed -n 's/^host: //p')
lld=$toolchain/lib/rustlib/$host/bin/rust-lld
test -x "$lld"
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
"$lld" -flavor gnu -m elf_i386 -T "$build/native-gnu-cxx/link.ld" --gc-sections \
    --oformat=binary -o "$work/kosld.raw" "$work/start.o" "$work/kosld.o" \
    --start-group "$kit/guest/lib/"*.a "$kit/rust-ffi/runtime/libstdc++.a" \
    "$kit/libkolibri-math.a" "$kit/libkolibri-pure-c.a" "$builtins" --end-group
temporary=$(mktemp --tmpdir="$(dirname -- "$out")" .kex.XXXXXXXX)
python3 "$build/pack-driver.py" "$work/kosld.raw" "$temporary"
ln -T -- "$temporary" "$out"
printf 'Built %s (%s bytes)\n' "$out" "$(stat -c '%s' "$out")"
