.section .text,"ax"
.global koh_call5
koh_call5:
 push %ebx
 push %esi
 mov 12(%esp),%eax
 mov 16(%esp),%ebx
 mov 20(%esp),%ecx
 mov 24(%esp),%edx
 mov 28(%esp),%esi
 int $0x40
 pop %esi
 pop %ebx
 ret
.global koh_worker_start
koh_worker_start:
 cld
 mov (%esp),%eax
 and $-16,%esp
 sub $12,%esp
 push %eax
 call koh_rust_worker
 mov $-1,%eax
 int $0x40
 ud2
