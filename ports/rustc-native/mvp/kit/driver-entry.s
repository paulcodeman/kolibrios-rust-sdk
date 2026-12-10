.section .text.start,"ax"
.global _start
_start:
 cld
 and $-16,%esp
 # LLVM C++ initializers can allocate before Rust starts.
 mov $68,%eax
 mov $11,%ebx
 int $0x40
 lea __kos_init_array_start,%esi
 lea __kos_init_array_end,%edi
1:
 cmp %edi,%esi
 jae 2f
 call *(%esi)
 add $4,%esi
 jmp 1b
2:
 # Same KolibriOS std ABI as applications: loader path, params, and C main.
 sub $4,%esp
 push $main
 pushl 28
 pushl 32
 call kolibri_start
 mov $-1,%eax
 int $0x40
 ud2
