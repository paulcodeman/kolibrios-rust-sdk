#![no_std]

#[cfg(all(target_arch = "x86", target_os = "kolibrios"))]
mod native;
#[cfg(all(target_arch = "x86", target_os = "kolibrios"))]
pub use native::*;
