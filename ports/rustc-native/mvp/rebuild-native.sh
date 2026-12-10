#!/bin/bash
# Linux x86_64 bootstrap. No host compiler is used when testing the result in KolibriOS.
set -euo pipefail
P=$(cd "$(dirname "$0")"&&pwd)
D=$(realpath -m "${1:-$P/out-native}")
[[ ! -e "$D" ]] || { echo "Choose a new build directory: $D" >&2; exit 1; }
mkdir -p "$D"
cp -R "$P/kit/." "$D/"
mkdir -p "$D/toolchain"
cat >"$D/toolchain/toolchain.sh" <<'ENV'
export RUSTUP_TOOLCHAIN=nightly-2026-11-12
RUSTC=$(rustup which rustc)
T=$("$RUSTC" --print sysroot)
ENV
. "$D/toolchain/toolchain.sh"
test "$("$RUSTC" -vV|sed -n 's/^commit-hash: //p')" = 3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1
mkdir "$D/upstream-rust" "$D/rust-src"
curl -fLsS --retry 2 --max-time 180 https://codeload.github.com/rust-lang/rust/tar.gz/3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1 |tar -xz --strip-components=1 -C "$D/upstream-rust"
patch -d "$D/upstream-rust" -p1 --batch <"$P/rust-native-mvp-source.patch"
patch -d "$D/upstream-rust" -p1 --batch <"$P/rust-native-archive.patch"
patch -d "$D/upstream-rust" -p1 --batch <"$P/rust-native-kosld.patch"
# The host programs and native compiler share the KolibriOS std startup.
cp -R "$P/../../cross-std/overlay/library/." "$D/upstream-rust/library/"
cp "$D/driver-platform.rs" "$D/upstream-rust/compiler/rustc/src/kolibrios.rs"
cp "$D/driver-entry.s" "$D/upstream-rust/compiler/rustc/src/driver-entry.s"
# The GitHub archive omits this submodule. The rust-src component from
# the already revision-checked nightly includes the matching sources.
backtrace_src="$T/lib/rustlib/src/rust/library/backtrace"
test -s "$backtrace_src/src/lib.rs"
cp -R "$backtrace_src/." "$D/upstream-rust/library/backtrace/"
ln -s "$D/upstream-rust/library" "$D/rust-src/library"
K="$D/llvm-build-kit"
cd "$K"
bash prepare.sh
bash configure-host-recovery.sh
bash configure-guest-recovery.sh
for fix in patch-commandline-float patch-archive-metadata patch-native-llvm-features patch-native-timer patch-native-vfs-elf; do python3 "$fix.py"; done
cp KolibriProgram.inc source/llvm/lib/Support/
python3 patch-native-program.py
grep -q 'Support/Format.h' source/llvm/lib/Transforms/IPO/MemProfContextDisambiguation.cpp ||
  sed -i '/#include "llvm\/Support\/raw_ostream.h"/i #include "llvm/Support/Format.h"' source/llvm/lib/Transforms/IPO/MemProfContextDisambiguation.cpp
python3 rust-ffi/patch-llvm-diagnostic-streams.py
python3 rust-ffi/patch-llvm-native-sync.py
curl -fLsS --retry 1 --max-time 180 https://codeload.github.com/rust-lang/llvm-project/tar.gz/0a5579eb649d3634a9c30ac873300cc2944fa070 |tar -xz --strip-components=1 -C source --wildcards '*/lld'
for fix in patch-lld-filesystem patch-native-lld-elf patch-native-lld-dispatcher patch-native-lld-runtime; do python3 "$fix.py"; done
python3 - <<'PY'
from pathlib import Path
p=Path('source/llvm/include/llvm/Support/BalancedPartitioning.h')
s=p.read_text()
a='    std::mutex mtx;\n    std::condition_variable cv;'
assert s.count(a)==1
p.write_text(s.replace(a,'#if !defined(LLVM_ON_KOLIBRIOS)\n'+a+'\n#endif'))
PY
tools/cmake/data/bin/cmake -S source/llvm -B guest -DLLVM_ENABLE_PROJECTS=lld -DLLVM_INCLUDE_TESTS=OFF
if [[ "${KOS_STAGE_ONLY:-0}" == 1 ]]; then
  echo "Source patches and native CMake configuration are ready in $D"
  exit 0
fi
mkdir -p rust-ffi/native-query/bin
cp host/bin/llvm-config rust-ffi/native-query/bin/
ln -s "$K/guest/lib" rust-ffi/native-query/lib
chmod u+x rust-ffi/llvm-config-kolibri
# Query target names before archives are rebuilt, using the matching host
# CMake component graph. The native llvm-config wrapper checks real outputs.
mapfile -t lib_targets < <(sed -n 's/^lib\(.*\)\.a$/\1/p' native-target-archives.txt)
test "${#lib_targets[@]}" -ge 60
tools/bin/ninja -C guest -j "${JOBS:-6}" "${lib_targets[@]}" lldELF lldCommon
rust-ffi/llvm-config-kolibri --libnames
bash "$D/native-gnu-cxx/prepare.sh"
bash prepare-extra-runtime.sh
bash prepare-extra-gnu.sh
(
  cd "$D/native-gnu-cxx"
  I="$PWD/sysroot/usr/include/x86_64-linux-gnu"
  flags=(-m32 -march=i686 -fno-stack-protector -fno-pic -fno-pie -ffunction-sections -fdata-sections -Os -DNDEBUG -isystem "$I" -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14)
  gcc "${flags[@]}" -ffreestanding -std=gnu11 -fno-builtin -c kos-{error,exit,console,format}.c
  g++ "${flags[@]}" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -D__constinit= -c c++11-{system_error,string-inst,cow-stdexcept,functexcept}.cc kos-cxx.cc
  g++ "${flags[@]}" -std=c++17 -fno-exceptions -fno-rtti -fno-builtin -D_GLIBCXX_USE_CXX11_ABI=0 -c c++11-string-inst.cc -o cow-string-inst.o
)
bash prepare-libm-and-c.sh
bash build-runtime-recovery.sh
KOS_HOST_TRIPLE=i686-unknown-kolibrios bash rust-ffi/build-sidecar-driver.sh
python3 rust-ffi/make-sidecar-driver.py "$D/rustc-sidecar.raw" "$D/kolibri-mvp"
fasm "$D/kolibri-mvp/rustc-loader.asm" "$D/kolibri-mvp/RUSTC.KEX"
bash build-native-pipeline-linker.sh
cp "$D/rust-native-pipeline-lld.kex" "$D/kolibri-mvp/LINKIT.KEX"
bash "$P/../linker/build.sh" "$D" "$D/kolibri-mvp/KOSLD.KEX"
as --32 lld-fixture/pipeline-entry.s -o "$D/kolibri-mvp/ENTRY.O"
cp rust-ffi/rustapp-clean.ld "$D/kolibri-mvp/RUSTAPP.LD"
cp rust-ffi/test-nocore-rustc.rs "$D/kolibri-mvp/GOOD.RS"
cp rust-ffi/test-nocore-bad.rs "$D/kolibri-mvp/BAD.RS"
for name in launch-good-ram launch-bad-ram launch-native-linker export-object; do
  fasm "rust-ffi/$name.asm" "$D/kolibri-mvp/$name.kex"
done
find "$D/kolibri-mvp" -maxdepth 1 -type f -print
