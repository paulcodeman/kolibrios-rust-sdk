//! Cooperative child completion on stock KolibriOS.
//!
//! The kernel reports liveness, not an exit code. This API never infers
//! success from PID disappearance or from a file left by the child.

use crate::arch::global_asm;
use crate::collections::{BTreeMap, VecDeque};
use crate::ffi::CString;
use crate::io::{self, ErrorKind};
use crate::sync::atomic::{AtomicBool, Ordering};
use crate::sync::{Mutex, OnceLock, TryLockError};

#[path = "process_context.rs"]
pub(crate) mod context;

const MAGIC: u32 = 0x5354_534B;
const PREFIX: &[u8] = b"--status=";
const CAPTURE_PREFIX: &[u8] = b"--capture-status=";
const PIPE_PREFIX: &[u8] = b"--pipe-v1=";
const CONTEXT_PREFIX: &[u8] = b"--spawn-v2=";
const CONTEXT_REQUEST: u32 = u32::from_le_bytes(*b"KREQ");
const CONTEXT_ERROR: u32 = u32::from_le_bytes(*b"KCER");
const CONTEXT_DATA: u32 = u32::from_le_bytes(*b"KCTX");
const WIDE_SELECTOR: &str = "--sdk-argv-v3-test";
const WIDE_REQUEST: u32 = u32::from_le_bytes(*b"KARQ");
const WIDE_DATA: u32 = u32::from_le_bytes(*b"KARG");
const READY: u32 = u32::from_le_bytes(*b"KRDY");
const CREDIT: u32 = u32::from_le_bytes(*b"KCRD");
const WINDOW: usize = 16 * 1024;
const CREDIT_STEP: usize = WINDOW / 4;
const STDOUT: u32 = u32::from_le_bytes(*b"KOUT");
const STDERR: u32 = u32::from_le_bytes(*b"KERR");
const INCOMPLETE: u32 = u32::from_le_bytes(*b"KIOE");
const WORDS: usize = 1024;
const CHUNK: usize = 256;
const CAPACITY: usize = 1024 * 1024;
static IPC_GATE: Mutex<()> = Mutex::new(());
static CHILDREN: Mutex<BTreeMap<u32, WaitState>> = Mutex::new(BTreeMap::new());
static IPC_READY: AtomicBool = AtomicBool::new(false);
static TRANSMITTER: Mutex<Transmitter> = Mutex::new(Transmitter {
    remaining: [WINDOW; 2], closed: [false; 2], invalid: false,
});
static mut IPC: [u32; WORDS] = [0; WORDS];
struct Parent { pid: u32, capture: bool, pipes: u8 }

struct Transmitter {
    remaining: [usize; 2],
    closed: [bool; 2],
    invalid: bool,
}
static COMPLETE_TO: OnceLock<Parent> = OnceLock::new();
static STREAM_FAILED: AtomicBool = AtomicBool::new(false);
// Native C tool glue is inactive while the entry stub runs constructors or
// startup is negotiating process context. Set only immediately around C main.
static NATIVE_C_READY: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_native_c_ready(ready: bool) {
    NATIVE_C_READY.store(ready, Ordering::Release);
}

