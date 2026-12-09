#include <errno.h>
#include <stddef.h>
// This is the current single-threaded toolchain probe. Before native
// threads are enabled the runtime needs to move errno to per-thread storage.
#undef errno
static int current_errno;
int *__errno_location(void) { return &current_errno; }
typedef __PTRDIFF_TYPE__ kos_ssize_t;
extern int kos_console_open(int) __attribute__((weak));
extern kos_ssize_t kos_write_file(int,const void *,size_t) __attribute__((weak));
kos_ssize_t write(int fd,const void *buf,size_t count) {
    if (fd>=3 && kos_write_file) return kos_write_file(fd,buf,count);
    if ((fd!=1 && fd!=2) || (kos_console_open && !kos_console_open(fd))) {
        current_errno=EBADF;return -1;
    }
    if (count>(size_t)__PTRDIFF_MAX__) {current_errno=EINVAL;return -1;}
    if (!buf && count) {current_errno=EFAULT;return -1;}
    const unsigned char *p=buf;
    for (size_t i=0;i<count;++i) {
        unsigned code=63;
        asm volatile("int $0x40":"+a"(code):"b"(1),"c"((unsigned)p[i]):"memory","cc");
    }
    return (kos_ssize_t)count;
}
extern void __cxa_finalize(void *);
__attribute__((noreturn)) void exit(int code) {
    (void)code; // KolibriOS process termination has no POSIX status return.
    __cxa_finalize(0);
    asm volatile("int $0x40"::"a"(-1):"memory","cc");
    __builtin_trap();
}
