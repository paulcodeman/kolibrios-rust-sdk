#!/bin/bash
set -euo pipefail
U=$(cd "$(dirname "$0")"&&pwd); D=$(cd "$U/../.."&&pwd)
cd "$D/.."
. "$D/toolchain/toolchain.sh"
S=$("$RUSTC" --print sysroot)
H=$("$RUSTC" -vV|sed -n 's/^host: //p')
# Link the platform startup object just as the SDK does for applications.
# The upstream compiler keeps its unmodified Rust main.
gcc -m32 -c "$D/driver-entry.s" -o "$D/driver-entry.o"
CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 KOS_CARGO_SUBCOMMAND=rustc \
  bash "$U/build-rustc-native.sh" --bin rustc-main -- \
  -C link-arg=--error-limit=0 -C link-arg=--section-start=.text=0x10000 \
  -C "link-arg=$D/driver-entry.o"
"$S/lib/rustlib/$H/bin/llvm-objcopy" -O binary --strip-all "$D/target-driver/i686-driver/debug/rustc-main" "$D/rustc-sidecar.raw"
readelf -SW "$D/target-driver/i686-driver/debug/rustc-main" |grep -E 'hdr|\.text|\.bss'