// False means the caller should use its original raw BOARD path. If an
// owned stream fails, never replay the already transmitted prefix to BOARD.
#[unsafe(no_mangle)]
unsafe extern "C" fn __rust_kos_llvm_error_write(buf: *const u8, len: usize) -> bool {
    if !NATIVE_C_READY.load(Ordering::Acquire)
        || !COMPLETE_TO.get().is_some_and(|p| p.capture || p.pipes & 2 != 0)
    {
        return false;
    }
    if len == 0 || buf.is_null() || len > isize::MAX as usize {
        return true;
    }
    // C owns the immutable buffer until this synchronous write returns.
    let mut bytes = unsafe { crate::slice::from_raw_parts(buf, len) };
    while !bytes.is_empty() {
        match write_stream(true, bytes) {
            Ok(n) if n != 0 => bytes = &bytes[n..],
            _ => break,
        }
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn __rust_kos_llvm_report_exit(code: i32) {
    if NATIVE_C_READY.swap(false, Ordering::AcqRel) {
        report_exit(code);
    }
}


// Preserve callee-saved x86 registers around the kernel interrupt.
global_asm!(
    ".global __rust_kos_process_call",
    "__rust_kos_process_call:",
    "push ebx",
    "push esi",
    "mov eax, [esp + 12]",
    "mov ebx, [esp + 16]",
    "mov ecx, [esp + 20]",
    "mov edx, [esp + 24]",
    "mov esi, [esp + 28]",
    "int 0x40",
    "pop esi",
    "pop ebx",
    "ret",
);

unsafe extern "C" {
    fn __rust_kos_process_call(a: u32, b: u32, c: u32, d: u32, s: u32) -> u32;
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message)
}

pub(crate) enum StartupArgs<'a> {
    Loader(&'a [u8]),
    Wide(Vec<Vec<u8>>),
}

pub(crate) fn take_parent(raw: &[u8]) -> io::Result<StartupArgs<'_>> {
    let (rest, capture, handshake, context) = if let Some(rest) = raw.strip_prefix(CONTEXT_PREFIX) {
        (rest, false, true, true)
    } else if let Some(rest) = raw.strip_prefix(PIPE_PREFIX) {
        (rest, false, true, false)
    } else if let Some(rest) = raw.strip_prefix(CAPTURE_PREFIX) {
        (rest, true, false, false)
    } else if let Some(rest) = raw.strip_prefix(PREFIX) {
        (rest, false, false, false)
    } else {
        return Ok(StartupArgs::Loader(raw));
    };
    let (pid, args) = rest.split_at_checked(8).ok_or_else(|| invalid("invalid status parent"))?;
    if !pid.iter().all(u8::is_ascii_hexdigit) {
        return Err(invalid("invalid status parent"));
    }
    let pid = crate::str::from_utf8(pid)
        .ok()
        .and_then(|p| u32::from_str_radix(p, 16).ok())
        .filter(|&p| p != 0)
        .ok_or_else(|| invalid("invalid status parent"))?;
    let (pipes, args) = if handshake {
        let [b',', mask @ b'0'..=b'3', tail @ ..] = args else {
            return Err(invalid("invalid child pipe mask"));
        };
        if !context && *mask == b'0' {
            return Err(invalid("invalid child pipe mask"));
        }
        (mask - b'0', tail)
    } else {
        (0, args)
    };
    let args = if args.is_empty() {
        args
    } else {
        args.strip_prefix(b" ").ok_or_else(|| invalid("invalid status parent separator"))?
    };
    let wide = context && args == WIDE_SELECTOR.as_bytes();
    let mut startup = StartupArgs::Loader(args);
    let _ = COMPLETE_TO.set(Parent { pid, capture, pipes });
    if handshake {
        {
            let _guard = lock_inbox()?;
            init_inbox()?;
        }
        let received = if context {
            receive_context(pid, pipes, wide).and_then(|bytes| {
                if wide {
                    startup = StartupArgs::Wide(context::install_wide(&bytes)?);
                    Ok(())
                } else {
                    context::install(&bytes)
                }
            })
        } else {
            Ok(())
        };
        if let Err(error) = received {
            let mut packet = [0; 8];
            packet[..4].copy_from_slice(&CONTEXT_ERROR.to_le_bytes());
            packet[4..].copy_from_slice(&context::report_kind(error.kind()).to_le_bytes());
            let _ = send_packet(pid, &packet);
            return Err(error);
        }
        let mut ready = [0; 8];
        ready[..4].copy_from_slice(&READY.to_le_bytes());
        ready[4..].copy_from_slice(&u32::from(pipes).to_le_bytes());
        send_packet(pid, &ready)?;
    }
    Ok(startup)
}

fn receive_context(parent: u32, pipes: u8, wide: bool) -> io::Result<Vec<u8>> {
    let mut request = [0; 8];
    request[..4].copy_from_slice(&(if wide { WIDE_REQUEST } else { CONTEXT_REQUEST }).to_le_bytes());
    request[4..].copy_from_slice(&u32::from(pipes).to_le_bytes());
    send_packet(parent, &request)?;
    let mut config = None;
    for _ in 0..3000 {
        {
            let _locked = lock_inbox()?;
            let mut words = [0u32; WORDS];
            let bound = unsafe { receive(inbox(), &mut words) };
            visit_packets(&words, bound, |sender, packet| {
                if sender != parent {
                    return Ok(());
                }
                let [tag, size, payload @ ..] = packet else {
                    return Err(invalid("invalid KolibriOS launch context frame"));
                };
                let size = *size as usize;
                if *tag != (if wide { WIDE_DATA } else { CONTEXT_DATA }) || config.is_some() || size > context::MAX || size.div_ceil(4) != payload.len() {
                    return Err(invalid("invalid KolibriOS launch context frame"));
                }
                let mut bytes = payload.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>();
                bytes.truncate(size);
                config = Some(bytes);
                Ok(())
            })?;
        }
        if let Some(bytes) = config {
            return Ok(bytes);
        }
        if finished(parent) {
            break;
        }
        sleep_tick();
    }
    Err(io::Error::new(ErrorKind::TimedOut, "child did not receive launch context"))
}

fn send_context(child: u32, bytes: &[u8], wide: bool) -> io::Result<()> {
    let mut packet = Vec::with_capacity(8 + bytes.len().next_multiple_of(4));
    packet.extend_from_slice(&(if wide { WIDE_DATA } else { CONTEXT_DATA }).to_le_bytes());
    packet.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    packet.extend_from_slice(bytes);
    packet.resize(8 + bytes.len().next_multiple_of(4), 0);
    send_packet(child, &packet)
}

