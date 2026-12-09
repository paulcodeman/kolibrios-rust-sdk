#!/bin/bash
set -euo pipefail
D=$(cd "$(dirname "$0")/.." && pwd)
cd "$D/native-gnu-cxx"
base=https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-14.2.0/libstdc++-v3/src
mkdir -p gcc-source/{c++11,shared}
curl -fLsS --retry 1 --max-time 35 "$base/c++98/tree.cc" -o c++98-tree.cc
curl -fLsS --retry 1 --max-time 35 "$base/c++11/functional.cc" -o c++11-functional.cc
curl -fLsS --retry 1 --max-time 35 "$base/c++11/hashtable_c++0x.cc" -o gcc-source/c++11/hashtable_c++0x.cc
curl -fLsS --retry 1 --max-time 35 "$base/shared/hashtable-aux.cc" -o gcc-source/shared/hashtable-aux.cc
sha256sum -c <<'S'
5685f5d9af9527633c74707f91743b46dd9a6e84f207dedc6c2d68411decf34e  c++98-tree.cc
6a25f55674f281c5720f602fcf8675908115f2f82e4902813c41c28fa6c2f342  c++11-functional.cc
177970e4dc3de9103f065773bf717c703c3a452df94b598b66cbbbc1509cc4ae  gcc-source/c++11/hashtable_c++0x.cc
6c16b7edd3be00f9270d523d197b3010a07e7e90c7d193ced73f4427604f34ca  gcc-source/shared/hashtable-aux.cc
S
curl -fLsS --retry 1 --max-time 35 https://raw.githubusercontent.com/charlesnicholson/nanoprintf/v0.5.4/nanoprintf.h -o nanoprintf.h
echo 'cb4f3b6fdb061c204fc641a3fd950d89daae1097bb1585f881cff056f775f6f1  nanoprintf.h' | sha256sum -c
I="$PWD/sysroot/usr/include/x86_64-linux-gnu"; flags=(-m32 -march=i686 -fno-stack-protector -fno-pic -fno-pie -ffunction-sections -fdata-sections -Os -DNDEBUG -isystem "$I" -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14)
g++ "${flags[@]}" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -D__constinit= -c c++98-tree.cc c++11-functional.cc gcc-source/c++11/hashtable_c++0x.cc kos-cxx-allocator-extra.cc
