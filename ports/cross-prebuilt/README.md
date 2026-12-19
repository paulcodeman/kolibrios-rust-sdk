# Rust cross-compiler for KolibriOS

These kits run on x64 Linux or x64 Windows and produce 32-bit KolibriOS
applications. Each contains the official pinned rustc and rust-lld binaries,
the custom target and its matching experimental std, startup object, and
linker script. No separate Rust installation or C compiler is used by
the compile wrapper.

With Python 3.11 or newer, from the extracted kit:

~~~text
python3 compile-kex.py hello.rs -o HELLO.KEX
~~~

On Windows use py -3 compile-kex.py hello.rs -o HELLO.KEX. Choose a new
output filename on a local filesystem that supports hard links. Copy
HELLO.KEX to KolibriOS and launch it with the debug board open; the
program prints CROSS KOLIBRI STD: PASS.

The included compiler is Rust nightly 2026-11-12, commit
3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1; its target libraries must stay
in sync. The wrapper compiles single binaries with standard fn main().
It does not provide complete std, native Cargo or all crates and OS APIs.
The repository keeps the source of the bundled hello.rs in examples/.

The two host kits get the same freshly built target artifact. The native
KolibriOS kit uses the same [sysroot build script](../cross-std/kit/stage-sysroot.sh).
The host wrapper selects the named `i686-unknown-kolibrios` target and
resolves its definition only in the package. Passing the JSON file as a
target path instead would select a different Rust metadata identity.

Use the same command with any source under `examples/`, for instance
`python3 compile-kex.py examples/hwa.rs -o HWA.KEX`. See the
[examples guide](https://github.com/paulcodeman/kolibrios-rust-sdk/tree/main/examples)
for what each program does.
