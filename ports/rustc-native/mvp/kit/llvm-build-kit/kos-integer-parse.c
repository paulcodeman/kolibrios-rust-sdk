#include <limits.h>
#include <errno.h>
#include <ctype.h>
#undef isspace
static int digit(unsigned char c) {
    if(c>='0'&&c<='9')return c-'0';
    if(c>='A'&&c<='Z')return c-'A'+10;
    if(c>='a'&&c<='z')return c-'a'+10;
    return -1;
}
long __isoc23_strtol(const char *start,char **end,int base) {
    if(end) *end=(char*)start;
    if(base && (base<2 || base>36)) {errno=EINVAL;return 0;}
    const char *p=start;
    while(isspace((unsigned char)*p)) ++p;
    const int neg=*p=='-';
    if(*p=='-'||*p=='+')++p;
    if(*p=='0') {
        int next=digit((unsigned char)(p[1]?p[2]:0));
        if((base==0||base==16) && (p[1]=='x'||p[1]=='X') && next>=0&&next<16) {
            base=16; p+=2;
        } else if((base==0||base==2) && (p[1]=='b'||p[1]=='B') && (next==0||next==1)) {
            base=2;p+=2;
        } else if(!base) base=8;
    } else if(!base) base=10;
    const char *first=p;
    unsigned long value=0;
    const unsigned long limit=(unsigned long)LONG_MAX+(unsigned long)neg;
    int overflow=0;
    for(;;++p) {
        int d=digit((unsigned char)*p);
        if(d<0||d>=base) break;
        if(value>limit/(unsigned)base ||
           (value==limit/(unsigned)base && (unsigned)d>limit%(unsigned)base))
            overflow=1;
        if(!overflow) value=value*(unsigned)base+(unsigned)d;
    }
    if(p==first)return 0;
    if(end)*end=(char*)p;
    if(overflow){errno=ERANGE;return neg?LONG_MIN:LONG_MAX;}
    if(neg&&value==((unsigned long)LONG_MAX+1))return LONG_MIN;
    return neg?-(long)value:(long)value;
}
