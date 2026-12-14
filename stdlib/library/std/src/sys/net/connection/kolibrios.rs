use crate::arch::global_asm;
use crate::ffi::{CStr, CString};
use crate::io::{self, ErrorKind};
use crate::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use crate::ptr::{self, NonNull};
use crate::sync::Mutex;
use crate::vec::{IntoIter, Vec};

const AF_INET: u32 = 2;
const EAI_AGAIN: u32 = 2;
const EAI_FAIL: u32 = 4;
const EAI_MEMORY: u32 = 6;
const EAI_NONAME: u32 = 8;

#[repr(C)]
struct AddrInfo {
    flags: u32,
    family: u32,
    socket_type: u32,
    protocol: u32,
    address_len: u32,
    canonical_name: *const u8,
    address: *const SockAddrIn,
    next: *mut AddrInfo,
}

#[repr(C)]
struct SockAddrIn {
    family: u16,
    port: [u8; 2],
    ipv4: [u8; 4],
    zero: [u8; 8],
}

#[repr(C)]
struct Entry {
    name: *const crate::ffi::c_char,
    value: usize,
}

type GetAddrInfo = unsafe extern "stdcall" fn(*const crate::ffi::c_char, *const u8, *const AddrInfo, *mut *mut AddrInfo) -> u32;
type FreeAddrInfo = unsafe extern "stdcall" fn(*mut AddrInfo);

struct Resolver { lookup: GetAddrInfo, free: FreeAddrInfo }
struct AddressList { head: NonNull<AddrInfo>, free: FreeAddrInfo }
impl Drop for AddressList {
    fn drop(&mut self) {
        unsafe { (self.free)(self.head.as_ptr()) };
    }
}

global_asm!(
    ".global __rust_kos_dns_dll_load",
    "__rust_kos_dns_dll_load:",
    "push ebx", "push esi", "push edi",
    "mov eax, [esp+16]", "push dword ptr [esp+20]",
    "cld", "call eax", "cld",
    "pop edi", "pop esi", "pop ebx", "ret",
);

unsafe extern "C" {
    fn __rust_kos_process_call(a:u32,b:u32,c:u32,d:u32,s:u32)->u32;
    fn __rust_kos_dns_dll_load(loader: usize, imports: *mut [usize; 3]) -> u32;
}

impl Resolver {
    fn load() -> io::Result<Self> {
        let exports = unsafe { __rust_kos_process_call(68,19,c"/sys/lib/dll.obj".as_ptr() as u32,0,0) };
        let Some(table) = NonNull::new(exports as *mut Entry).filter(|_| exports != u32::MAX) else {
            return Err(io::Error::new(ErrorKind::Unsupported, "KolibriOS dll.obj is unavailable"));
        };
        let mut loader = 0;
        // The native loader returns a process-lifetime, null-terminated export table.
        for i in 0..64 {
            let item = unsafe { &*table.as_ptr().add(i) };
            if item.name.is_null() { break; }
            if unsafe { CStr::from_ptr(item.name) }.to_bytes() == b"dll_load" {
                loader = item.value;
                break;
            }
        }
        if loader == 0 || loader == usize::MAX {
            return Err(io::Error::new(ErrorKind::Unsupported, "KolibriOS dll_load is unavailable"));
        }
        let names = [c"getaddrinfo".as_ptr() as usize, c"freeaddrinfo".as_ptr() as usize, 0];
        let mut slots = names;
        let mut imports = [slots.as_mut_ptr() as usize, c"/sys/lib/network.obj".as_ptr() as usize, 0];
        // dll_load resolves the slots and calls network.obj's own initializer
        // with the stock heap and nested-library callbacks.
        let status = unsafe { __rust_kos_dns_dll_load(loader, &mut imports) };
        if status != 0 || (0..2).any(|i| slots[i] == 0 || slots[i] == usize::MAX || slots[i] == names[i]) {
            return Err(io::Error::new(ErrorKind::Unsupported, "KolibriOS DNS exports are unavailable"));
        }
        Ok(Self {
            lookup: unsafe { crate::mem::transmute::<usize, GetAddrInfo>(slots[0]) },
            free: unsafe { crate::mem::transmute::<usize, FreeAddrInfo>(slots[1]) },
        })
    }
}

static RESOLVER: Mutex<Option<Resolver>> = Mutex::new(None);

pub fn lookup_host(host: &str, port: u16) -> io::Result<IntoIter<SocketAddr>> {
    let labels = host.strip_suffix('.').unwrap_or(host);
    if labels.len() > 253 || labels.split('.').any(|label| label.is_empty() || label.len() > 63) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "invalid DNS host name"));
    }
    let hostname = CString::new(host).map_err(|_| io::Error::new(ErrorKind::InvalidInput, "NUL in host name"))?;
    let mut slot = RESOLVER.lock().map_err(|_| io::Error::other("KolibriOS resolver state is poisoned"))?;
    if slot.is_none() { *slot = Some(Resolver::load()?); }
    let resolver = slot.as_ref().unwrap();
    let hints = AddrInfo {
        flags:0, family:AF_INET, socket_type:0, protocol:0, address_len:0,
        canonical_name:ptr::null(), address:ptr::null(), next:ptr::null_mut(),
    };
    let mut head = ptr::null_mut();
    let rc = unsafe { (resolver.lookup)(hostname.as_ptr(),ptr::null(),&hints,&mut head) };
    if rc != 0 {
        let (kind, message) = match rc {
            // network.obj reuses EAI_AGAIN for timeouts and for failures
            // opening, connecting or sending on its DNS socket.
            EAI_AGAIN => (ErrorKind::Other, "KolibriOS DNS lookup temporarily failed"),
            EAI_FAIL => (ErrorKind::Other, "KolibriOS DNS lookup failed"),
            EAI_MEMORY => (ErrorKind::OutOfMemory, "KolibriOS DNS resolver out of memory"),
            EAI_NONAME => (ErrorKind::NotFound, "KolibriOS DNS found no IPv4 address"),
            _ => (ErrorKind::Other, "KolibriOS hostname lookup failed"),
        };
        return Err(io::Error::new(kind, message));
    }
    let list = AddressList {
        head: NonNull::new(head).ok_or_else(|| io::Error::new(ErrorKind::NotFound, "empty DNS answer"))?,
        free: resolver.free,
    };
    let mut results = Vec::new();
    let mut cursor = Some(list.head);
    for _ in 0..256 {
        let Some(node) = cursor else { return Ok(results.into_iter()); };
        // This linked list is owned by network.obj; the guard releases it
        // on all exits, using the allocator that created it.
        let node = unsafe { node.as_ref() };
        if node.family == AF_INET && node.address_len == size_of::<SockAddrIn>() as u32 &&
            let Some(addr) = unsafe { node.address.as_ref() } &&
            addr.family == AF_INET as u16
        {
            let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::from(addr.ipv4),port));
            if !results.contains(&addr) { results.push(addr); }
        }
        cursor = NonNull::new(node.next);
    }
    Err(io::Error::other("KolibriOS DNS answer exceeds address limit"))
}
