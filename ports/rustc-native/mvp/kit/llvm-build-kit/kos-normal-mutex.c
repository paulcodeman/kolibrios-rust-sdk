/* Compile-only GNU ABI adapter for normal std::mutex objects in this build. */
#include <pthread.h>
#include <errno.h>
_Static_assert(sizeof(void *) == 4, "i386 only");
_Static_assert(__builtin_offsetof(pthread_mutex_t, __data.__lock) == 0,
               "required GNU i386 pthread mutex layout");
int pthread_mutex_lock(pthread_mutex_t *m) {
    if (!m || m->__data.__kind != PTHREAD_MUTEX_TIMED_NP) return EINVAL;
    while (__atomic_exchange_n(&m->__data.__lock, 1, __ATOMIC_ACQUIRE)) {
        while (__atomic_load_n(&m->__data.__lock, __ATOMIC_RELAXED))
            __asm__ volatile ("pause" ::: "memory");
    }
    return 0;
}
int pthread_mutex_unlock(pthread_mutex_t *m) {
    if (!m || m->__data.__kind != PTHREAD_MUTEX_TIMED_NP) return EINVAL;
    if (!__atomic_exchange_n(&m->__data.__lock, 0, __ATOMIC_RELEASE)) return EPERM;
    return 0;
}
