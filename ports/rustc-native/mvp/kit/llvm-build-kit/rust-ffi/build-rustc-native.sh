#!/bin/bash
set -euo pipefail
K=$(cd "$(dirname "$0")/.." && pwd)
D=$(dirname "$K")
cd "$D/.."
. "$D/toolchain/toolchain.sh"
export CARGO_TARGET_DIR="$D/target-driver" __CARGO_TESTS_ONLY_SRC_ROOT="$D/rust-src/library"
export KOLIBRIOS_EXPERIMENTAL_STD=1 RUSTC_BOOTSTRAP=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
export RUSTC_INSTALL_BINDIR=bin LLVM_RUSTLLVM=1 LLVM_COMPILER_IS_GNU_LIKE=1
export CFG_DEFAULT_CODEGEN_BACKEND=llvm
V=$("$RUSTC" -vV)
export CFG_RELEASE="$(echo "$V" | sed -n 's/^release: //p')"
export CFG_VERSION="$(echo "$V" | head -1 | cut -d' ' -f2-)" CFG_RELEASE_CHANNEL=nightly
export CFG_VER_HASH=3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1
export CFG_VER_DATE="$(echo "$V" | sed -n 's/^commit-date: //p')" CFG_COMPILER_HOST_TRIPLE="${KOS_HOST_TRIPLE:-i686-driver}"
export LLVM_CONFIG="$K/rust-ffi/llvm-config-kolibri"
export REAL_LIBRARY_PATH_VAR=LD_LIBRARY_PATH REAL_LIBRARY_PATH="${LD_LIBRARY_PATH:-}"
export CXX_i686_driver=/usr/bin/g++ CC_i686_driver=/usr/bin/gcc AR_i686_driver=/usr/bin/ar
export CXXFLAGS_i686_driver="-m32 -march=i686 -DLLVM_ON_KOLIBRIOS=1 -fno-pic -fno-pie -ffunction-sections -fdata-sections -Os -isystem $K/sysroot/usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14"
export CFLAGS_i686_driver="-m32 -march=i686 -fno-pic -fno-pie"
export LLVM_STATIC_STDCPP="$K/rust-ffi/runtime/libstdc++.a"
# Use getrandom's upstream runtime-detected hardware backend; do not make
# RDRAND a required CPU feature for rustc or its dependencies.
export CARGO_TARGET_I686_DRIVER_RUSTFLAGS="--cfg getrandom_backend=\"rdrand\" -C link-arg=-T$D/driver-kex.ld -C link-arg=--static -C link-arg=$K/libkolibri-math.a -C link-arg=$K/libkolibri-pure-c.a"
# Cargo's native build selects the upstream BLAKE3 feature via rustc_span.
# Use target rustflags for the sidecar link args: cargo rustc cannot select
# multiple packages, and host build scripts must not use the KEX link flags.
if [[ -n ${KOS_DRIVER_ENTRY_OBJ:-} ]]; then
    [[ -s "$KOS_DRIVER_ENTRY_OBJ" ]] || { echo "Missing native driver entry object" >&2; exit 2; }
    CARGO_TARGET_I686_DRIVER_RUSTFLAGS+=" -C link-arg=--error-limit=0 -C link-arg=--section-start=.text=0x10000 -C link-arg=$KOS_DRIVER_ENTRY_OBJ"
fi
cd "$D/upstream-rust"
exec cargo --config "$D/native-deps/cargo-patch.toml" "${KOS_CARGO_SUBCOMMAND:-build}" --locked --manifest-path compiler/rustc/Cargo.toml -p rustc-main -p rustc_span --features llvm,blake3/pure --bin rustc-main --target "$D/i686-driver.json" -Zjson-target-spec -Zbuild-std=std,panic_abort -Zbuild-std-features=compiler-builtins-mem -j 5 "$@"
