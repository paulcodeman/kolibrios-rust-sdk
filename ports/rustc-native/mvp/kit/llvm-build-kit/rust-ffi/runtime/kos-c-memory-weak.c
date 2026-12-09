typedef __SIZE_TYPE__ size_t;
typedef __UINTPTR_TYPE__ uintptr_t;
struct header {void *base; size_t length;};
// Single-threaded native allocator: count only live requested bytes.
static size_t live_bytes;
size_t kos_live_heap_bytes(void) {return live_bytes;}
void *malloc(size_t n) {
    if (!n) n=1;
    if (n > (size_t)0x7fffffff - sizeof(struct header) - 15) return 0;
    uintptr_t out=68;
    asm volatile("int $0x40" : "+a"(out) : "b"(12), "c"(n+sizeof(struct header)+15) : "memory","cc");
    if (!out) return 0;
    uintptr_t result=(out+sizeof(struct header)+15)&~(uintptr_t)15;
    struct header *h=(struct header *)result-1;
    h->base=(void*)out; h->length=n;
    live_bytes+=n;
    return (void *)result;
}
void free(void *p) {
    if (!p) return;
    uintptr_t out=68; struct header *h=(struct header*)p-1;
    void *base=h->base;
    live_bytes-=h->length;
    asm volatile("int $0x40" : "+a"(out) : "b"(13), "c"(base) : "memory","cc");
}
__attribute__((weak)) void *memcpy(void *dst,const void *src,size_t n) {
    unsigned char *d=dst; const unsigned char *s=src;
    for (size_t i=0;i<n;++i) d[i]=s[i];
    return dst;
}
__attribute__((weak)) void *memmove(void *dst,const void *src,size_t n) {
    if ((uintptr_t)dst <= (uintptr_t)src) return memcpy(dst,src,n);
    unsigned char *d=dst; const unsigned char *s=src;
    while (n) {--n;d[n]=s[n];}
    return dst;
}
__attribute__((weak)) void *memset(void *dst,int c,size_t n) {
    unsigned char *d=dst;
    for (size_t i=0;i<n;++i) d[i]=(unsigned char)c;
    return dst;
}
__attribute__((weak)) int memcmp(const void *p,const void *q,size_t n) {
    const unsigned char *a=p,*b=q;
    for (size_t i=0;i<n;++i) if (a[i]!=b[i]) return (int)a[i]-(int)b[i];
    return 0;
}
__attribute__((weak)) size_t strlen(const char *s) {size_t n=0;while(s[n])++n;return n;}
__attribute__((weak)) void *memchr(const void *p,int c,size_t n) {
    const unsigned char *s=p;for (size_t i=0;i<n;++i) if(s[i]==(unsigned char)c)return (void*)(s+i);
    return 0;
}
__attribute__((weak)) char *strchr(const char *s,int c) {while(*s && (unsigned char)*s!=(unsigned char)c)++s;return (unsigned char)*s==(unsigned char)c?(char*)s:0;}
__attribute__((weak)) int strcmp(const char *a,const char *b) {while(*a && *a==*b){++a;++b;}return (unsigned char)*a-(unsigned char)*b;}
void *realloc(void *old,size_t n) {
    if (!old) return malloc(n);
    if (!n) {free(old);return 0;}
    void *newptr=malloc(n);
    if (!newptr) return 0;
    size_t before=((struct header*)old-1)->length;
    memcpy(newptr,old,n<before?n:before);
    free(old);
    return newptr;
}
__attribute__((noreturn)) void abort(void) {
    asm volatile("int $0x40"::"a"(-1):"memory","cc");
    __builtin_trap();
}

__attribute__((weak)) int isdigit(int n) { return n >= '0' && n <= '9'; }
