#!/usr/bin/env bash
# Install the common KolibriOS std sources into a fresh pinned Rust source tree.
set -euo pipefail

if [[ $# != 1 || ! -f $1/library/std/Cargo.toml ]]; then
    echo "Usage: $0 PINNED-RUST-SOURCE-ROOT" >&2
    exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
source_tree=$(cd -- "$1" && pwd)

while IFS= read -r -d '' file; do
    target="$source_tree/${file#"$root/"}"
    if [[ -e "$target" || -L "$target" ]]; then
        echo "Expected a new KolibriOS std source file: $target" >&2
        exit 1
    fi
done < <(find "$root/library" -type f -print0)

patch --directory="$source_tree" -p1 --batch --forward --fuzz=0 < "$root/upstream.patch"
cp -R -- "$root/library/." "$source_tree/library/"
