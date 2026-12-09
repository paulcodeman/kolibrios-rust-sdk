#include "kos_status_path.h"
typedef struct {
    kos_u32 operation, offset_low, offset_high, count;
    unsigned char *buffer;
    kos_u32 encoding;
    const char *path;
} kos_lfn_request;
_Static_assert(sizeof(void *) == 4 && sizeof(kos_lfn_request) == 28, "Kolibri i386 request");
_Static_assert(__builtin_offsetof(kos_lfn_request, path) == 24, "Kolibri LFN pathname");

static kos_u32 load32(const unsigned char *p) {
    return (kos_u32)p[0] | (kos_u32)p[1]<<8 |
           (kos_u32)p[2]<<16 | (kos_u32)p[3]<<24;
}
kos_u32 kos_stat_path(const char *path, kos_path_status *out) {
    if (!path || path[0] == 0 || !out) return 7;
    // Allow room for the largest BDFE; get-info only consumes its fixed fields.
    unsigned char record[560];
    kos_lfn_request request = {5, 0, 0, 0, record, 3, path};
    kos_u32 code = 80;
    kos_lfn_request *packet = &request;
    __asm__ volatile ("int $0x40" : "+a"(code), "+b"(packet) :: "memory", "cc");
    if (code != 0) return code;
    out->size = (kos_u64)load32(record + 32) | (kos_u64)load32(record + 36) << 32;
    out->attributes = load32(record);
    return 0;
}
