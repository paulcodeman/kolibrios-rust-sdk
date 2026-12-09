#!/bin/sh
# Host-only smoke test: run from anywhere with rustc and fasm on PATH.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/project" "$tmp/out dir" "$tmp/bin"
cp -R "$root/src" "$tmp/project/"
"${RUSTC:-rustc}" --edition=2021 "$root/build.rs" -o "$tmp/build-script"
export OUT_DIR="$tmp/out dir"
cd "$tmp/project"

"$tmp/build-script" > "$tmp/success.log"
test -s "$OUT_DIR/libsyscalls.a"
test ! -e "$OUT_DIR/fasm-work/libsyscalls.a.tmp"
grep -Fq "cargo:rustc-link-search=$OUT_DIR" "$tmp/success.log"
cp src/syscalls.S "$tmp/good.S"
cp "$OUT_DIR/libsyscalls.a" "$tmp/good.a"

expect_failure() {
    if PATH="${2:-$PATH}" "$tmp/build-script" > "$tmp/fail.log" 2>&1; then
        cat "$tmp/fail.log"
        echo 'expected build script failure' >&2
        exit 1
    fi
    grep -Fq "$1" "$tmp/fail.log"
    if grep -Fq 'cargo:rustc-link-search=' "$tmp/fail.log"; then
        cat "$tmp/fail.log"
        exit 1
    fi
    test ! -e "$OUT_DIR/libsyscalls.a"
}

printf '\nintentional invalid assembly\n' >> src/syscalls.S
expect_failure 'fasm failed on src/syscalls.S: exit status:'
grep -Fq 'illegal instruction' "$tmp/fail.log"
cp "$tmp/good.S" src/syscalls.S

expect_failure 'could not launch fasm' "$tmp/bin"

cat > "$tmp/bin/fasm" <<'SH'
#!/bin/sh
printf 'partial object' > "$2"
exit 19
SH
chmod +x "$tmp/bin/fasm"
expect_failure 'exit status: 19' "$tmp/bin"

printf '#!/bin/sh\nexit 0\n' > "$tmp/bin/fasm"
expect_failure 'fasm did not produce' "$tmp/bin"
printf '#!/bin/sh\n: > "$2"\n' > "$tmp/bin/fasm"
expect_failure 'fasm did not produce a nonempty file' "$tmp/bin"

"$tmp/build-script" > "$tmp/recovered.log"
cmp "$tmp/good.a" "$OUT_DIR/libsyscalls.a"
test ! -e "$OUT_DIR/fasm-work/libsyscalls.a.tmp"
grep -Fq "cargo:rustc-link-search=$OUT_DIR" "$tmp/recovered.log"
echo 'FASM: success, stale input, launch failure, partial/missing/empty output, and recovery checked.'
