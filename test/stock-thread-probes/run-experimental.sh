#!/usr/bin/env bash
# Build the test-only std overlay in disposable files, not in this checkout.
set -euo pipefail
if (( $# < 2 || $# > 3 )); then
  echo "Usage: $0 STOCK.ISO NEW-RESULTS-DIR [LOCAL-TOOLS-FIXTURE]" >&2
  exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
tests="$root/test/stock-thread-probes/experimental"
iso=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
tools=()
if (( $# == 3 )); then tools=("$(realpath -e -- "$3")"); fi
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
mkdir -p "$work/probe/ports/cross-std"
cp -R -- "$root/ports/cross-std/kit" "$work/probe/ports/cross-std/"
# This disposable runtime is actually multithreaded; do not generate atomics
# with LLVM's single-thread synchronization scope or use that target for normal SDK builds.
python3 - "$work/probe/ports/cross-std/kit/i686-unknown-kolibrios.json" <<'PYTARGET'
import json, sys
from pathlib import Path
p = Path(sys.argv[1])
target = json.loads(p.read_bytes())
assert target["singlethread"] is True
target["singlethread"] = False
target["stack-probes"] = {"kind": "inline"}
p.write_text(json.dumps(target) + "\n")
PYTARGET
cp -R -- "$root/stdlib" "$work/probe/"
patch --directory="$work/probe" -p1 --batch --forward --fuzz=0 < "$tests/private-sysroot.patch"
overlay="$work/probe/stdlib/library/std/src/sys"
install -D -- "$tests/thread-backend.rs" "$overlay/thread/kolibrios_thread_probe.rs"
install -D -- "$tests/tls-backend.rs" "$overlay/thread_local/key/kolibrios_probe.rs"
install -D -- "$tests/futex-backend.rs" "$overlay/sync/futex/kolibrios_probe.rs"
bash "$work/probe/ports/cross-std/kit/stage-sysroot.sh" --experimental-json-identity "$work/staged"
mkdir -p "$work/sysroot/lib/rustlib/i686-unknown-kolibrios"
ln -s -- "$work/staged/SYSROOT/LIB/RUSTLIB/i686-unknown-kolibrios/LIB" "$work/sysroot/lib/rustlib/i686-unknown-kolibrios/lib"
sed 's/0x31305445/0x32305445/' "$work/staged/RUSTAPP.LD" > "$work/foreign.LD"
for name in spawn-join owned-tls-stress foreign-slot supervised-exit; do
  linker="$work/staged/RUSTAPP.LD"
  if [[ $name == foreign-slot ]]; then linker="$work/foreign.LD"; fi
  "$bin/rustc" -Zunstable-options --target "$work/staged/i686-unknown-kolibrios.json" \
    --sysroot "$work/sysroot" --edition=2024 -C opt-level=1 \
    -C link-arg=--oformat=binary -C "link-arg=-T$linker" \
    -C "link-arg=$work/staged/ENTRY.O" -o "$work/$name.kex" "$tests/$name.rs"
  KOS_CAPTURE_SECONDS="${KOS_EXPERIMENTAL_CAPTURE_SECONDS:-44}" KOS_KEX_CASE="experimental-$name" \
    bash "$root/ports/cross-prebuilt/verify-kex.sh" "$work/$name.kex" "$iso" "$out/$name" "${tools[@]}"
done
