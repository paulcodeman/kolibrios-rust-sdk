#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p rust-ffi/runtime
I="$PWD/sysroot/usr/include/x86_64-linux-gnu"
flags=(-m32 -march=i686 -fno-stack-protector -fno-pic -fno-pie -ffunction-sections -fdata-sections -Os -DNDEBUG -isystem "$I" -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14 -Isource/llvm/include -Iguest/include -I../llvm-platform-scratch)
g++ "${flags[@]}" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -DLLVM_ON_KOLIBRIOS=1 -c kos-process-info.cc kos-memory-metrics.cc kos-directory.cc kos-steady-clock.cc kos-fd.cc kos-memory-block.cc ../llvm-platform-scratch/llvm_kolibri_status.cpp
gcc "${flags[@]}" -ffreestanding -std=gnu11 -fno-builtin -c kos-integer-parse.c kos-scalar-runtime.c kos-x87-hwcap.c ../llvm-platform-scratch/kos_status_path.c kos-c-locale.c
gcc "${flags[@]}" -ffreestanding -std=gnu11 -fno-builtin -c rust-ffi/runtime/kos-c-memory-weak.c -o rust-ffi/runtime/kos-memory.o
ar rcs rust-ffi/runtime/libstdc++.a kos-process-info.o kos-memory-metrics.o kos-integer-parse.o rust-ffi/runtime/kos-memory.o kos-directory.o kos-steady-clock.o kos-scalar-runtime.o kos-x87-hwcap.o kos-fd.o kos-memory-block.o llvm_kolibri_status.o kos_status_path.o kos-c-locale.o ../native-gnu-cxx/{kos-console,kos-format,c++11-cow-stdexcept,c++11-functexcept,c++11-string-inst,c++11-system_error,cow-string-inst,kos-cxx,kos-cxx-allocator-extra,kos-error,kos-exit,c++98-tree,hashtable_c++0x,c++11-functional,c++11-shared_ptr,kos-single-thread,list,hash_bytes}.o
g++ "${flags[@]}" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -DLLVM_ON_KOLIBRIOS=1 -c rust-ffi/runtime/llvm-native-console-signal.cc -o rust-ffi/runtime/llvm-native-console-signal.o
gcc "${flags[@]}" -c kos-normal-mutex.c -o rust-ffi/runtime/kos-normal-mutex.o
ar rs rust-ffi/runtime/libstdc++.a rust-ffi/runtime/{llvm-native-console-signal,kos-normal-mutex}.o ../native-gnu-cxx/kos-rustc-diagnostic.o
bash rust-ffi/runtime/build-platform-extras.sh
file rust-ffi/runtime/libstdc++.a
