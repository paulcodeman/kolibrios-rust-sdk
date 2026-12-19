#!/usr/bin/env bash
# Build the test harness only; the bundled compiler is tested in the guest.
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
kit=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/lib/rustlib/i686-unknown-kolibrios"
ln -s "$kit/SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB" "$work/lib/rustlib/i686-unknown-kolibrios/lib"
if [[ -n ${KOLIBRI_RUST_TOOLCHAIN_BIN:-} ]]; then
    rustc="$KOLIBRI_RUST_TOOLCHAIN_BIN/rustc"
else
    rustc=$(rustup which --toolchain nightly-2026-11-12 rustc)
fi
test "$("$rustc" -vV | sed -n 's/^commit-hash: //p')" = 3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1
RUSTC_BOOTSTRAP=1 RUST_TARGET_PATH="$kit" "$rustc" "$root/driver-cli.rs" -Zunstable-options --edition=2024 \
    --target i686-unknown-kolibrios --sysroot "$work" -Copt-level=1 \
    -C link-arg=--oformat=binary -C "link-arg=-T$kit/RUSTAPP.LD" -C "link-arg=$kit/ENTRY.O" \
    -o "$out"
