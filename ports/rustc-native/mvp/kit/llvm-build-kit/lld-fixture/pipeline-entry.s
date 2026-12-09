.section .text.start,"ax"
.global _start
_start:
 cld
 and $-16,%esp
 call kolibri_rustc_add
 cmp $0x4b4f5352,%eax
 jne 1f
 lea pass,%esi
 jmp 2f
1: lea fail,%esi
2: lodsb
 test %al,%al
 jz 3f
 movzbl %al,%ecx
 mov $63,%eax
 mov $1,%ebx
 int $0x40
 jmp 2b
3: mov $-1,%eax
 int $0x40
.section .rodata
pass: .asciz "GUEST RUST OBJECT EXECUTION: PASS\n"
fail: .asciz "GUEST RUST OBJECT EXECUTION: FAIL\n"