fn send_packet(parent: u32, packet: &[u8]) -> io::Result<()> {
    for _ in 0..200 {
        // SAFETY: the kernel copies the buffer synchronously.
        let result = unsafe {
            __rust_kos_process_call(60, 2, parent, packet.as_ptr() as u32, packet.len() as u32)
        };
        match result {
            0 => return Ok(()),
            // Receiver is reading or its buffer is full. Both can clear.
            2 | 3 => unsafe { __rust_kos_process_call(5, 1, 0, 0, 0) },
            _ => return Err(io::Error::other("process capture receiver unavailable")),
        };
    }
    Err(io::Error::new(ErrorKind::TimedOut, "process capture receiver did not drain"))
}

pub(crate) fn report_exit(code: i32) {
    if let Some(parent) = COMPLETE_TO.get() {
        let marker = if STREAM_FAILED.load(Ordering::Relaxed) { INCOMPLETE } else { MAGIC };
        let mut packet = [0; 8];
        packet[..4].copy_from_slice(&marker.to_le_bytes());
        packet[4..].copy_from_slice(&code.to_le_bytes());
        let _ = send_packet(parent.pid, &packet);
    }
}

pub(crate) fn write_stream(stderr: bool, bytes: &[u8]) -> io::Result<usize> {
    let channel = usize::from(stderr);
    let Some(parent) = COMPLETE_TO.get().filter(|p| p.capture || p.pipes & (1 << channel) != 0) else {
        for &byte in bytes {
            unsafe { crate::sys::kolibrios::__rust_kos_debug(byte) };
        }
        return Ok(bytes.len());
    };
    if bytes.is_empty() {
        return Ok(0);
    }
    let marker = if stderr { STDERR } else { STDOUT };
    let n = bytes.len().min(CHUNK);
    let n = if parent.pipes != 0 { reserve(parent, channel, n)? } else { n };
    let mut packet = [0; CHUNK + 8];
    packet[..4].copy_from_slice(&marker.to_le_bytes());
    packet[4..8].copy_from_slice(&(n as u32).to_le_bytes());
    packet[8..8+n].copy_from_slice(&bytes[..n]);
    send_packet(parent.pid, &packet[..8 + n.next_multiple_of(4)]).map_err(|error| {
        STREAM_FAILED.store(true, Ordering::Relaxed);
        error
    })?;
    Ok(n)
}

/// Output of an opt-in cooperating KEX.
pub struct CapturedOutput {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Run a KEX that understands the reserved `--status=PID` launch prefix.
///
/// The payload is the program's native command line. The one IPC receive
/// buffer is reserved for this SDK operation; applications that manage their
/// own receive buffer must not use this API. This is not a general wait API,
/// does not capture standard streams, and does not kill a timed-out child.
pub fn run_status_kex(program: &str, payload: &str) -> io::Result<i32> {
    run(program, payload, false, |_, _| Ok(()))
}

/// Run a KEX using this SDK's cooperative startup. Stdin is closed, stdout
/// and stderr are independent byte streams, and combined output is limited
/// to 1 MiB. A lost report or incomplete stream is never returned as success.
/// This is not a general process API for arbitrary KEX binaries.
pub fn run_capture_kex(program: &str, payload: &str) -> io::Result<CapturedOutput> {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = stream_kex(program, payload, |stream, bytes| {
        if stdout.len() + stderr.len() + bytes.len() > CAPACITY {
            return Err(io::Error::other("child output exceeds capture limit"));
        }
        let dest = match stream {
            CapturedStream::Stdout => &mut stdout,
            CapturedStream::Stderr => &mut stderr,
        };
        dest.extend_from_slice(bytes);
        Ok(())
    })?;
    Ok(CapturedOutput { code, stdout, stderr })
}

/// Private fixture only. Caller controls both installed executable images.
pub fn run_wide_fixture(program: &str, args: &[&str], env: BTreeMap<crate::ffi::OsString, crate::ffi::OsString>) -> io::Result<CapturedOutput> {
    let ctx = context::encode(None, env)?.unwrap_or_default();
    let frame = context::encode_wide(&ctx, args)?;
    run_raw_wide_fixture(program, &frame)
}

/// Private negative-test shim, never used by Command.
pub fn run_raw_wide_fixture(program: &str, frame: &[u8]) -> io::Result<CapturedOutput> {
    let mut handle = WaitHandle::start_inner(program, WIDE_SELECTOR, 3, Some(frame), true)?;
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let out = ChildPipe::new(handle.id(), 0);
    let err = ChildPipe::new(handle.id(), 1);
    pump_pipes(&out, &err, |stream, bytes, _| {
        if stdout.len() + stderr.len() + bytes.len() > CAPACITY {
            return Err(io::Error::other("child output exceeds capture limit"));
        }
        let dest = match stream {
            CapturedStream::Stdout => &mut stdout,
            CapturedStream::Stderr => &mut stderr,
        };
        dest.extend_from_slice(bytes);
        Ok(())
    })?;
    let code = loop {
        if let Some(code) = handle.try_wait()? {
            break code;
        }
        sleep_tick();
    };
    Ok(CapturedOutput { code, stdout, stderr })
}

/// The channel that produced a chunk of cooperative KEX output.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapturedStream {
    Stdout,
    Stderr,
}

