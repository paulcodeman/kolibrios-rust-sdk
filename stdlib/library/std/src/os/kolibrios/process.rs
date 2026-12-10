//! Cooperative child completion on stock KolibriOS.
//!
//! The kernel reports liveness, not an exit code. This API never infers
//! success from PID disappearance or from a file left by the child.

use crate::arch::global_asm;
use crate::ffi::CString;
use crate::io::{self, ErrorKind};
use crate::sync::{Mutex, OnceLock};

const MAGIC: u32 = 0x5354_534B;
const PREFIX: &[u8] = b"--status=";
const WORDS: usize = 32;
static IPC_GATE: Mutex<()> = Mutex::new(());
static mut IPC: [u32; WORDS] = [0; WORDS];
static COMPLETE_TO: OnceLock<u32> = OnceLock::new();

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
    let Some(rest) = raw.strip_prefix(PREFIX) else { return Ok(raw) };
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
    let _ = COMPLETE_TO.set(pid);
    Ok(args)
}

pub(crate) fn report_exit(code: i32) {
    if let Some(&parent) = COMPLETE_TO.get() {
        let packet = [MAGIC, code as u32];
        // SAFETY: the kernel copies the small packet synchronously.
        unsafe {
            __rust_kos_process_call(60, 2, parent, packet.as_ptr() as u32, 8);
        }
    }
}

/// Run a KEX that understands the reserved `--status=PID` launch prefix.
///
/// The payload is the program's native command line. The one IPC receive
/// buffer is reserved for this SDK operation; applications that manage their
/// own receive buffer must not use this API. This is not a general wait API,
/// does not capture standard streams, and does not kill a timed-out child.
pub fn run_status_kex(program: &str, payload: &str) -> io::Result<i32> {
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
        let params = CString::new(format!("--status={parent:08X} {payload}"))?;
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
        for _ in 0..1200 {
            if __rust_kos_process_call(18, 21, child, 0, 0) == 0 {
                ptr.write_volatile(1);
                let bound = ptr.add(1).read_volatile();
                let mut words = [0u32; WORDS];
                if (8..=(WORDS * 4) as u32).contains(&bound) && bound.is_multiple_of(4) {
                    for (i, dst) in words.iter_mut().take((bound / 4) as usize).enumerate() {
                        *dst = ptr.add(i).read_volatile();
                    }
                }
                ptr.write_volatile(0);
                return completion(&words, bound, child).ok_or_else(|| {
                    io::Error::other("child exited without an unambiguous status report")
                });
            }
            __rust_kos_process_call(5, 10, 0, 0, 0);
        }
    }
    Err(io::Error::new(ErrorKind::TimedOut, "child did not exit within 120 seconds"))
}

fn completion(words: &[u32; WORDS], bound: u32, child: u32) -> Option<i32> {
    if !(8..=(WORDS * 4) as u32).contains(&bound) || !bound.is_multiple_of(4) {
        return None;
    }
    let end = (bound / 4) as usize;
    let mut pos = 2;
    let mut code = None;
    while pos < end {
        let [sender, len, ..] = &words[pos..end] else { return None };
        let len = *len as usize;
        if !len.is_multiple_of(4) || len / 4 > end - pos - 2 {
            return None;
        }
        if *sender == child {
            if len != 8 || words[pos + 2] != MAGIC || code.is_some() {
                return None;
            }
            code = Some(words[pos + 3] as i32);
        }
        pos += 2 + len / 4;
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_duplicate_or_malformed_status() {
        let mut words = [0; WORDS];
        assert_eq!(completion(&words, 8, 42), None);
        words[2..6].copy_from_slice(&[42, 8, MAGIC, 7]);
        assert_eq!(completion(&words, 24, 42), Some(7));
        assert_eq!(completion(&words, 24, 99), None);
        words[6..10].copy_from_slice(&[42, 8, MAGIC, 0]);
        assert_eq!(completion(&words, 40, 42), None);
        words[6] = 99;
        assert_eq!(completion(&words, 40, 42), Some(7));
        words[7] = 12;
        assert_eq!(completion(&words, 40, 42), None);
    }
}
