#!/usr/bin/env bash
# Apply the shared std and the compiler-only changes before bootstrapping rustc.
set -euo pipefail
if [[ $# != 1 || ! -f $1/compiler/rustc/Cargo.toml ]]; then
    echo "Usage: $0 PINNED-RUST-SOURCE-ROOT" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
source_tree=$(cd -- "$1" && pwd)
bash "$root/../../../stdlib/prepare.sh" "$source_tree"
for name in rust-native-compiler rust-native-archive rust-native-kosld; do
    patch --directory="$source_tree" -p1 --batch --forward --fuzz=0 < "$root/$name.patch"
done
