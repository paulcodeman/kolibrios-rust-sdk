using size_t = __SIZE_TYPE__;
extern "C" void *malloc(size_t);
extern "C" void free(void *);
extern "C" [[noreturn]] void abort();
void *operator new(size_t n) {
    if (void *p=malloc(n)) return p;
    abort();  // This probe is built without exceptions.
}
void operator delete(void *p) noexcept { free(p); }
void operator delete(void *p,size_t) noexcept { free(p); }
namespace std { [[noreturn]] void terminate() noexcept { abort(); } }
