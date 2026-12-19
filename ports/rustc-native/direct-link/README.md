# Link from the compiler inside KolibriOS

The experimental native rustc can invoke its companion
[`KOSLD.KEX`](../linker/) to produce a fresh application directly. Use
the pinned [native build](../mvp/) and stage its matching standard library,
target JSON, startup object and linker script:

```sh
bash ports/rustc-native/direct-link/prepare.sh /path/to/kolibri-mvp /tmp/native-direct
```

Copy the contents of `/tmp/native-direct/product` to `/hd0/1` on a fresh
FAT disk in KolibriOS. Put the following in `/hd0/1/BUILD.ARG`, one
argument per line. Start `/hd0/1/RUSTC.KEX` with the parameter
`@/hd0/1/BUILD.ARG`. The output is `/tmp0/1/NEWAPP.KEX`; use the debug
board to see the compiler's diagnostics and the application's output.

```text
-Zunstable-options
-Zcodegen-backend=llvm
--edition=2024
-C
opt-level=1
-C
lto=off
--emit=link
--crate-name
direct
/hd0/1/HELLO.RS
-o
/tmp0/1/NEWAPP.KEX
```

The bootstrapped compiler, standard library and startup object are
prebuilt. The sample Rust source, object files, compiler-generated
allocator and final KEX are built and linked inside the guest. The
compiler locates target libraries next to its executable in `SYSROOT`
(or in `lib/rustlib` above a standard `bin` installation). An explicit
`--sysroot` still overrides that default. The compiler requires a fresh output on the guest RAM disk and a cooperative
success report from the linker. The default native linker is the bundled
`KOSLD.KEX` beside rustc; an explicit `-Clinker` still takes precedence.
With the GNU LLD compiler invocation, KOSLD supplies `RUSTAPP.LD` and
`ENTRY.O` from its own directory when no linker script is specified.
Supply both a script and startup object to select a custom layout.
Neither default lookup searches the working directory or PATH.
The native compiler uses the built-in `i686-unknown-kolibrios` target by
default. The bundled std is built for that named target. An explicit JSON
path selects a different Rust target identity and needs a separately built
sysroot; it is not an alias for the built-in target.

The compiler starts the matched KOSLD with ordinary std Command and
checks the actual exit status. Rebuild compiler and linker together:
older linkers do not understand the quoted job argument or retry a busy
status mailbox. An unrelated process exit is not treated as success. The linker handles
a bounded subset of GNU LLD arguments for i386 and validates the KEX
before the compiler moves it to the final name. Native rustc gets its command
line through the same KolibriOS startup and standard-library argument parser
as ordinary applications. Use one writer per
output path. This is not a native Cargo or general process API; Linux
and Windows cross builds do not use this bridge.

The staged QEMU regression runner takes the `product` directory,
a stock test ISO fixture directory, its FAT32 MBR fixture, and a new
result directory. It uses a quoted response-file path containing spaces.
The last argument is one of `good`, `type-error`,
`link-error`, `stale`, `no-status`, `long-response`, `relocated-flat`
or `relocated-bin`. The latter two compile without `--sysroot` from a
subdirectory containing spaces. Keep the staged launchers alongside
the runner and run each case in a separate guest. `KOS_TMPDIR` can point at
a larger scratch directory.

For an unchanged two-crate application, see [native direct minigrep](minigrep/).
