//! Safe buffered input and output for KolibriOS's stock console.obj.

#[cfg(all(target_os = "kolibrios", feature = "cargo-abi"))]
use kolibrios_abi as abi;

#[cfg(all(target_os = "kolibrios", not(feature = "cargo-abi")))]
#[path = "../../kolibrios-abi/src/native.rs"]
mod abi;

#[cfg(target_os = "kolibrios")]
#[cfg_attr(not(feature = "cargo-abi"), allow(dead_code))]
mod console;
#[cfg(target_os = "kolibrios")]
pub use console::SystemConsole;
