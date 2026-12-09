#include <new>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
const std::nothrow_t std::nothrow{};
void *operator new(std::size_t n,const std::nothrow_t &) noexcept {return std::malloc(n);}
void *operator new(std::size_t n,std::align_val_t align,const std::nothrow_t &) noexcept {
    auto a=static_cast<std::size_t>(align);
    if (!a || (a&(a-1)) || a > SIZE_MAX-sizeof(void*) || n > SIZE_MAX-a-sizeof(void*)) return nullptr;
    auto *base=static_cast<unsigned char *>(std::malloc(n+a-1+sizeof(void*)));
    if (!base) return nullptr;
    auto v=(reinterpret_cast<std::uintptr_t>(base+sizeof(void *))+a-1)&~(a-1);
    auto *aligned=reinterpret_cast<void **>(v);
    aligned[-1]=base;
    return aligned;
}
void *operator new(std::size_t n,std::align_val_t a) {
    if(void *p=::operator new(n,a,std::nothrow)) return p;
    std::abort();
}
void operator delete(void *x,std::align_val_t) noexcept {
    if(x) std::free(static_cast<void **>(x)[-1]);
}
void operator delete(void *x,std::size_t,std::align_val_t a) noexcept {
    ::operator delete(x,a);
}
// Single-threaded Itanium static initializer guard. State byte 0 is ABI
// initialized flag; byte 1 tracks an in-flight initializer to catch recursion.
extern "C" int __cxa_guard_acquire(void *guard) {
    auto *g=static_cast<unsigned char *>(guard);
    if (g[0]) return 0;
    if (g[1]) std::abort();
    g[1]=1;
    return 1;
}
extern "C" void __cxa_guard_release(void *guard) {
    auto *g=static_cast<unsigned char *>(guard);
    g[1]=0;
    g[0]=1;
}
extern "C" void __cxa_guard_abort(void *guard) {
    static_cast<unsigned char *>(guard)[1]=0;
}
extern "C" void *calloc(std::size_t n,std::size_t width) {
    if (width && n>SIZE_MAX/width) return nullptr;
    if (void *buf=std::malloc(n*width)) {
        auto *p=static_cast<unsigned char *>(buf);
        for (std::size_t i=0;i<n*width;++i) p[i]=0;
        return p;
    }
    return nullptr;
}
