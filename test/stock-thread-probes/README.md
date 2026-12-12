# Stock KolibriOS thread primitives (opt-in)

Run on Linux with the checkout's pinned Rust nightly and `rust-src` installed.
Use the same QEMU, FASM, mtools, ImageMagick, and Tesseract tools as the SDK's
cross-build guest verification. Supply the stock KolibriOS ISO (the main runtime
is not rebuilt) and a fresh output directory:

```sh
bash test/stock-thread-probes/run.sh /path/to/kolibri.iso results-thread
```

The optional third argument is the existing SDK local QEMU/tools fixture. As with
the cross-build verifier, the tests use an isolated scratch guest disk and capture
one board log and screen image per case. The tests do not alter the input ISO.

- **lazy-futex:** a delayed first initialization, injected creation failure,
  notification with no published handle, retry after a missed wake, and handle
  destruction after the workers have exited.
- **deadline:** pinned Rust Mutex/Condvar/Parker algorithms, monotonic deadlines,
  mismatched words, actual notification, and distinct predicates sharing a bucket.
- **rw-once:** actual pinned RwLock and Once algorithms, readers and writers
  sharing one bucket, single initialization and explicit poison recovery.

- **stack-registry:** a single reaper owns stack reclamation after the kernel
  task stops. Covers completion before publication, injected launch failure,
  bounded capacity, join, both detach orderings, and reuse without stale tickets.
- **command-relay:** a worker asks the root task to run a real context-v2
  `Command::output`. The child root forwards both streams from a bounded test
  queue, preserving bytes past the capture credit window; exit 37 is delivered
  only after the worker stops. A separate raw exit without status must fail.
  The forwarding is explicit fixture logic, not a new process or thread API.

These are raw, isolated guest threads using the unchanged SDK target. They do
not enable `std::thread`, change defaults, prove SMP, or test panic unwinding,
real handle exhaustion, fairness, native Cargo, or production teardown.
