//! Cooperative child completion on stock KolibriOS.
//!
//! The kernel reports liveness, not an exit code. This API never infers
//! success from PID disappearance or from a file left by the child.

use crate::arch::global_asm;
use crate::ffi::CString;
use crate::io::{self, ErrorKind};
use crate::sync::atomic::{AtomicBool, Ordering};
use crate::sync::{Mutex, OnceLock};

const MAGIC: u32 = 0x5354_534B;
const PREFIX: &[u8] = b"--status=";
const CAPTURE_PREFIX: &[u8] = b"--capture-status=";
const STDOUT: u32 = u32::from_le_bytes(*b"KOUT");
const STDERR: u32 = u32::from_le_bytes(*b"KERR");
const INCOMPLETE: u32 = u32::from_le_bytes(*b"KIOE");
const WORDS: usize = 1024;
const CHUNK: usize = 256;
const CAPACITY: usize = 1024 * 1024;
static IPC_GATE: Mutex<()> = Mutex::new(());
static mut IPC: [u32; WORDS] = [0; WORDS];
struct Parent { pid: u32, capture: bool }
static COMPLETE_TO: OnceLock<Parent> = OnceLock::new();
static STREAM_FAILED: AtomicBool = AtomicBool::new(false);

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

pub(crate) fn take_parent(raw: &[u8]) -> io::Result<&[u8]> {
    let (rest, capture) = if let Some(rest) = raw.strip_prefix(CAPTURE_PREFIX) {
        (rest, true)
    } else if let Some(rest) = raw.strip_prefix(PREFIX) {
        (rest, false)
    } else {
        return Ok(raw);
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
    let args = if args.is_empty() {
        args
    } else {
        args.strip_prefix(b" ").ok_or_else(|| invalid("invalid status parent separator"))?
    };
    let _ = COMPLETE_TO.set(Parent { pid, capture });
    Ok(args)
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
    let Some(parent) = COMPLETE_TO.get().filter(|p| p.capture) else {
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
    Ok(run(program, payload, false)?.code)
}

/// Run a KEX using this SDK's cooperative startup. Stdin is closed, stdout
/// and stderr are independent byte streams, and combined output is limited
/// to 1 MiB. A lost report or incomplete stream is never returned as success.
/// This is not a general process API for arbitrary KEX binaries.
pub fn run_capture_kex(program: &str, payload: &str) -> io::Result<CapturedOutput> {
    run(program, payload, true)
}

fn run(program: &str, payload: &str, capture: bool) -> io::Result<CapturedOutput> {
    if !program.starts_with('/') || program.bytes().any(|b| b < 32 || b == 127) {
        return Err(invalid("expected an absolute KEX path"));
    }
    let executable = CString::new(program)?;
    let _locked = IPC_GATE.lock().map_err(|_| io::Error::other("process IPC lock poisoned"))?;
    let mut info = [0u8; 1024];
    let ptr = crate::ptr::addr_of_mut!(IPC).cast::<u32>();
    unsafe {
        if __rust_kos_process_call(9, info.as_mut_ptr() as u32, u32::MAX, 0, 0) == u32::MAX {
            return Err(io::Error::other("could not query the parent PID"));
        }
        let parent = u32::from_le_bytes(info[30..34].try_into().unwrap());
        if parent == 0 {
            return Err(io::Error::other("received zero parent PID"));
        }
        let option = if capture { "--capture-status" } else { "--status" };
        let params = CString::new(format!("{option}={parent:08X} {payload}"))?;
        if params.as_bytes().len() > 255 {
            return Err(invalid("child parameter exceeds the loader limit"));
        }
        ptr.write_volatile(1);
        ptr.add(1).write_volatile(8);
        ptr.write_volatile(0);
        if __rust_kos_process_call(60, 1, ptr as u32, (WORDS * 4) as u32, 0) != 0 {
            return Err(io::Error::other("could not register process status inbox"));
        }

        // Function 80/7 copies the given UTF-8 executable path and parameters.
        let launch = [7u32, 0, params.as_ptr() as u32, 0, 0, 3, executable.as_ptr() as u32];
        let child = __rust_kos_process_call(80, launch.as_ptr() as u32, 0, 0, 0);
        if (child as i32) <= 0 {
            return Err(io::Error::other(format!("child start failed ({})", child as i32)));
        }
        let mut state = State::default();
        for _ in 0..12000 {
            let finished = __rust_kos_process_call(18, 21, child, 0, 0) == 0;
            // Keep the mailbox available to legacy status-only senders,
            // which may report once without retrying a locked receiver.
            if !finished && !capture {
                __rust_kos_process_call(5, 1, 0, 0, 0);
                continue;
            }
            ptr.write_volatile(1);
            let bound = ptr.add(1).read_volatile();
            let mut words = [0u32; WORDS];
            if (8..=(WORDS * 4) as u32).contains(&bound) && bound.is_multiple_of(4) {
                for (i, dst) in words.iter_mut().take((bound / 4) as usize).skip(2).enumerate() {
                    *dst = ptr.add(i + 2).read_volatile();
                }
            }
            ptr.add(1).write_volatile(8);
            ptr.write_volatile(0);
            state.collect(&words, bound, child, capture)?;
            if finished {
                let code = state.code.ok_or_else(|| {
                    io::Error::other("child exited without an unambiguous status report")
                })?;
                return Ok(CapturedOutput { code, stdout: state.stdout, stderr: state.stderr });
            }
            __rust_kos_process_call(5, 1, 0, 0, 0);
        }
    }
    Err(io::Error::new(ErrorKind::TimedOut, "child did not exit within 120 seconds"))
}

#[derive(Default)]
struct State {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl State {
    fn collect(&mut self, words: &[u32; WORDS], bound: u32, child: u32, capture: bool) -> io::Result<()> {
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
            if *sender == child {
                if len < 8 || self.code.is_some() {
                    return Err(malformed());
                }
                let marker = words[pos + 2];
                let value = words[pos + 3];
                match marker {
                    MAGIC if len == 8 => self.code = Some(value as i32),
                    INCOMPLETE if len == 8 => return Err(io::Error::other("child output was incomplete")),
                    STDOUT | STDERR if capture => {
                        let n = value as usize;
                        if n == 0 || n > CHUNK || len != 8 + n.next_multiple_of(4) {
                            return Err(malformed());
                        }
                        if self.stdout.len() + self.stderr.len() + n > CAPACITY {
                            return Err(io::Error::other("child output exceeds capture limit"));
                        }
                        let dst = if marker == STDERR { &mut self.stderr } else { &mut self.stdout };
                        let mut remaining = n;
                        for word in &words[pos + 4..pos + 2 + len / 4] {
                            let count = remaining.min(4);
                            dst.extend_from_slice(&word.to_le_bytes()[..count]);
                            remaining -= count;
                        }
                    }
                    _ => return Err(malformed()),
                }
            }
            pos += 2 + len / 4;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_duplicate_or_malformed_status() {
        let mut words = [0; WORDS];
        let mut state = State::default();
        state.collect(&words, 8, 42, true).unwrap();
        assert_eq!(state.code, None);
        words[2..6].copy_from_slice(&[42, 8, MAGIC, 7]);
        state.collect(&words, 24, 42, true).unwrap();
        assert_eq!(state.code, Some(7));
        assert!(state.collect(&words, 24, 42, true).is_err());
        assert_eq!(State::default().collect(&words, 24, 99, true).unwrap(), ());
        words[3] = 12;
        assert!(State::default().collect(&words, 24, 42, true).is_err());
    }

    #[test]
    fn stdout_and_stderr_do_not_mix_or_keep_padding() {
        let mut words = [0; WORDS];
        words[2..7].copy_from_slice(&[42, 12, STDERR, 2, u32::from_le_bytes(*b"e!XX")]);
        words[7..12].copy_from_slice(&[42, 12, STDOUT, 1, u32::from_le_bytes(*b"oXXX")]);
        let mut state = State::default();
        state.collect(&words, 48, 42, true).unwrap();
        assert_eq!(state.stdout, b"o");
        assert_eq!(state.stderr, b"e!");
    }
}
