#ifndef KOS_STATUS_PATH_H
#define KOS_STATUS_PATH_H
typedef __UINT32_TYPE__ kos_u32;
typedef __UINT64_TYPE__ kos_u64;
typedef struct { kos_u64 size; kos_u32 attributes; } kos_path_status;
/* Returns the Kolibri error code, or zero. The result is untouched on error.
 * Accepts NUL-terminated UTF-8; relative paths use the guest current directory. */
#ifdef __cplusplus
extern "C" {
#endif
kos_u32 kos_stat_path(const char *path, kos_path_status *out);
#ifdef __cplusplus
}
#endif
#endif