/// Visit bounded byte chunks while a cooperating child is running.
///
/// No output is accumulated here. Callback chunks are borrowed only during
/// the call and preserve per-stream order, not application write boundaries.
/// Stdin is closed. The return value is the child's verified numeric status.
/// A failed callback stops receipt but does not kill the child. Keep callbacks
/// short to avoid filling its mailbox; attempts to start another SDK capture
/// from the same process while this inbox is in use return `WouldBlock`.
pub fn stream_kex(
    program: &str,
    payload: &str,
    visit: impl FnMut(CapturedStream, &[u8]) -> io::Result<()>,
) -> io::Result<i32> {
    run(program, payload, true, visit)
}

fn lock_inbox() -> io::Result<crate::sync::MutexGuard<'static, ()>> {
    IPC_GATE.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => io::Error::new(ErrorKind::WouldBlock, "process IPC inbox already in use"),
        TryLockError::Poisoned(_) => io::Error::other("process IPC lock poisoned"),
    })
}

fn inbox() -> *mut u32 {
    crate::ptr::addr_of_mut!(IPC).cast::<u32>()
}

fn init_inbox() -> io::Result<()> {
    if IPC_READY.load(Ordering::Relaxed) {
        return Ok(());
    }
    let ptr = inbox();
    // SAFETY: the caller holds IPC_GATE; initialization is complete before publishing readiness.
    unsafe {
        ptr.write_volatile(1);
        ptr.add(1).write_volatile(8);
        ptr.write_volatile(0);
        if __rust_kos_process_call(60, 1, ptr as u32, (WORDS * 4) as u32, 0) != 0 {
            return Err(io::Error::other("could not register process status inbox"));
        }
    }
    IPC_READY.store(true, Ordering::Relaxed);
    Ok(())
}

pub(crate) fn own_pid() -> io::Result<u32> {
    let mut info = [0u8; 1024];
    // SAFETY: function 9 receives a full process-info output buffer.
    if unsafe { __rust_kos_process_call(9, info.as_mut_ptr() as u32, u32::MAX, 0, 0) } == u32::MAX {
        return Err(io::Error::other("could not query the parent PID"));
    }
    let pid = u32::from_le_bytes(info[30..34].try_into().unwrap());
    if pid == 0 { Err(io::Error::other("received zero parent PID")) } else { Ok(pid) }
}

fn launch(program: &str, payload: &str, option: &str, pipes: u8, context: bool) -> io::Result<u32> {
    if !program.starts_with('/') || program.bytes().any(|b| b < 32 || b == 127) {
        return Err(invalid("expected an absolute KEX path"));
    }
    let executable = CString::new(program)?;
    let parent = own_pid()?;
    let params = if context {
        CString::new(format!("--spawn-v2={parent:08X},{pipes} {payload}"))?
    } else if pipes != 0 {
        CString::new(format!("--pipe-v1={parent:08X},{pipes} {payload}"))?
    } else {
        CString::new(format!("{option}={parent:08X} {payload}"))?
    };
    if params.as_bytes().len() > 255 {
        return Err(io::Error::new(ErrorKind::ArgumentListTooLong, "child parameter exceeds the loader limit"));
    }
    // Function 80/7 copies the given UTF-8 executable path and parameters.
    let launch = [7u32, 0, params.as_ptr() as u32, 0, 0, 3, executable.as_ptr() as u32];
    let child = unsafe { __rust_kos_process_call(80, launch.as_ptr() as u32, 0, 0, 0) };
    let result = child as i32;
    if result <= 0 {
        // Function 80/7 returns negative filesystem error codes on launch failure.
        let kind = if result == -5 { ErrorKind::NotFound } else { ErrorKind::Other };
        return Err(io::Error::new(kind, format!("child start failed ({result})")));
    }
    Ok(child)
}

fn finished(child: u32) -> bool {
    unsafe { __rust_kos_process_call(18, 21, child, 0, 0) == 0 }
}

pub(crate) fn sleep_tick() {
    sleep_ticks(1);
}

pub(crate) fn sleep_ticks(ticks: u32) {
    unsafe { __rust_kos_process_call(5, ticks, 0, 0, 0); }
}

fn missing_status() -> io::Error {
    io::Error::other("child exited without an unambiguous status report")
}

