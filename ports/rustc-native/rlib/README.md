# Build an rlib inside KolibriOS

The native compiler can archive a Rust library in its RAM scratch directory.
This fixture builds the unmodified Rust Book minigrep library, including the
Rust metadata used by another crate. For a test with a separate object and
metadata file, see [native minigrep](../minigrep/).

Rebuild the [native compiler](../mvp/) with this revision and prepare the
[minigrep fixture](../minigrep/) using that compiler. From the repository
root, assemble the two additional guest launchers:

```sh
fasm ports/rustc-native/rlib/BUILD-LIB.asm /tmp/kolibri-native-minigrep/LIBSTART.KEX
fasm ports/rustc-native/rlib/EXPORT-LIB.asm /tmp/kolibri-native-minigrep/EXPLIB.KEX
```

Copy the prepared files to a fresh FAT volume mounted as `/hd0/1` in a fresh
KolibriOS guest. Open the debug board, then launch `EXPLIB.KEX` and
`LIBSTART.KEX` without waiting between them. This compiles `MINILIB.RS` to a
regular `libminigrep.rlib` on the RAM disk and copies it to `/hd0/1`.
The exporter verifies the archive signature. A dependent guest invocation
can pass `--extern minigrep=/hd0/1/libminigrep.rlib` and include the archive
in the native linker inputs.

The archive writer uses an internal fresh scratch directory and removes it
nonrecursively once empty. This does not enable general exclusive file
creation for Rust applications. The fixture still uses one codegen unit,
no compiler optimizations, and no LTO or native Cargo.
