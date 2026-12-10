# Rust examples for KolibriOS

The same ordinary Rust sources run on Linux, Windows and KolibriOS. On
Linux and Windows the UI examples have a terminal interface; on KolibriOS
they use native windows and the stock console. Application logic is shared.

| Source | What it demonstrates | Where to see the result in KolibriOS |
| --- | --- | --- |
| [hello.rs](hello.rs) | Basic `println!` | Debug board |
| [console.rs](console.rs) | Output in the system `console.obj` window | Console window |
| [bf.rs](bf.rs) | Interactive Brainfuck interpreter with bounded execution | Console window |
| [fs_demo.rs](fs_demo.rs) | Read the first 256 bytes with `std::fs::File` | Debug board |
| [tiny_wc.rs](tiny_wc.rs) | Count lines, words and bytes with `std::io::Read` | Debug board |
| [hwa.rs](hwa.rs) | Window, localized text and a button counter | App window |
| [dark.rs](dark.rs) | Switch the window's client area between light and dark | App window |

Follow the [quick start](../README.md#quick-start-linux-and-windows) to get the
cross kit. From its extracted directory, build any of these sources from this
repository. Keep the `examples/` and `crates/` directories together:
the window examples use `crates/kolibrios-app-ui/`, and `bf.rs` and
`console.rs` use `crates/kolibrios-console/`. Both share the native ABI.

```sh
python3 compile-kex.py /path/to/kolibrios-rust-sdk/examples/hwa.rs -o HWA.KEX
```

On Windows use `py -3` in place of `python3` and your local source path.
Launch the resulting KEX in KolibriOS. For text printed to the debug board,
open `/sys/develop/board` before launching. The file examples take an optional
absolute KolibriOS path, e.g. `"/hd0/1/Sample Data.txt"`, and default to
`/sys/settings/autorun.dat`. The console examples need the standard
`/sys/lib/console.obj`. In `bf`, enter one program per line; a blank line
ends the session. The usual eight Brainfuck instructions are supported.

On Linux or Windows, build for your own host instead (no KolibriOS kit needed):

```sh
rustc --edition=2024 examples/hwa.rs -o hwa
./hwa
```

On Windows use `-o hwa.exe` and run `.\hwa.exe` in PowerShell.
Press **Enter** to trigger the default action; type **q** to quit. Pass a path
to the file examples on desktop, where the system boot file is not present.

For a new port, use ordinary Rust and `std` for files, arguments, and
memory. Only add an OS-specific adapter where you need it: for example,
[kolibrios-app-ui](../crates/kolibrios-app-ui/) handles native windows, while
[kolibrios-console](../crates/kolibrios-console/) handles interactive console
input and output. Use Cargo path dependencies when combining adapters.
The standalone examples include a single adapter directly because the
prebuilt KEX wrapper takes one entry file. Both adapters share the
[KolibriOS ABI](../crates/kolibrios-abi/).

For a multi-crate project, see the
[unmodified Rust Book minigrep](../ports/rustc-native/direct-link/minigrep/),
which also builds with the [Linux Cargo helper](../ports/cross-std/).
