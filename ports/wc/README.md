# Portability example: tiny-wc

`logic.rs` implements a small subset of `wc`: counts LF-terminated lines,
ASCII-whitespace-delimited words and bytes. It has no OS dependencies.
`host.rs` calls it with `std::fs::File`; the
[KolibriOS adapter](../../examples/tiny_wc.rs) calls the same source with an SDK
reader. The counting loop does not fork by target, and handles words split
across read buffers.

From the SDK root:

```sh
mkdir -p target
rustc --edition=2021 ports/wc/host.rs -o target/tiny-wc
target/tiny-wc sample.txt
python3 tools/build_kex.py --locked --example tiny_wc
```

Open `target/kex/tiny_wc.kex` in KolibriOS. With no parameters it counts the
stock `/sys/settings/autorun.dat`. With a parameter, it treats the **whole**
parameter string as one file path. For example, an autorun entry can pass
`/sys/SAMPLE DATA.TXT` as one argument. This example does not split argv or
offer GNU wc flags, locale support, stdin, or multiple inputs. It expects a
UTF-8 path; ASCII also works in launchers using a legacy encoding.

## Pattern for the next port

| Host dependency | First KolibriOS replacement | Remaining work |
| --- | --- | --- |
| Pure parsing, checksums, math or text processing | Keep source shared; use `core` / `alloc` | Check dependency features and resource limits |
| `std::env::args` | `kos::launch::parameters` returns the raw bounded C string | Decide how to split command options and paths; no environment variables |
| `File::open` + streamed reads | `kos::fs::FileReader`, with explicit errors | No general filesystem compatibility: writes, directory iteration and richer path/metadata APIs are separate work |
| `println!` to the host console | `writeln!` through `core::fmt::Write` and `kos::dll::Console` | Native console is not host stdout; confirm encoding and any required I/O/error behavior |
| Threads, sockets or a host-specific runtime | Not provided by these adapters | Audit each dependency and add/test the required OS APIs before trying a full port |

Run `sh test/portable-wc.sh` for unit tests, an exact host comparison with
`LC_ALL=C wc -l -w -c`, and a validated KolibriOS cross-build. The host
reference intentionally compares bytes and ASCII word semantics, not Unicode
segmentation.
