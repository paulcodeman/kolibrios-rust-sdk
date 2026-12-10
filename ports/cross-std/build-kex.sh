#!/usr/bin/env bash
# Build an ordinary Rust Cargo binary with experimental KolibriOS std on x86_64 Linux.
set -euo pipefail

if [[ $# != 3 ]]; then
    echo "Usage: $0 PATH/TO/Cargo.toml BINARY-NAME OUTPUT.kex" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
manifest=$(realpath -e -- "$1")
bin=$2
[[ $bin =~ ^[A-Za-z0-9_][A-Za-z0-9_-]*$ ]] || { echo "Invalid binary name: $bin" >&2; exit 2; }
output=$(realpath -m -- "$3")
[[ ${output,,} == *.kex && -d $(dirname -- "$output") ]] || { echo "Output must be a .kex path in an existing directory" >&2; exit 2; }
if [[ -e "$output" || -L "$output" ]]; then
    echo "Output already exists; choose a fresh path: $output" >&2
    exit 2
fi
toolchain=nightly-2026-11-12
if [[ -n ${KOLIBRI_RUST_TOOLCHAIN_BIN:-} ]]; then
    toolchain_bin=$(realpath -e -- "$KOLIBRI_RUST_TOOLCHAIN_BIN")

else
    toolchain_bin=$(dirname -- "$(rustup which --toolchain "$toolchain" rustc)")
fi
if [[ $("$toolchain_bin/rustc" -vV | sed -n 's/^commit-hash: //p') != 3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1 ]]; then
    echo "This build requires the pinned Rust nightly $toolchain" >&2
    exit 2
fi

sysroot=$("$toolchain_bin/rustc" --print sysroot)
library=$sysroot/lib/rustlib/src/rust/library
objcopy=$sysroot/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-objcopy
[[ -d $library && -x $objcopy ]] || { echo "Install rust-src and llvm-tools-preview for $toolchain" >&2; exit 2; }

work=$(mktemp -d)
temporary=
trap 'rm -rf -- "$work"; if [[ -n $temporary ]]; then rm -f -- "$temporary"; fi' EXIT
cp -a -- "$library" "$work/library"
(cd "$work"; git apply --whitespace=nowarn --include='library/*' "$root/../rustc-native/mvp/rust-native-mvp-source.patch")
cp -a -- "$root/overlay/library/." "$work/library/"
as --32 "$root/kit/entry.s" -o "$work/entry.o"
export PATH="$toolchain_bin:$PATH"
export RUSTC="$toolchain_bin/rustc" RUSTC_BOOTSTRAP=1 KOLIBRIOS_EXPERIMENTAL_STD=1 CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR="$work/target" __CARGO_TESTS_ONLY_SRC_ROOT="$work/library"

cd -- "$(dirname -- "$manifest")"
"$toolchain_bin/cargo" rustc --manifest-path "$manifest" --bin "$bin" --locked --release \
    --target "$root/kit/i686-unknown-kolibrios.json" -Zjson-target-spec \
    -Zbuild-std=std,panic_abort -Zbuild-std-features=compiler-builtins-mem -- \
    -C "link-arg=-T$root/kit/application.ld" -C "link-arg=$work/entry.o"
temporary=$(mktemp --tmpdir="$(dirname -- "$output")" .kex.XXXXXXXX)
"$objcopy" -O binary --strip-all "$work/target/i686-unknown-kolibrios/release/$bin" "$temporary"
python3 - "$temporary" <<'PY'
import os, struct, sys
with open(sys.argv[1], 'rb') as image:
    data = image.read(36)
    length = os.fstat(image.fileno()).st_size
if len(data) != 36 or not data.startswith(b'MENUET01'):
    sys.exit('Build did not create a valid KolibriOS KEX header')
version, entry, end, memory, stack, params, path = struct.unpack_from('<7I', data, 8)
if not (version == 1 and 36 <= entry < end == length <= 16*1024*1024
        and end <= path < params < stack <= memory):
    sys.exit(f'Invalid KEX layout or image exceeds the KolibriOS 16 MiB loader limit: {length} bytes')
PY
ln -T -- "$temporary" "$output"
printf 'Built %s (%s bytes)\n' "$output" "$(stat -c '%s' "$output")"
