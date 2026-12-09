#include <errno.h>
#include <stddef.h>
// Native compiler probe. Wrappers translate Kolibri errors to the errno values
// selected by this C++ build. Unknown values retain a defined diagnostic.
static const char *description(int n) {
    switch (n) {
    case 0: return "Success";
    case EACCES: return "Permission denied";
    case EINVAL: return "Invalid argument";
    case ENOENT: return "No such file or directory";
    case EIO: return "Input/output error";
    case ENOSPC: return "No space left on device";
    case ENOMEM: return "Cannot allocate memory";
    case ENOTSUP: return "Operation not supported";
    default: return "Unknown error";
    }
}
char *strerror_r(int n,char *buf,size_t cap) {
    const char *msg=description(n);
    if (!cap) return (char *)msg;
    size_t len=0;
    while (msg[len] && len<cap-1) {buf[len]=msg[len];++len;}
    if (msg[len]) return (char *)msg;
    buf[len]=0;
    return buf;
}
char *strcpy(char *dst,const char *src) {
    char *start=dst;
    while ((*dst++=*src++)) {}
    return start;
}
