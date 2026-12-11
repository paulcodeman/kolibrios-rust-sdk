#!/usr/bin/env bash
# Collect public license texts for the pinned upstream build.
set -euo pipefail
if (( $# != 2 && $# != 3 )); then
  echo "Usage: $0 PINNED-RUST-SOURCE NEW-NOTICES-DIRECTORY [PATCHED-LIBC-SOURCE]" >&2
  exit 2
fi
rust=$(realpath -e -- "$1")
out=$(realpath -m -- "$2")
mkdir -- "$out"
mkdir -- "$out/"{rust,llvm,gcc,musl,rust-book,crates}
cp -- "$rust/"{COPYRIGHT,LICENSE-MIT,LICENSE-APACHE} "$out/rust/"
cp -R -- "$rust/LICENSES" "$out/rust/"
fetch() { curl -fsSL --retry 2 --max-time 60 "$1" -o "$2"; }
llvm=https://raw.githubusercontent.com/rust-lang/llvm-project/0a5579eb649d3634a9c30ac873300cc2944fa070
fetch "$llvm/llvm/LICENSE.TXT" "$out/llvm/LLVM.txt"
fetch "$llvm/lld/LICENSE.TXT" "$out/llvm/LLD.txt"
gcc=https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-14.2.0
fetch "$gcc/COPYING3" "$out/gcc/COPYING3"
fetch "$gcc/COPYING.RUNTIME" "$out/gcc/COPYING.RUNTIME"
book=https://raw.githubusercontent.com/rust-lang/book/c976903459e37407cfa6964530ea3469957b3549
fetch "$book/LICENSE-MIT" "$out/rust-book/LICENSE-MIT"
fetch "$book/LICENSE-APACHE" "$out/rust-book/LICENSE-APACHE"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
fetch 'https://deb.debian.org/debian/pool/main/m/musl/musl_1.2.5.orig.tar.gz' "$work/musl.tar.gz"
echo "a9a118bbe84d8764da0ea0d28b3ab3fae8477fc7e4085d90102b8596fc7c75e4  $work/musl.tar.gz" | sha256sum --strict -c
tar -xOf "$work/musl.tar.gz" musl-1.2.5/COPYRIGHT > "$out/musl/COPYRIGHT"
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
python3 "$root/../../cross-std/kit/collect-crate-notices.py" \
  "${CARGO_HOME:-$HOME/.cargo}" "$out/crates" "$rust/Cargo.lock" "$rust/library/Cargo.lock"
if (( $# == 3 )); then
  libc=$(realpath -e -- "$3")
  mkdir -p -- "$out/crates/${libc##*/}"
  cp -- "$libc/"{LICENSE-MIT,LICENSE-APACHE} "$out/crates/${libc##*/}/"
fi
