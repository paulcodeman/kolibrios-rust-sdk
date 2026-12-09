#include <ctype.h>
#include <stddef.h>
#undef tolower
#undef toupper
int tolower(int c) { return c>='A'&&c<='Z'?c+('a'-'A'):c; }
int toupper(int c) { return c>='a'&&c<='z'?c-('a'-'A'):c; }
int strncmp(const char *a,const char *b,size_t n) {
    for(size_t i=0;i<n;++i) {
        unsigned char x=a[i],y=b[i];
        if(x!=y) return (int)x-(int)y;
        if(!x) break;
    }
    return 0;
}
// GNU libc's header-expanded ctype calls expect bounds [-128,255].
// This is the invariant byte-based C locale, not a Unicode classifier.
static unsigned short info[384];
static const unsigned short *view=info+128;
const unsigned short **__ctype_b_loc(void) {
    static int ready;
    if(!ready) {
        for(int c=0;c<128;++c) {
            unsigned short f=0;
            int up=c>='A'&&c<='Z',low=c>='a'&&c<='z',digit=c>='0'&&c<='9';
            int printable=c>=' '&&c<='~',graph=c>' '&&c<='~';
            if(up) f|=_ISupper;
            if(low) f|=_ISlower;
            if(up||low) f|=_ISalpha;
            if(digit) f|=_ISdigit;
            if(digit||(c>='a'&&c<='f')||(c>='A'&&c<='F')) f|=_ISxdigit;
            if(c==' '||(c>='\t'&&c<='\r')) f|=_ISspace;
            if(c==' '||c=='\t') f|=_ISblank;
            if(c<' '||c==127) f|=_IScntrl;
            if(printable) f|=_ISprint;
            if(graph) f|=_ISgraph;
            if(up||low||digit) f|=_ISalnum;
            if(graph&&!(up||low||digit)) f|=_ISpunct;
            info[128+c]=f;
        }
        ready=1;
    }
    return &view;
}
