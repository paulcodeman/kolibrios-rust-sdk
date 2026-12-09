#!/bin/sh
# Check the SDK from a distinct Cargo application, not just its workspace.
set -eu
sdk=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
mkdir -p src .cargo
cp "$sdk/.cargo/config.toml" .cargo/
cp "$sdk/rust-toolchain.toml" "$sdk/i686-kolibri.json" "$sdk/link.x" .
ln -s "$sdk" sdk
cat > Cargo.toml <<'TOML'
[package]
name = "hello-kolibri"
version = "0.1.0"
edition = "2021"

[dependencies]
kos = { path = "sdk" }

[profile.dev]
panic = "abort"

[profile.release]
panic = "abort"
TOML
cat > src/main.rs <<'RUST'
#![no_std]
#![no_main]

use kos::system::debug_write;

#[no_mangle]
pub extern "C" fn kol_main() {
    debug_write("Hello from a separate Cargo app!\n");
    // The SDK entry point terminates the process when this function returns.
}
RUST
python3 "$sdk/tools/build_kex.py" --bin hello-kolibri
test -s target/kex/hello-kolibri.kex
