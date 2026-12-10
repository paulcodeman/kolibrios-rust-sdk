#![no_std]

// The legacy SDK uses target_os="none"; the hosted toolchain uses "kolibrios".
#[cfg(all(target_arch = "x86", any(target_os = "none", target_os = "kolibrios")))]
mod native;
#[cfg(all(target_arch = "x86", any(target_os = "none", target_os = "kolibrios")))]
pub use native::*;
