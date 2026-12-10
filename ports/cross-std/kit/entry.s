.section .text.start,"ax"
.global _start
_start:
 cld
 and $-16,%esp
 sub $4,%esp
 push $main
 pushl 28
 pushl 32
 call kolibri_start
 mov $-1,%eax
 int $0x40
 ud2
