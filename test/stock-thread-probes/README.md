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

## Disposable std integration tests

`bash test/stock-thread-probes/run-experimental.sh STOCK.ISO RESULTS [LOCAL-TOOLS]`
builds a separate test sysroot in a temporary directory. It does **not** change
the SDK, target header, or runtime used to build regular applications.

The probes cover ordinary spawn/join/detach with real TLS destructors; standard
Mutex, RwLock, Condvar, Once and parking plus 420 lifecycle checks; an explicit
foreign-slot sentinel (not the Newlib DLL); and cooperative, supervised main
return and exit from a worker with status sent from the launched task.
The supervised test also runs two writers through the launch task, checks
19,457 exact bytes on each pipe across credit replenishment, and checks that
dropping the stdout reader returns BrokenPipe without losing stderr.
A nested Command::output test uses an explicit launch context and a piped
outer launch, verifies the nested status and both streams over a full credit
window, and writes outer stdout and stderr while the nested child is live.
A missing nested executable must fail before a later launch succeeds.
The supervisor distinguishes a managed worker completing Rust cleanup,
explicit process exit from the application worker, and a controlled raw
task exit with no Rust completion. The last case must never publish success.
The tests do not force external tasks to terminate or recover other threads'
TLS after an abnormal exit.
The disposable target enables inline stack probes and disables the single-thread
assumption. The stacks begin at raw kernel allocation boundaries rather than
inside aligned System allocations. A worker exercises a 44 KiB frame; invalid
stack sizes are rejected before launch.
The experimental backend is not suitable for arbitrary applications: it has
no recovery guarantee after hitting a kernel guard page, no forced termination
of uncooperative tasks, no generic nested spawn or arbitrary stdio
guarantees, no mixed-runtime guarantee, and no SMP proof. The nested preview
uses one owned capture request at a time; it does not cancel timed-out children.
