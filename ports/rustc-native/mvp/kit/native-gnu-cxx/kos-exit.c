typedef void (*destructor)(void *);
static struct {destructor fn; void *arg; void *dso;} slots[128];
static unsigned used;
void *__dso_handle=&__dso_handle;
int __cxa_atexit(destructor fn,void *arg,void *dso) {
    if (!fn || used==sizeof(slots)/sizeof(slots[0])) return -1;
    slots[used].fn=fn;
    slots[used].arg=arg;
    slots[used++].dso=dso;
    return 0;
}
void __cxa_finalize(void *dso) {
    for (;;) {
        unsigned i=used;
        while (i && (!slots[i-1].fn || (dso && slots[i-1].dso!=dso))) --i;
        if(!i) return;
        --i;
        destructor fn=slots[i].fn;
        slots[i].fn=0;
        fn(slots[i].arg);
    }
}