fn run(
    program: &str,
    payload: &str,
    capture: bool,
    mut visit: impl FnMut(CapturedStream, &[u8]) -> io::Result<()>,
) -> io::Result<i32> {
    let _locked = lock_inbox()?;
    if !CHILDREN.lock().unwrap().is_empty() {
        return Err(io::Error::new(ErrorKind::WouldBlock, "standalone capture conflicts with a live child handle"));
    }
    init_inbox()?;
    let child = launch(program, payload, if capture { "--capture-status" } else { "--status" }, 0, false)?;
    let mut state = State::default();
    let mut words = [0u32; WORDS];
    for _ in 0..12000 {
        let exited = finished(child);
        // Keep the mailbox available to legacy status-only senders,
        // which may report once without retrying a locked receiver.
        if exited || capture {
            let bound = unsafe { receive(inbox(), &mut words) };
            visit_packets(&words, bound, |sender, packet| {
                receive_credit(sender, packet);
                Ok(())
            })?;
            state.collect(&words, bound, child, capture, &mut visit)?;
        }
        if exited {
            return state.code.ok_or_else(missing_status);
        }
        sleep_tick();
    }
    Err(io::Error::new(ErrorKind::TimedOut, "child did not exit within 120 seconds"))
}

fn receive_credit(sender: u32, packet: &[u32]) {
    let Some(parent) = COMPLETE_TO.get().filter(|p| p.pid == sender && p.pipes != 0) else {
        return;
    };
    let mut tx = TRANSMITTER.lock().unwrap();
    match packet {
        [CREDIT, channel @ 0..=1, n] if parent.pipes & (1 << channel) != 0 => {
            let ch = *channel as usize;
            if *n == 0 {
                tx.closed[ch] = true;
            } else if !tx.closed[ch] {
                let total = tx.remaining[ch].saturating_add(*n as usize);
                if total > WINDOW {
                    tx.invalid = true;
                } else {
                    tx.remaining[ch] = total;
                }
            }
        }
        _ => tx.invalid = true,
    }
}

fn reserve(parent: &Parent, channel: usize, n: usize) -> io::Result<usize> {
    loop {
        {
            let mut tx = TRANSMITTER.lock().unwrap();
            if tx.invalid {
                STREAM_FAILED.store(true, Ordering::Relaxed);
                return Err(io::Error::other("invalid child pipe credit"));
            }
            if tx.closed[channel] {
                return Err(ErrorKind::BrokenPipe.into());
            }
            let n = n.min(tx.remaining[channel]);
            if n != 0 {
                tx.remaining[channel] -= n;
                return Ok(n);
            }
        }
        if finished(parent.pid) {
            return Err(ErrorKind::BrokenPipe.into());
        }
        let _locked = lock_inbox()?;
        dispatch();
        drop(_locked);
        sleep_tick();
    }
}

#[derive(Default)]
struct PipeState {
    queue: VecDeque<u8>,
    reclaimed: usize,
}

struct WaitState {
    pipes: [Option<PipeState>; 2],
    requested: u8,
    wide: bool,
    context_pending: bool,
    context_requested: bool,
    context_error: Option<ErrorKind>,
    ready: bool,
    code: Option<i32>,
    invalid: bool,
    waited: bool,
    has_handle: bool,
}

impl WaitState {
    fn collect(&mut self, packet: &[u32]) {
        if self.code.is_some() {
            self.invalid = true;
            return;
        }
        match packet {
            [tag @ (CONTEXT_REQUEST | WIDE_REQUEST), mask] if (*tag == WIDE_REQUEST) == self.wide && self.context_pending && !self.context_requested
                && *mask == u32::from(self.requested) =>
            {
                self.context_requested = true;
            }
            [CONTEXT_ERROR, code] if !self.ready && self.context_requested => {
                self.context_error = context::read_kind(*code);
                self.invalid = true;
            }
            [READY, mask] if !self.ready && !self.context_pending
                && *mask == u32::from(self.requested) =>
            {
                self.ready = true;
            }
            [MAGIC, code] if self.ready => self.code = Some(*code as i32),
            [stream @ (STDOUT | STDERR), n, payload @ ..] if self.ready => {
                let channel = usize::from(*stream == STDERR);
                let n = *n as usize;
                if self.requested & (1 << channel) == 0 || n == 0 || n > CHUNK
                    || n.div_ceil(4) != payload.len()
                {
                    self.invalid = true;
                    return;
                }
                let Some(pipe) = &mut self.pipes[channel] else { return };
                if pipe.queue.len() + pipe.reclaimed + n > WINDOW {
                    self.invalid = true;
                    return;
                }
                let mut left = n;
                for word in payload {
                    let take = left.min(4);
                    pipe.queue.extend(&word.to_le_bytes()[..take]);
                    left -= take;
                }
            }
            _ => self.invalid = true,
        }
    }

    fn removable(&self) -> bool {
        (!self.has_handle || self.waited) && self.pipes.iter().all(Option::is_none)
    }
}

