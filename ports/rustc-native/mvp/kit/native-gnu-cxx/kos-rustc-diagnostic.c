#include <stdbool.h>
#include <stddef.h>

extern bool __rust_kos_llvm_error_write(const void *, size_t);
extern void __rust_kos_llvm_report_exit(int);
extern __PTRDIFF_TYPE__ write(int, const void *, size_t);
extern void __cxa_finalize(void *);

// Used only by the normal fatal callback in RustWrapper. Keep standalone
// native tools and the bad_alloc handler on their existing raw path.
void kolibri_rustc_fatal_write(const void *bytes, size_t len) {
    if (!__rust_kos_llvm_error_write(bytes, len))
        (void)!write(2, bytes, len);
}

__attribute__((noreturn)) void kolibri_rustc_fatal_exit(int code) {
    __cxa_finalize(0);
    __rust_kos_llvm_report_exit(code);
    asm volatile("int $0x40"::"a"(-1):"memory","cc");
    __builtin_trap();
}
