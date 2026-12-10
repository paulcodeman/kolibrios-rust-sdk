// Initial single-threaded KolibriOS experiment. Int 0x40 uses the syscall ABI,
// not the platform C ABI. Preserve callee-saved x86 registers called by Rust.
use core::arch::global_asm;

global_asm!(
    ".global __rust_kos_misc",
    "__rust_kos_misc:",
    "push ebx",
    "mov eax, 68",
    "mov ebx, [esp + 8]",
    "mov ecx, [esp + 12]",
    "int 0x40",
    "pop ebx",
    "ret",
    ".global __rust_kos_debug",
    "__rust_kos_debug:",
    "push ebx",
    "mov eax, 63",
    "mov ebx, 1",
    "mov cl, [esp + 8]",
    "int 0x40",
    "pop ebx",
    "ret",
    ".global __rust_kos_exit",
    "__rust_kos_exit:",
    "mov eax, -1",
    "int 0x40",
    "ud2",
);

unsafe extern "C" {
    pub fn __rust_kos_misc(subfunction: u32, param: u32) -> u32;
    pub fn __rust_kos_debug(byte: u8);
    fn __rust_kos_exit() -> !;
}

pub fn exit() -> ! {
    unsafe { __rust_kos_exit() }
}
