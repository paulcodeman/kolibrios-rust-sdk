//! Data supplied by the KolibriOS loader before the Rust entry point runs.

use core::ffi::CStr;

extern "C" {
    // Declared by the SDK's link.x and referenced by the MENUET01 header.
    static __kos_params: [u8; 256];
}

/// Returns the single raw parameter string, or `None` if the loader did not
/// terminate it within the reserved buffer. An empty string means no arguments.
/// This is not argv: an application decides how (or whether) to split it.
pub fn parameters() -> Option<&'static CStr> {
    // The loader writes this region before starting Rust. Safe SDK calls do not
    // write it. Read only the bounded field described in the executable header.
    CStr::from_bytes_until_nul(unsafe { &__kos_params }).ok()
}
