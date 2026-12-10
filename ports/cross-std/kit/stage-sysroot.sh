#!/usr/bin/env bash
# Build the one target sysroot used by KolibriOS, Linux and Windows kits.
set -euo pipefail
if [[ $# != 1 ]]; then
    echo "Usage: $0 NEW-OUTPUT-DIRECTORY" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
out=$(realpath -m -- "$1")
if [[ -e "$out" || -L "$out" ]]; then
    echo "Choose a fresh output directory: $out" >&2
    exit 2
fi
tool=nightly-2026-11-12
if [[ -n ${KOLIBRI_RUST_TOOLCHAIN_BIN:-} ]]; then
    bin=$(realpath -e -- "$KOLIBRI_RUST_TOOLCHAIN_BIN")
else
    bin=$(dirname -- "$(rustup which --toolchain "$tool" rustc)")
fi
export PATH="$bin:$PATH" RUSTC="$bin/rustc" RUSTC_BOOTSTRAP=1
if [[ $("$RUSTC" -vV | sed -n 's/^commit-hash: //p') != 3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1 ]]; then
    echo "This build requires the pinned Rust nightly $tool" >&2
    exit 2
fi
sysroot=$("$RUSTC" --print sysroot)
library=$sysroot/lib/rustlib/src/rust/library
test -d "$library" || { echo "Install rust-src for $tool" >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cp -a -- "$library" "$work/library"
(cd "$work"; git apply --whitespace=nowarn --include='library/*' "$root/../../rustc-native/mvp/rust-native-mvp-source.patch")
cp -a -- "$root/../overlay/library/." "$work/library/"
cp -- "$root/i686-unknown-kolibrios.json" "$work/"
as --32 "$root/entry.s" -o "$work/ENTRY.O"
mkdir "$work/src"
cat > "$work/Cargo.toml" <<'TOML'
[package]
name = "kolibrios-std-support"
version = "0.1.0"
edition = "2024"
TOML
printf 'fn main() {}\n' > "$work/src/main.rs"
export CARGO_TARGET_DIR="$work/target" __CARGO_TESTS_ONLY_SRC_ROOT="$work/library"
export KOLIBRIOS_EXPERIMENTAL_STD=1 CARGO_INCREMENTAL=0
cd -- "$work"
cargo rustc --release --target "$work/i686-unknown-kolibrios.json" -Zjson-target-spec \
    -Zbuild-std=std,panic_abort -Zbuild-std-features=compiler-builtins-mem -- \
    -C opt-level=1 -C save-temps=yes \
    -C "link-arg=-T$root/application.ld" -C "link-arg=$work/ENTRY.O"
rel=SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB
mkdir -p "$work/disk/$rel"
build="$work/target/i686-unknown-kolibrios/release"
find "$build" -type f \( -name 'lib*.rlib' -o -name 'lib*.rmeta' \) \
    -exec cp -- '{}' "$work/disk/$rel/" \;
shopt -s nullglob
std_metadata=("$work/disk/$rel"/libstd-*.rmeta)
std_rlibs=("$work/disk/$rel"/libstd-*.rlib)
[[ ${#std_metadata[@]} = 1 && ${#std_rlibs[@]} = 1 ]] || { echo 'Missing unique std library and metadata' >&2; exit 1; }
if ! [[ -s ${std_metadata[0]} && -s ${std_rlibs[0]} ]]; then exit 1; fi
# Include only the compiler-generated default allocator forwarders. The host
# bootstrap main is never copied into the guest or linked with its application.
shims=()
while IFS= read -r -d '' object; do
    syms=$(nm -g --defined-only "$object" 2>/dev/null || :)
    if printf '%s\n' "$syms" | grep -q ' T .*__rust_alloc$' &&
       ! printf '%s\n' "$syms" | grep -q ' T main$'; then
        shims+=("$object")
    fi
done < <(find "$build" -name '*.o' -type f -print0)
[[ ${#shims[@]} = 1 ]] || { echo 'Missing unique default allocator shim' >&2; exit 1; }
cp -- "${shims[0]}" "$work/disk/SHIM.O"
cp -- "$work/"{ENTRY.O,i686-unknown-kolibrios.json} "$work/disk/"
cp -- "$root/application.ld" "$work/disk/RUSTAPP.LD"
mkdir -- "$out"
cp -R -- "$work/disk/." "$out/"
printf 'Shared KolibriOS sysroot staged at %s\n' "$out"
