#!/bin/bash
set -eu
K=$(cd "$(dirname "$0")" && pwd)
cd "$K"
cmake=tools/cmake/data/bin/cmake
ninja=$(find "$K/tools" -name ninja -type f -executable | head -1)
test -x "$cmake" && test -x "$ninja"
commons=(-G Ninja -DCMAKE_MAKE_PROGRAM="$ninja" -DCMAKE_BUILD_TYPE=MinSizeRel -DLLVM_TARGETS_TO_BUILD=X86 -DLLVM_ENABLE_THREADS=OFF -DLLVM_ENABLE_PIC=OFF -DLLVM_ENABLE_ZLIB=OFF -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF -DLLVM_ENABLE_LIBEDIT=OFF -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF -DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_INCLUDE_DOCS=OFF -DLLVM_ENABLE_TERMINFO=OFF)
"$cmake" -S source/llvm -B host "${commons[@]}" -DLLVM_BUILD_TOOLS=OFF > host-config.log 2>&1 || { tail -45 host-config.log; exit 1; }
"$ninja" -C host -j 6 llvm-tblgen llvm-min-tblgen llvm-config > host-tblgen.log 2>&1 || { tail -55 host-tblgen.log; exit 1; }