// Caller owns IPC_GATE. Always route controls from our parent as well as output
// and status from children so a pipeline stage can itself run subprocesses.
fn dispatch() {
    let mut words = [0u32; WORDS];
    let bound = unsafe { receive(inbox(), &mut words) };
    let mut children = CHILDREN.lock().unwrap();
    if visit_packets(&words, bound, |sender, packet| {
        if let Some(child) = children.get_mut(&sender) {
            child.collect(packet);
        } else {
            receive_credit(sender, packet);
        }
        Ok(())
    }).is_err() {
        for child in children.values_mut() {
            child.invalid = true;
        }
        TRANSMITTER.lock().unwrap().invalid = true;
    }
}

pub(crate) struct WaitHandle {
    pid: u32,
    result: Option<Result<i32, ()>>,
}

impl WaitHandle {
    pub(crate) fn start(program: &str, payload: &str, pipes: u8, context: Option<&[u8]>) -> io::Result<Self> {
        Self::start_inner(program, payload, pipes, context, false)
    }

    fn start_inner(program: &str, payload: &str, pipes: u8, context: Option<&[u8]>, wide: bool) -> io::Result<Self> {
        let pid = {
            let _locked = lock_inbox()?;
            init_inbox()?;
            let pid = launch(program, payload, "--status", pipes, context.is_some())?;
            let mut children = CHILDREN.lock().unwrap();
            if children.contains_key(&pid) {
                return Err(io::Error::other("process ID reused before previous child was reaped"));
            }
            children.insert(pid, WaitState {
                pipes: crate::array::from_fn(|ch| (pipes & (1 << ch) != 0).then(PipeState::default)),
                requested: pipes,
                wide,
                context_pending: context.is_some(),
                context_requested: false,
                context_error: None,
                ready: pipes == 0 && context.is_none(),
                code: None,
                invalid: false,
                waited: false,
                has_handle: true,
            });
            pid
        };
        if (pipes != 0 || context.is_some()) && let Err(error) = Self::await_pipes(pid, context, wide) {
            CHILDREN.lock().unwrap().remove(&pid);
            // Do not retain orphaned output buffers after a failed handshake.
            return Err(error);
        }
        Ok(Self { pid, result: None })
    }

    fn await_pipes(pid: u32, mut context: Option<&[u8]>, wide: bool) -> io::Result<()> {
        // The child's receiver must exist before we hand out a pipe
        // that the caller can immediately drop.
        for _ in 0..3000 {
            {
                let _locked = lock_inbox()?;
                let exited = finished(pid);
                dispatch();
                let children = CHILDREN.lock().unwrap();
                let state = &children[&pid];
                if state.ready && !state.invalid {
                    return Ok(());
                }
                if let Some(kind) = state.context_error {
                    return Err(io::Error::new(kind, "child rejected KolibriOS launch context"));
                }
                if exited || state.invalid {
                    return Err(io::Error::other("child failed to initialize its launch context or pipes"));
                }
            }
            if context.is_some() {
                let send = {
                    let mut children = CHILDREN.lock().unwrap();
                    let state = children.get_mut(&pid).unwrap();
                    if state.context_requested {
                        state.context_pending = false;
                        context.take()
                    } else {
                        None
                    }
                };
                if let Some(bytes) = send {
                    send_context(pid, bytes, wide)?;
                }
            }
            sleep_tick();
        }
        Err(io::Error::new(ErrorKind::TimedOut, "child did not initialize cooperative pipes"))
    }

    pub(crate) fn id(&self) -> u32 { self.pid }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<i32>> {
        if let Some(result) = self.result {
            return result.map(Some).map_err(|()| missing_status());
        }
        let _locked = lock_inbox()?;
        let exited = finished(self.pid);
        dispatch();
        if !exited {
            return Ok(None);
        }
        let mut children = CHILDREN.lock().unwrap();
        let state = children.get_mut(&self.pid).unwrap();
        let result = state.code.filter(|_| !state.invalid).ok_or(());
        state.waited = true;
        if state.removable() {
            children.remove(&self.pid);
        }
        self.result = Some(result);
        result.map(Some).map_err(|()| missing_status())
    }
}

impl Drop for WaitHandle {
    fn drop(&mut self) {
        if self.result.is_none() {
            let mut children = CHILDREN.lock().unwrap();
            let state = children.get_mut(&self.pid).unwrap();
            state.has_handle = false;
            if state.removable() || !state.ready {
                children.remove(&self.pid);
            }
        }
    }
}

#[derive(Debug)]
pub struct ChildPipe {
    pid: u32,
    channel: usize,
}

/// Read both pipes of an already launched cooperative KEX without blocking on
/// either pipe individually. Per-channel bytes are delivered in order. An EOF
/// event has an empty buffer and is delivered once per pipe; ordinary callbacks
/// borrow a nonempty buffer until they return. A callback error closes both
/// held pipes without killing the child.
pub fn read_pipes(
    stdout: crate::process::ChildStdout,
    stderr: crate::process::ChildStderr,
    visit: impl FnMut(CapturedStream, &[u8], bool) -> io::Result<()>,
) -> io::Result<()> {
    use crate::sys::AsInner;
    pump_pipes(stdout.as_inner(), stderr.as_inner(), visit)
}

