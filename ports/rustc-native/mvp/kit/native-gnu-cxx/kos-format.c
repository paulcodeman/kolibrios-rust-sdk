#define NANOPRINTF_IMPLEMENTATION
#define NANOPRINTF_USE_FIELD_WIDTH_FORMAT_SPECIFIERS 1
#define NANOPRINTF_USE_PRECISION_FORMAT_SPECIFIERS 1
#define NANOPRINTF_USE_FLOAT_FORMAT_SPECIFIERS 0
#define NANOPRINTF_USE_LARGE_FORMAT_SPECIFIERS 1
#define NANOPRINTF_USE_SMALL_FORMAT_SPECIFIERS 1
#define NANOPRINTF_USE_BINARY_FORMAT_SPECIFIERS 0
#define NANOPRINTF_USE_WRITEBACK_FORMAT_SPECIFIERS 0
#define NANOPRINTF_USE_ALT_FORM_FLAG 1
#include "nanoprintf.h"
// Private formatter for integer/string formats and the exact three LLVM
// Itanium floating-literal formats. This is not a general libc replacement.
extern int strcmp(const char *,const char *);
_Static_assert(__LDBL_MANT_DIG__ == 64 && __BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__, "i386 x87 layout");
static int llvm_hex(char *dst,size_t cap,const char *format,va_list args) {
    int is_wide=!strcmp(format,"%LaL"), is_float=!strcmp(format,"%af");
    // All supported formats are normalized without floating-point operations.
    union { long double value; unsigned char bytes[sizeof(long double)]; } x;
    x.value=is_wide ? va_arg(args,long double) : (long double)va_arg(args,double);
    unsigned long long m=0;
    for (unsigned i=0;i<8;i++) m|=(unsigned long long)x.bytes[i]<<(8*i);
    unsigned raw=x.bytes[8]|((unsigned)x.bytes[9]<<8);
    int negative=raw>>15;
    unsigned encoded=raw&0x7fff;
    char out[64]; unsigned n=0;
    if (negative) out[n++]='-';
    if (encoded==0x7fff) {
        const char *special=m==(1ULL<<63)?"inf":"nan";
        for (unsigned i=0;i<3;i++) out[n++]=special[i];
    } else {
        out[n++]='0'; out[n++]='x';
        int power=encoded?(int)encoded-16383:-16382;
        if (m) {
            while (!(m&(1ULL<<63))) {m<<=1;--power;}
            out[n++]='1';
            m<<=1;
            if(m) {
                out[n++]='.';
                const char digits[]="0123456789abcdef";
                while(m) {out[n++]=digits[m>>60];m<<=4;}
            }
        } else {
            out[n++]='0';
            power=0;
        }
        n+=(unsigned)npf_snprintf(out+n,sizeof out-n,"p%+d",power);
    }
    if (is_wide) out[n++]='L';
    if (is_float) out[n++]='f';
    if (cap) {
        size_t used=n<cap ? n : cap-1;
        for (size_t i=0;i<used;i++) dst[i]=out[i];
        dst[used]=0;
    }
    return (int)n;
}
int vsnprintf(char *dst,size_t cap,const char *format,va_list ap) {
    int is_llvm_hex=!strcmp(format,"%a") || !strcmp(format,"%af") || !strcmp(format,"%LaL");
    return is_llvm_hex?llvm_hex(dst,cap,format,ap):npf_vsnprintf(dst,cap,format,ap);
}
int snprintf(char *dst,size_t cap,const char *format,...) {
    va_list ap;
    va_start(ap,format);
    int n=vsnprintf(dst,cap,format,ap);
    va_end(ap);
    return n;
}
extern __PTRDIFF_TYPE__ write(int,const void *,size_t);
static void console_putchar(int c,void *opaque) {
    int *error=opaque;
    const unsigned char b=(unsigned char)c;
    if(!*error && write(1,&b,1)!=1) *error=1;
}
int printf(const char *format,...) {
    int error=0;
    va_list ap;
    va_start(ap,format);
    int n=npf_vpprintf(console_putchar,&error,format,ap);
    va_end(ap);
    return error?-1:n;
}
int putchar(int c) {
    int error=0;
    console_putchar(c,&error);
    return error?-1:(unsigned char)c;
}
