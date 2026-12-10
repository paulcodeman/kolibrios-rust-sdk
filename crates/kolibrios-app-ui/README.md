# kolibrios-app-ui

Small portable UI layer for Rust programs. It renders a native window,
text and a button on KolibriOS, and shows the same text and actions in a
terminal on Linux and Windows. App state and business logic live in the
application. See [the button counter](../../examples/hwa.rs) for an example.

The KolibriOS-only `SystemConsole` is re-exported from
[kolibrios-console](../kolibrios-console/) for combined UI consumers. It opens
a native `console.obj` window and
exposes standard `std::io::BufRead` and `std::io::Write` streams. Desktop
programs can use `std::io::stdin` and `std::io::stdout` directly. The crate
does not replace `std` or provide its own file or collection APIs.

Add it as a Cargo path dependency when you need this interface:

```toml
[dependencies]
kolibrios-app-ui = { path = "../kolibrios-rust-sdk/crates/kolibrios-app-ui" }
```

Low-level syscall bindings are kept in [kolibrios-abi](../kolibrios-abi/).
