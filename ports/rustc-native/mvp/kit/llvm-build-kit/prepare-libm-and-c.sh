#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p musl-math
curl -fLsS --retry 1 --max-time 40 https://deb.debian.org/debian/pool/main/m/musl/musl_1.2.5.orig.tar.gz -o musl-math/source.tar.gz
echo 'a9a118bbe84d8764da0ea0d28b3ab3fae8477fc7e4085d90102b8596fc7c75e4  musl-math/source.tar.gz' | sha256sum --strict -c
tar -xzf musl-math/source.tar.gz --strip-components=1 -C musl-math
cd musl-math
CC='gcc -m32' CFLAGS='-Os -fno-stack-protector -ffunction-sections -fdata-sections -fno-pic -fno-pie' ./configure --target=i386 --disable-shared > cfg-kolibri.log 2>&1
math=()
for f in src/math/*.c; do math+=("obj/${f%.c}.o"); done
# Select the actual i386 x87 fenv. The generic fallback is not sufficient.
math+=(obj/src/fenv/i386/fenv.o)
pure=(obj/src/stdlib/{qsort,qsort_nr,atoi}.o obj/src/string/{strncpy,strdup,stpncpy}.o obj/src/ctype/{isalpha,isalnum,isspace,isxdigit}.o)
make -j 4 "${math[@]}" "${pure[@]}" > build-math-and-c.log 2>&1
rm -f -- ../libkolibri-{math,pure-c}.a
ar rcs ../libkolibri-math.a "${math[@]}"
ar rcs ../libkolibri-pure-c.a "${pure[@]}"
