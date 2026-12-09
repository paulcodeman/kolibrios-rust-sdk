// Some GNU C++ headers consult this C ABI variable before using atomics.
// Unconditionally select the conservative atomic branch, independent of OS.
char __libc_single_threaded=0;
