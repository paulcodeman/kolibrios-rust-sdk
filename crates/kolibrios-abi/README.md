# KolibriOS-specific ABI

This is the low-level library for KolibriOS windows, events, and COFF
object libraries such as the native console. Ordinary Rust programs use
`std` for files, arguments, and memory. Most applications that need a UI
can start with the higher-level [app-port adapter](../../examples/app-port/).
