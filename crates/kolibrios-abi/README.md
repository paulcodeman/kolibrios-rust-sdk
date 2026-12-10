# KolibriOS-specific ABI

This is the single low-level implementation for the hosted example UI and
the older `kos` SDK's window, event, and COFF object APIs. It does not
provide files, arguments, or an allocator. For ordinary Rust programs,
use `std` for those tasks. Only use this crate directly when you need
KolibriOS-specific functionality beyond a portable UI or console adapter.

The older `kos` crate retains its existing public API for freestanding
programs; the new example UI uses the same bindings with the std allocator.
