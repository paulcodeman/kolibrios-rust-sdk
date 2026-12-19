#!/usr/bin/env bash
# Standalone opt-in probes; never select a different std runtime.
set -euo pipefail
if (( $# < 2 || $# > 3 )); then
  echo "Usage: $0 STOCK.ISO NEW-RESULTS-DIR [LOCAL-TOOLS-FIXTURE]" >&2
  exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
tests="$root/test/stock-thread-probes"
iso=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
tools=()
if (( $# == 3 )); then tools=("$3"); fi
mkdir -- "$out"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$root"
tool=$(python3 -c 'import tomllib; print(tomllib.load(open("rust-toolchain.toml", "rb"))["toolchain"]["channel"])')
if [[ -n ${KOLIBRI_RUST_TOOLCHAIN_BIN:-} ]]; then
  bin=$(realpath -e -- "$KOLIBRI_RUST_TOOLCHAIN_BIN")
else
  bin=$(dirname -- "$(rustup which --toolchain "$tool" rustc)")
fi
export KOLIBRI_RUST_TOOLCHAIN_BIN="$bin"
export RUSTC_BOOTSTRAP=1
rustc="$bin/rustc"
bash "$root/ports/cross-std/kit/stage-sysroot.sh" "$work/staged"
library=$("$rustc" --print sysroot)/lib/rustlib/src/rust/library
sync="$library/std/src/sys/sync"
mkdir -p "$work/sysroot/lib/rustlib/i686-unknown-kolibrios"
ln -s -- "$work/staged/SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB" "$work/sysroot/lib/rustlib/i686-unknown-kolibrios/lib"
as --32 "$tests/worker.s" -o "$work/worker.o"
# Copy pinned upstream implementations, not copies of their algorithms.
# Redirect private module paths to the fixture and remove standalone-inapplicable diagnostic attrs.
for pair in mutex:mutex condvar:condvar thread_parking:parker rwlock:rwlock once:once; do
  sed -e 's@crate::sys::sync::futex@crate::futex@g' \
      -e 's@crate::sys::sync::Mutex@crate::raw_mutex::Mutex@g' \
      -e 's@use crate::sync as public;@use crate::public_fixture as public;@' \
      -e 's@use crate::sync::once::OnceExclusiveState;@use crate::public_fixture::OnceExclusiveState;@' \
      -e '/rustc_diagnostic_item/d' \
      "$sync/${pair%:*}/futex.rs" > "$work/raw_${pair#*:}.rs"
done
for name in lazy-futex deadline rw-once stack-registry command-relay; do
  cp -- "$tests/$name.rs" "$work/$name.rs"
  RUST_TARGET_PATH="$work/staged" "$rustc" -Zunstable-options --target i686-unknown-kolibrios \
    --sysroot "$work/sysroot" --edition=2024 -A dead_code -C opt-level=1 \
    -C link-arg=--oformat=binary -C "link-arg=-T$work/staged/RUSTAPP.LD" \
    -C "link-arg=$work/staged/ENTRY.O" -C "link-arg=$work/worker.o" \
    -o "$work/$name.kex" "$work/$name.rs"
  KOS_KEX_CASE="thread-$name" bash "$root/ports/cross-prebuilt/verify-kex.sh" \
    "$work/$name.kex" "$iso" "$out/$name" "${tools[@]}"
done
