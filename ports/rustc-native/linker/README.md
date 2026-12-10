# Standalone native KolibriOS linker

`KOSLD.KEX` links ELF32/i386 inputs into a flat KolibriOS executable using
the ported LLVM LLD. It takes explicit input and output names and does not
run the application it creates. The older fixed `LINKIT.KEX` fixture is
unchanged.

## Build and use

First prepare the pinned [native Rust and LLVM build](../mvp/).
From the SDK repository, pass its build directory (the parent directory
containing `llvm-build-kit` and `target-driver`) and a new output filename:

```sh
bash ports/rustc-native/linker/build.sh /path/to/out-native /tmp/KOSLD.KEX
```

In KolibriOS, open the debug board and launch `KOSLD.KEX` with the absolute
path to a text job file as its one launch parameter. For example, a job
stored at `/hd0/1/job.txt` could contain:

```text
/hd0/1/my app.KEX
/hd0/1/my layout.ld
/hd0/1/start.o
/hd0/1/main.o
```

Lines are: new output path ending in `.kex`, linker script, then the input
files. Put each path on its own line, using absolute guest paths. Spaces
in paths are literal; do not add quotes in the job file. A successful job
prints `KOSLD: PASS`. Link errors and invalid executable headers do not
publish an output. Use a fresh output name and do not have another program
writing to that path concurrently; this port does not implement atomic
exclusive creation.

This job format is not a general LLD command line. It uses ELF32/i386 and
a flat KEX layout; it does not support LTO or native Cargo.

For the compiler-driven protocol, see [native direct linking](../direct-link/).
