# kolibrios-console

Use the stock KolibriOS `/sys/lib/console.obj` without pulling in the window
and button adapter. `SystemConsole::open` exposes ordinary `BufRead` and
`Write` streams; it is available only on KolibriOS. On desktop hosts, use
`std::io::stdin` and `std::io::stdout` directly.

```toml
[target.'cfg(target_os = "kolibrios")'.dependencies]
kolibrios-console = { path = "../kolibrios-rust-sdk/crates/kolibrios-console" }
```

See [bf.rs](../../examples/bf.rs) for a cross-platform interactive example.
