#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
case "${1:-}" in
    "") fixture=lexer ;;
    --guest-directory-test) fixture=directory ;;
    --disposable-guest-write-test) fixture=writer ;;
    *) echo "usage: $0 [--disposable-guest-write-test | --guest-directory-test]" >&2; exit 2 ;;
esac
test "$#" -le 1
cd "$root"
toolchain=nightly-2026-11-12
commit=3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1
test "$(rustc +"$toolchain" -vV | sed -n 's/^commit-hash: //p')" = "$commit"
sysroot=$(rustc +"$toolchain" --print sysroot)
host=$(rustc +"$toolchain" -vV | sed -n 's/^host: //p')
test -d "$sysroot/lib/rustlib/src/rust/library"
# Stage in a new directory; never patch an installed rustup toolchain.
# Keep the host build outside the SDK checkout so it cannot inherit
# the SDK's default KolibriOS Cargo target.
work=$(mktemp -d "${TMPDIR:-/tmp}/kolibrios-std.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/rust-src" "$work/rustc_lexer/src"
cp -R "$sysroot/lib/rustlib/src/rust/library" "$work/rust-src/"
cp -R "$root/probe" "$work/"
(cd "$work/rust-src"; git apply "$root/kolibrios-experimental-std.patch")
for file in Cargo.toml src/lib.rs; do
    curl -fsSL "https://raw.githubusercontent.com/rust-lang/rust/$commit/compiler/rustc_lexer/$file"         -o "$work/rustc_lexer/$file"
done
cd "$work"
cargo +"$toolchain" run --locked --target "$host" --manifest-path "$work/probe/Cargo.toml" --bin lexer-host -- "$work/probe/fixtures/source.rs"
cd "$work/probe"
export __CARGO_TESTS_ONLY_SRC_ROOT="$work/rust-src/library" KOLIBRIOS_EXPERIMENTAL_STD=1
case "$fixture" in
    writer) set -- --features guest-write-test ;;
    directory) set -- --features guest-dir-test ;;
    *) set -- ;;
esac
cargo +"$toolchain" build --locked --release --bin kolibri-std-probe "$@"
"$sysroot/lib/rustlib/$host/bin/llvm-objcopy" -O binary --strip-all     target/i686-kolibri/release/kolibri-std-probe "$work/$fixture.kex"
mkdir -p "$root/out"
cp "$work/$fixture.kex" "$root/out/$fixture.kex"
echo "$root/out/$fixture.kex"
