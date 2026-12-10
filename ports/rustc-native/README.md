# Native Rust for KolibriOS

The native kit runs pinned upstream Rust and LLVM/LLD inside KolibriOS.
It builds regular Rust programs against the [shared experimental `std`](../../stdlib/).
The compiler starts as `RUSTC.KEX`; keep `RUSTC.BIN` and `KOSLD.KEX` alongside it.

- [Build the native compiler and linker from source](mvp/).
- [Stage the matching standard library and build a KEX in the guest](direct-link/).
- [Build the unchanged two-crate Minigrep example in KolibriOS](direct-link/minigrep/).
- [Package and verify a release archive](release/).

Native Cargo, threads and networking remain unsupported. The early tokenizer
and fixed-linker experiments are superseded by direct linking.
The upstream-derived patches use Rust's [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) license.
