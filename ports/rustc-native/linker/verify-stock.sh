#!/usr/bin/env bash
# Verify the actual packaged KOSLD with the pinned stock KolibriOS guest.
set -euo pipefail
[[ $# == 3 ]] || { echo "Usage: $0 ARCHIVE.zip STOCK.iso NEW-PROOF-DIR" >&2; exit 2; }
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
unzip -p "$1" KOSLD.KEX > "$work/KOSLD.KEX"
test -s "$work/KOSLD.KEX"
kit="$root/../../cross-std/kit"
bash "$kit/stage-sysroot.sh" "$work/staged"
bin=${KOLIBRI_RUST_TOOLCHAIN_BIN:-$(dirname -- "$(rustup which --toolchain nightly-2026-11-12 rustc)")}
target=i686-unknown-kolibrios
mkdir -p "$work/sysroot/lib/rustlib/$target"
ln -s "$work/staged/SYSROOT/LIB/RUSTLIB/$target/LIB" "$work/sysroot/lib/rustlib/$target/lib"
cp "$kit/application.ld" "$work/KEX.LD"
printf '.section .text.start,"ax"\n.globl _start\n_start:\nmov $-1,%%eax\nint $0x40\nud2\n' |
    as --32 -o "$work/obj O'Brien.o"
# Keep the synthetic startup and test payload independent. The native archive
# test separately uses the kit's real Rust startup object.
cp "$work/KEX.LD" "$work/RUSTAPP.LD"
cp "$work/obj O'Brien.o" "$work/ENTRY.O"
printf '.section .rodata,"a"\n.byte 91\n' | as --32 -o "$work/PAYLOAD.O"
RUSTC_BOOTSTRAP=1 RUST_TARGET_PATH="$work/staged" "$bin/rustc" -Zunstable-options --target "$target" \
    --sysroot "$work/sysroot" --edition=2024 -C opt-level=1 -C link-arg=--oformat=binary \
    -C "link-arg=-T$work/KEX.LD" -C "link-arg=$work/staged/ENTRY.O" \
    "$root/verify-stock.rs" -o "$work/CHECK.KEX"
KOS_CAPTURE_SECONDS=120 KOS_KEX_CASE=native-kosld KOS_LINKER_FIXTURE="$work" \
    bash "$root/../../cross-prebuilt/verify-kex.sh" "$work/CHECK.KEX" "$2" "$3"

grep -Fx "KOSLD LONG ARGV: PASS" "$3/kosld-receipt.txt"
grep -Fx "KOSLD DIRECT ARGV: PASS" "$3/kosld-receipt.txt"
grep -Fx "KOSLD UPSTREAM RESPONSE ARGV: PASS" "$3/kosld-receipt.txt"

grep -Fx "KOSLD BUNDLED LAYOUT: PASS" "$3/kosld-receipt.txt"
