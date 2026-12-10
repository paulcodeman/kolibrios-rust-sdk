# Rust examples for KolibriOS

These are regular Rust programs with `fn main()`. They use the shared
experimental KolibriOS standard library, not the freestanding SDK entry point.

| Source | What it demonstrates | Where to see the result |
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
repository. Keep `support/` beside the example files when copying them.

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

The shared [support module](support/) only bridges native GUI and console
APIs that are not in `std`. For a multi-crate project, see the
[unmodified Rust Book minigrep](../ports/rustc-native/direct-link/minigrep/),
which also builds with the [Linux Cargo helper](../ports/cross-std/).