pub(crate) fn pump_pipes(
    stdout: &ChildPipe,
    stderr: &ChildPipe,
    mut visit: impl FnMut(CapturedStream, &[u8], bool) -> io::Result<()>,
) -> io::Result<()> {
    let pipes = [(stdout, CapturedStream::Stdout), (stderr, CapturedStream::Stderr)];
    let mut eof = [false; 2];
    let mut buf = [0; 4096];
    while !eof.iter().all(|&end| end) {
        let mut progress = false;
        for ((pipe, stream), end) in pipes.into_iter().zip(&mut eof) {
            if !*end && let Some(n) = pipe.poll_read(&mut buf)? {
                *end = n == 0;
                visit(stream, &buf[..n], *end)?;
                progress = true;
            }
        }
        if !progress {
            sleep_tick();
        }
    }
    Ok(())
}

fn credit(pid: u32, channel: usize, amount: usize) -> io::Result<()> {
    let mut packet = [0; 12];
    packet[..4].copy_from_slice(&CREDIT.to_le_bytes());
    packet[4..8].copy_from_slice(&(channel as u32).to_le_bytes());
    packet[8..].copy_from_slice(&(amount as u32).to_le_bytes());
    match send_packet(pid, &packet) {
        Err(_) if finished(pid) => Ok(()),
        result => result,
    }
}

impl ChildPipe {
    pub(crate) fn new(pid: u32, channel: usize) -> Self {
        Self { pid, channel }
    }

    // None is still live but empty; Some(0) is EOF.
    pub(crate) fn poll_read(&self, out: &mut [u8]) -> io::Result<Option<usize>> {
        if out.is_empty() {
            return Ok(Some(0));
        }
        let (exited, n, amount) = {
            let _locked = lock_inbox()?;
            let exited = finished(self.pid);
            dispatch();
            let mut children = CHILDREN.lock().unwrap();
            let state = children.get_mut(&self.pid).unwrap();
            let exited = exited || state.waited;
            if state.invalid {
                return Err(io::Error::other("invalid child pipe output"));
            }
            let pipe = state.pipes[self.channel].as_mut().unwrap();
            let n = out.len().min(pipe.queue.len());
            for (dst, byte) in out[..n].iter_mut().zip(pipe.queue.drain(..n)) {
                *dst = byte;
            }
            pipe.reclaimed += n;
            if n == 0 && exited && state.code.is_none() {
                return Err(missing_status());
            }
            let amount = if !exited && pipe.reclaimed >= CREDIT_STEP {
                crate::mem::take(&mut pipe.reclaimed)
            } else {
                0
            };
            (exited, n, amount)
        };
        if amount > 0 {
            credit(self.pid, self.channel, amount)?;
        }
        if n == 0 && !exited { Ok(None) } else { Ok(Some(n)) }
    }

    pub fn read(&self, out: &mut [u8]) -> io::Result<usize> {
        loop {
            if let Some(n) = self.poll_read(out)? {
                return Ok(n);
            }
            sleep_tick();
        }
    }

    pub fn read_buf(&self, mut out: io::BorrowedCursor<'_, u8>) -> io::Result<()> {
        let mut bytes = [0; 1024];
        let limit = out.capacity().min(bytes.len());
        let n = self.read(&mut bytes[..limit])?;
        out.append(&bytes[..n]);
        Ok(())
    }

