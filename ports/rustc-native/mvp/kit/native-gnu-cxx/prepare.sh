#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p sysroot
base=https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-14.2.0/libstdc++-v3/src/c++11
for f in cow-stdexcept functexcept string-inst system_error; do
  curl -fLsS --retry 2 --max-time 40 "$base/$f.cc" -o "c++11-$f.cc"
done
sha256sum -c <<'S'
c40ec114b10ec3a67067d2e5f206cb31d4441afb713bb4d8789d7ec85e107f65  c++11-cow-stdexcept.cc
efe430b2eba84fe944424f39f899d0480ccc492fc47a3fc5fc4fc5a7965af30b  c++11-functexcept.cc
67b128fe03e3522d0f907091b063618d3fb904ab6cecc9bab5fa4f882e476faf  c++11-string-inst.cc
63f842a7ba8e2f1d467a5164ad057c1d0d1441ee3acade553c0a1c1b94e83fb3  c++11-system_error.cc
S
curl -fLsS --retry 2 --max-time 45 'https://deb.debian.org/debian/pool/main/g/glibc/libc6-dev-i386_2.41-12+deb13u5_amd64.deb' -o sysroot/headers.deb
echo '9de820867ade87558bd7c42affd1f46a795f19d18843355219e79c1b4037bf11  sysroot/headers.deb' | sha256sum -c
dpkg-deb -x sysroot/headers.deb sysroot
