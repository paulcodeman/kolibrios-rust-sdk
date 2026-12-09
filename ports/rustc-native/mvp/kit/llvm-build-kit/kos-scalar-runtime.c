#include <stdint.h>
static unsigned pop(uint32_t x) {
    x -= (x >> 1) & UINT32_C(0x55555555);
    x = (x & UINT32_C(0x33333333)) + ((x >> 2) & UINT32_C(0x33333333));
    x = (x + (x >> 4)) & UINT32_C(0x0f0f0f0f);
    return (x*UINT32_C(0x01010101))>>24;
}
int __popcountsi2(uint32_t x) {return pop(x);}
int __popcountdi2(uint64_t x) {return pop((uint32_t)x)+pop((uint32_t)(x>>32));}
