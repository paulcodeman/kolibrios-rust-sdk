#!/bin/bash
set -euo pipefail
D=$(cd "$(dirname "$0")/.." && pwd)
cd "$D/native-gnu-cxx"
base=https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-14.2.0/libstdc++-v3
curl -fLsS --retry 1 --max-time 35 "$base/src/c++11/shared_ptr.cc" -o c++11-shared_ptr.cc
for f in src/c++11/mutex_pool.h src/c++98/list.cc libsupc++/hash_bytes.cc; do
  curl -fLsS --retry 1 --max-time 35 "$base/$f" -o "${f##*/}"
done
sha256sum --strict -c <<'S'
f06b4572e10cc40f2309a7fc439b6939ff074c27073972501769403fbaee12e9  c++11-shared_ptr.cc
e748553f9db6a49b43409d37786690b17151f5eeadf3ddcfb0e4ad4019ec27f0  mutex_pool.h
c1acf6d13ac03da6758c9f7722d15eb1ca83c82f13c2061e8b3bf548cab389ad  list.cc
d2f7790e51ea3dea94c24eb91d66661dbf43dabffd54d9e8fba9d5e3b99c3fbc  hash_bytes.cc
S
I="$PWD/sysroot/usr/include/x86_64-linux-gnu"; flags=(-m32 -march=i686 -fno-stack-protector -fno-pic -fno-pie -ffunction-sections -fdata-sections -Os -DNDEBUG -isystem "$I" -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14)
g++ "${flags[@]}" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -D__constinit= -c c++11-shared_ptr.cc list.cc hash_bytes.cc
gcc "${flags[@]}" -ffreestanding -std=gnu11 -fno-builtin -c kos-single-thread.c