    pub fn read_vectored(&self, bufs: &mut [io::IoSliceMut<'_>]) -> io::Result<usize> {
        match bufs.iter_mut().find(|buf| !buf.is_empty()) {
            Some(buf) => self.read(buf),
            None => Ok(0),
        }
    }

    pub fn is_read_vectored(&self) -> bool { false }

    pub fn read_to_end(&self, out: &mut Vec<u8>) -> io::Result<usize> {
        let start = out.len();
        let mut bytes = [0; 4096];
        loop {
            let n = self.read(&mut bytes)?;
            if n == 0 {
                return Ok(out.len() - start);
            }
            out.extend_from_slice(&bytes[..n]);
        }
    }

    pub fn write(&self, _: &[u8]) -> io::Result<usize> { Err(io::Error::UNSUPPORTED_PLATFORM) }
    pub fn write_vectored(&self, _: &[io::IoSlice<'_>]) -> io::Result<usize> {
        Err(io::Error::UNSUPPORTED_PLATFORM)
    }
    pub fn is_write_vectored(&self) -> bool { false }
}

impl Drop for ChildPipe {
    fn drop(&mut self) {
        let waited = {
            let mut children = CHILDREN.lock().unwrap();
            let state = children.get_mut(&self.pid).unwrap();
            state.pipes[self.channel] = None;
            let waited = state.waited;
            if state.removable() {
                children.remove(&self.pid);
            }
            waited
        };
        if !waited && !finished(self.pid) {
            let _ = credit(self.pid, self.channel, 0);
        }
    }
}

// SAFETY: `ptr` points to the registered IPC buffer exclusively used by
// this receiver. Lock the kernel writer only for the snapshot, never while
// parsing, allocating, or visiting a payload.
unsafe fn receive(ptr: *mut u32, words: &mut [u32; WORDS]) -> u32 {
    unsafe {
        ptr.write_volatile(1);
        let bound = ptr.add(1).read_volatile();
        if (8..=(WORDS * 4) as u32).contains(&bound) && bound.is_multiple_of(4) {
            for (i, dst) in words.iter_mut().take((bound / 4) as usize).skip(2).enumerate() {
                *dst = ptr.add(i + 2).read_volatile();
            }
        }
        ptr.add(1).write_volatile(8);
        ptr.write_volatile(0);
        bound
    }
}

#[derive(Default)]
struct State {
    code: Option<i32>,
}

impl State {
    fn collect(
        &mut self,
        words: &[u32; WORDS],
        bound: u32,
        child: u32,
        capture: bool,
        visit: &mut impl FnMut(CapturedStream, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        let malformed = || io::Error::other("invalid child IPC frame");
        visit_packets(words, bound, |sender, packet| {
            if sender == child {
                let len = packet.len() * 4;
                if len < 8 || self.code.is_some() {
                    return Err(malformed());
                }
                let marker = packet[0];
                let value = packet[1];
                match marker {
                    MAGIC if len == 8 => self.code = Some(value as i32),
                    INCOMPLETE if len == 8 => return Err(io::Error::other("child output was incomplete")),
                    STDOUT | STDERR if capture => {
                        let n = value as usize;
                        if n == 0 || n > CHUNK || len != 8 + n.next_multiple_of(4) {
                            return Err(malformed());
                        }
                        let stream = if marker == STDERR {
                            CapturedStream::Stderr
                        } else {
                            CapturedStream::Stdout
                        };
                        let mut bytes = [0u8; CHUNK];
                        for (dst, word) in bytes[..n].chunks_mut(4)
                            .zip(&packet[2..])
                        {
                            dst.copy_from_slice(&word.to_le_bytes()[..dst.len()]);
                        }
                        visit(stream, &bytes[..n])?;
                    }
                    _ => return Err(malformed()),
                }
            }
            Ok(())
        })
    }
}

fn visit_packets(
    words: &[u32; WORDS],
    bound: u32,
    mut visit: impl FnMut(u32, &[u32]) -> io::Result<()>,
) -> io::Result<()> {
    let malformed = || io::Error::other("invalid child IPC frame");
    if !(8..=(WORDS * 4) as u32).contains(&bound) || !bound.is_multiple_of(4) {
        return Err(malformed());
    }
    let end = (bound / 4) as usize;
    let mut pos = 2;
    while pos < end {
        let [sender, len, ..] = &words[pos..end] else { return Err(malformed()) };
        let len = *len as usize;
        if !len.is_multiple_of(4) || len / 4 > end - pos - 2 {
            return Err(malformed());
        }
        let next = pos + 2 + len / 4;
        visit(*sender, &words[pos + 2..next])?;
        pos = next;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_duplicate_or_malformed_status() {
        let mut words = [0; WORDS];
        let mut state = State::default();
        state.collect(&words, 8, 42, true, &mut |_, _| Ok(())).unwrap();
        assert_eq!(state.code, None);
        words[2..6].copy_from_slice(&[42, 8, MAGIC, 7]);
        state.collect(&words, 24, 42, true, &mut |_, _| Ok(())).unwrap();
        assert_eq!(state.code, Some(7));
        assert!(state.collect(&words, 24, 42, true, &mut |_, _| Ok(())).is_err());
        assert_eq!(State::default().collect(&words, 24, 99, true, &mut |_, _| Ok(())).unwrap(), ());
        words[3] = 12;
        assert!(State::default().collect(&words, 24, 42, true, &mut |_, _| Ok(())).is_err());
    }

    #[test]
    fn stdout_and_stderr_do_not_mix_or_keep_padding() {
        let mut words = [0; WORDS];
        words[2..7].copy_from_slice(&[42, 12, STDERR, 2, u32::from_le_bytes(*b"e!XX")]);
        words[7..12].copy_from_slice(&[42, 12, STDOUT, 1, u32::from_le_bytes(*b"oXXX")]);
        let mut state = State::default();
        let mut chunks = Vec::new();
        state.collect(&words, 48, 42, true, &mut |stream, bytes| {
            chunks.push((stream, bytes.to_vec()));
            Ok(())
        }).unwrap();
        assert_eq!(chunks, [
            (CapturedStream::Stderr, b"e!".to_vec()),
            (CapturedStream::Stdout, b"o".to_vec()),
        ]);
    }
}
