# Shared Rust standard library for KolibriOS

This directory is the single source of the KolibriOS changes to Rust's
standard library. It is not a copy of the complete library.

- [library/std/src/sys/](library/std/src/sys/) contains the KolibriOS-specific
  modules for startup arguments, memory, files, paths and time.
- [upstream.patch](upstream.patch) contains the small changes to existing Rust
  files that register or call those modules.
- [prepare.sh](prepare.sh) applies both to a fresh Rust source tree at commit
  `3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1` (nightly 2026-11-12). The
  build scripts check the compiler revision before preparing the sources.

The [Linux Cargo build](../ports/cross-std/), [shared Linux/Windows kit
builder](../ports/cross-std/kit/stage-sysroot.sh) and [native rustc
bootstrap](../ports/rustc-native/mvp/) all call this same script. Compiler and
LLVM changes live in `ports/rustc-native/`, not here. Application code should
use ordinary `std` wherever possible; the separately maintained
[`kolibrios-abi`](../crates/kolibrios-abi/) crate is for KolibriOS-only APIs
such as GUI and events.

The port does not implement all of Rust `std` yet. For example, directory
removal is nonrecursive and limited to the compiler's scratch volume;
ordinary desktop file APIs are not emulated where the OS does not support them.

## Platform name

On this target, `std::env::consts::OS` reports `"kolibrios"`. The target
does not claim the Unix or Windows family. The constant does not change
linker settings, filename suffixes, or how the SDK packages KEX files.

## Hostname resolution

`std::net::ToSocketAddrs` resolves hostnames to IPv4 addresses using the
system's `network.obj` and configured DNS server. Numeric addresses keep
the standard Rust parser, including IPv6 literals; IPv6 DNS lookup is
not implemented. Missing system resolver libraries return `Unsupported`.
An empty answer and a missing name both return `NotFound`. A temporary
resolver failure may reflect an unanswered query or a local DNS socket
failure, and is not reported as a definite timeout.

`TcpStream`, `TcpListener`, and `UdpSocket` remain unsupported. Address
resolution alone does not make desktop networking crates or Cargo work
on KolibriOS.

## Cooperative child processes

`std::process::Command::spawn`, `status`, and `Child::try_wait` support
multiple cooperating Rust KEX children concurrently. Use an absolute UTF-8
executable path. The current launch ABI has a 255-byte command-line limit
including its status prefix. A cooperating Rust child can inherit the
Rust process-local environment or receive overrides and a different
working directory. Startup carries these in a bounded 3 KiB IPC message
from the actual launcher, not in command-line arguments or a file. Stdin
is at EOF; inherited stdout and stderr go to the KolibriOS debug stream.

Request `Stdio::piped()` for stdout, stderr, or both. Each pipe provides
ordered bytes while the child is alive and uses a 16 KiB receive window.
`wait_with_output` drains both pipes without waiting for one to close
first. As on other platforms, a caller using `wait` directly must drain
large piped output or drop those handles; the child may be waiting for
space in a pipe. A missing exit report is an error, not status 0;
dropping a child handle does not stop the child. Piped stdin, file
redirection, reusing a pipe as another child's stdio, and killing a child
are unsupported.

Without launch context, `Command::output` uses the separate legacy 1 MiB
synchronous capture; don't mix that path with an unfinished `Child` or
retained output pipe. When a context transfer is needed it uses Child
pipes instead. Cooperative operations reserve the SDK's single process IPC
inbox. For live pipes the child must be built with the matching stdlib;
arbitrary KEX programs and legacy one-shot status senders do not implement
this contract. This is not yet a Cargo port.

KolibriOS also provides standard `std::thread::sleep`, rounded up to
the scheduler's centisecond ticks. This does not enable thread creation.

Canonical paths are obtained from actual directory entries for enumerable
mounts. Case-folded lookup is conservative: it also checks the filesystem's
lookup of the requested spelling. Unknown device aliases, unenumerated
short-name aliases, and symbolic-link traversal are not synthesized.

Relative writes and permission changes are supported inside the RAM
scratch volume. Rename and copy require a new destination; there is still
no atomic create-new or replacement guarantee.

The unstable standard `std::fs::rename_noreplace` uses the filesystem's
non-overwriting rename on the stock RAM scratch volume (`/tmp0/1`) only.
An occupied destination can return `AlreadyExists` without modifying either
file. This does not implement `File::create_new` or guarantee writes on other
volumes. The guest scratch test races two independently launched processes.
