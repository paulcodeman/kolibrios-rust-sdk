#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p source tools sysroot
pin=0a5579eb649d3634a9c30ac873300cc2944fa070
curl -fLsS --retry 2 --max-time 180 "https://codeload.github.com/rust-lang/llvm-project/tar.gz/$pin" |
  tar -xz --strip-components=1 -C source --wildcards '*/llvm/CMakeLists.txt' '*/llvm/cmake' '*/llvm/include' '*/llvm/lib' '*/llvm/utils' '*/llvm/tools' '*/llvm/projects' '*/llvm/runtimes' '*/llvm/bindings' '*/llvm/LICENSE.TXT' '*/cmake' '*/third-party' '*/libc/shared' '*/libc/src/__support' '*/libc/include' '*/libc/hdr' '*/libc/config'
python -m pip install --disable-pip-version-check --target tools 'cmake==4.2.3' 'ninja==1.13.0'
curl -fLsS --retry 1 --max-time 40 'https://deb.debian.org/debian/pool/main/g/glibc/libc6-dev-i386_2.41-12+deb13u5_amd64.deb' -o sysroot/headers.deb
echo '9de820867ade87558bd7c42affd1f46a795f19d18843355219e79c1b4037bf11  sysroot/headers.deb' | sha256sum -c
dpkg-deb -x sysroot/headers.deb sysroot
