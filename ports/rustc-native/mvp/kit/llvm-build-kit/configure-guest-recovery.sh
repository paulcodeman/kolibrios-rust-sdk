#!/bin/bash
set -eu
K=$(cd "$(dirname "$0")" && pwd)
cd "$K"
cmake=tools/cmake/data/bin/cmake
ninja=$(find "$K/tools" -name ninja -type f -executable | head -1)
test -x "$cmake" && test -x "$ninja"
commons=(-G Ninja -DCMAKE_MAKE_PROGRAM="$ninja" -DCMAKE_BUILD_TYPE=MinSizeRel -DLLVM_TARGETS_TO_BUILD=X86 -DLLVM_ENABLE_THREADS=OFF -DLLVM_ENABLE_PIC=OFF -DLLVM_ENABLE_ZLIB=OFF -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF -DLLVM_ENABLE_LIBEDIT=OFF -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF -DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_INCLUDE_DOCS=OFF -DLLVM_ENABLE_TERMINFO=OFF)
cat > kolibri-preflight.cmake <<TOOLCHAIN
set(CMAKE_SYSTEM_NAME Generic)
set(CMAKE_SYSTEM_PROCESSOR i686)
set(CMAKE_TRY_COMPILE_TARGET_TYPE STATIC_LIBRARY)
set(CMAKE_C_COMPILER /usr/bin/gcc)
set(CMAKE_CXX_COMPILER /usr/bin/g++)
set(CMAKE_ASM_COMPILER /usr/bin/gcc)
set(CCFLAGS "-m32 -march=i686 -fno-pie -fno-pic -fno-stack-protector -isystem $K/sysroot/usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu")
set(CMAKE_C_FLAGS_INIT "\${CCFLAGS}")
set(CMAKE_CXX_FLAGS_INIT "\${CCFLAGS} -isystem /usr/include/x86_64-linux-gnu/c++/14 -DLLVM_ON_KOLIBRIOS=1")
set(CMAKE_ASM_FLAGS_INIT "-m32 -march=i686")
TOOLCHAIN
if ! grep -q 'KolibriFileSize' source/llvm/include/llvm/Support/FileSystem.h; then
  cd ..
  P=llvm-platform-scratch/include/llvm/Support/FileSystem.h
  mkdir -p "$(dirname "$P")" llvm-stage/llvm/include/llvm/Support
  cp llvm-build-kit/source/llvm/include/llvm/Support/FileSystem.h "$P"
  python llvm-platform-scratch/stage-status-header.py
  cp llvm-stage/llvm/include/llvm/Support/FileSystem.h llvm-build-kit/source/llvm/include/llvm/Support/
  cd "$K"
fi
sed -i 's/^#if defined(LLVM_ON_UNIX)$/#if defined(LLVM_ON_UNIX) || defined(LLVM_ON_KOLIBRIOS)/' source/llvm/include/llvm/Support/Program.h
python patch-file-ownership.py
python patch-host-triple.py
"$cmake" -S source/llvm -B guest "${commons[@]}" -DLLVM_BUILD_TOOLS=OFF -DCMAKE_TOOLCHAIN_FILE="$K/kolibri-preflight.cmake"  -DLLVM_HOST_TRIPLE=i686-unknown-none-elf -DLLVM_DEFAULT_TARGET_TRIPLE=i686-unknown-none-elf -DLLVM_NATIVE_TOOL_DIR="$K/host/bin" -DLLVM_TABLEGEN="$K/host/bin/llvm-tblgen" > guest-config.log 2>&1 || { tail -45 guest-config.log; exit 1; }
