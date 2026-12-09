# Experimental native rustc milestone

This is **not a native Rust compiler release**. It runs the upstream
`rustc_lexer` (the tokenizer used inside rustc) in KolibriOS, against an
experimental Rust standard library. The normal Windows and Linux
cross-compilation workflow at the repository root is unchanged.

## Reproduce the milestone

On a Linux host with Git, curl and Rustup:

```sh
rustup toolchain install nightly-2026-11-12 --profile minimal --component rust-src --component llvm-tools-preview
sh ports/rustc-native/rebuild.sh
```

The script pins the compiler source to
[3ef0c22c](https://github.com/rust-lang/rust/tree/3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1),
patches a private copy of the Rust library, builds and checks the same
lexer on Linux, and prints the path to the KolibriOS `lexer.kex`. It never
changes the installed toolchain or patches the lexer. The copied library
requires explicit experimental opt-in; it is not the standard SDK mode.

Copy [the fixture](probe/fixtures/source.rs) into a KolibriOS VM as
`/sys/LEXER.RS`, then open `lexer.kex`. The guest image also needs
`/sys/settings/autorun.dat`, which is present in the test ISO. The window
should say `RUSTC LEXER: PASS`: the same 17 token kinds and byte spans
were checked on Linux and KolibriOS, including a Cyrillic identifier,
nested comment and raw string. The probe also exercises a normal Rust
`main`, allocations with alignment, debug-board stdout/stderr and file
reads with error handling.

### Optional write test in a disposable guest

```sh
sh ports/rustc-native/rebuild.sh --disposable-guest-write-test
```

Run `writer.kex` only in a disposable VM with a writable guest RAM disk
at `/tmp0/1` and the test ISO attached read-only. Do not mount any host
share or personal disk there. The test creates or overwrites
`/tmp0/1/RUST-STDT.BIN` and intentionally leaves it empty. It writes and
verifies 16,527 bytes, overwrites with a shorter value, truncates to zero,
and checks errors for a missing directory and write-protected CD. It
also reads the CD's `readme.txt` to distinguish a read-only device from
an absent one. On success it displays `RUSTC WRITE: PASS`. The default
`lexer.kex` does not write any files.

### Optional read-only directory test

```sh
sh ports/rustc-native/rebuild.sh --guest-directory-test
```

With the same boot ISO and lexer fixture, add a `DIRTEST/EMPTY`
subdirectory to the ISO boot RAM disk (mounted as `/rd/1`), files
`DIRTEST/CASE00.TXT` through `DIRTEST/CASE19.TXT`, and `DIRTEST/язык.txt`.
Each file must contain the three bytes `abc`. Launch `directory.kex`
from a read-only floppy or the RAM disk. The test visits multiple pages of entries, drops the
special `.` and `..` entries, verifies UTF-8 names, type, size and
readback, and checks an empty folder, a missing path, a file in place of
a directory, and enumeration on the ISO. Success: `RUSTC DIR: PASS`.

## Boundaries and next work

`std::fs` currently supports reads and create/truncate + sequential writes
on absolute UTF-8 paths, within the 32-bit file offset range. It performs
path-based calls, not native handle-preserving operations. It does not
provide append, exclusive creation, seeking or durability guarantees.
Directory iteration supports absolute UTF-8 paths, and reports type and
size from the returned directory records. Malformed names are errors;
standalone path metadata and timestamps are not implemented. Thread-local storage is a single-threaded prototype,
without OS randomness. Do not use this as a general or secure std port.

Full rustc still needs richer filesystem support, process launch, command
arguments, threading (or a deliberate single-thread adaptation: normal rustc spawns
a compilation thread even in its serial path), a native code-generation
backend and a linker. The end-to-end milestone is a genuine upstream
`rustc.kex` accepting source in the guest, rejecting invalid Rust with
diagnostics, and compiling valid Rust into a runnable `.kex` without any
host compilation step for that source. This test is not yet possible.
See the [Rust target porting guide](https://rustc-dev-guide.rust-lang.org/building/new-target.html).
The upstream-derived patch uses Rust's [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) license.
