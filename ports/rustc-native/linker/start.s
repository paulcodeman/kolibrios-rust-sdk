.section .text.start,"ax"
.global _start
_start:
 and $-16,%esp
 mov $68,%eax
 mov $11,%ebx
 int $0x40
 mov $__kos_init_array_start,%esi
 mov $__kos_init_array_end,%edi
5:
 cmp %edi,%esi
 jae 6f
 call *(%esi)
 add $4,%esi
 jmp 5b
6:
 sub $12,%esp
 pushl 28
 call check_data
 add $16,%esp
 test %eax,%eax
 jz 3f
 add $48,%al
 mov %al,failcode
 mov $failure,%esi
 jmp 1f
3:
 mov $message,%esi
1:
 lodsb
 test %al,%al
 jz 2f
 mov %al,%cl
 mov $63,%eax
 mov $1,%ebx
 int $0x40
 jmp 1b
2:
 mov $5,%eax
 mov $10,%ebx
 int $0x40
 sub $12,%esp
 push $0
 call exit
 ud2
.section .rodata.msg,"a"
message: .asciz "KOSLD: PASS\n"

.section .data,"aw"
failure: .ascii "KOSLD FAIL: "
failcode: .asciz "?\n"
