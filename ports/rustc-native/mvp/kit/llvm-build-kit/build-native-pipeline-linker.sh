#!/bin/bash
set -euo pipefail
K=$(cd "$(dirname "$0")"&&pwd); D=$(dirname "$K")
cd "$D/.."
. "$D/toolchain/toolchain.sh"
tool=$(find "$T" -type f -name rust-lld|head -1)
cd "$K"
I="$PWD/sysroot/usr/include/x86_64-linux-gnu"
g++ -m32 -march=i686 -fno-stack-protector -fno-pic -fno-pie -ffunction-sections -fdata-sections -Os -DNDEBUG -isystem "$I" -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14 -Isource/llvm/include -Iguest/include -Isource/lld/include -I../llvm-platform-scratch -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -DLLVM_ON_KOLIBRIOS=1 -c lld-fixture/native-rust-pipeline-linker.cc -o lld-pipeline.o
sed 's/KOLIBRI GNU CXX/GUEST RUST NATIVE LINK/g' ../native-gnu-cxx/start.s >lld-pipeline-start.s
as --32 lld-pipeline-start.s -o lld-pipeline-start.o
RT=$(find "$D/target-driver/i686-driver/debug/build/compiler_builtins" -type f -name 'libcompiler_builtins-*.rlib' -print -quit)
test -s "$RT"
"$tool" -flavor gnu -m elf_i386 -T ../native-gnu-cxx/link.ld --gc-sections --error-limit=0 --oformat=binary -o "$D/rust-native-pipeline-lld.raw" lld-pipeline-start.o lld-pipeline.o --start-group guest/lib/*.a rust-ffi/runtime/libstdc++.a libkolibri-math.a libkolibri-pure-c.a "$RT" --end-group
python3 "$D/pack-driver.py" "$D/rust-native-pipeline-lld.raw" "$D/rust-native-pipeline-lld.kex"
sha256sum "$D/rust-native-pipeline-lld.kex"
