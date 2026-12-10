format ELF

include "src/func_constants.inc"

extrn kol_main

section '.text'
    public _start
    public _exit
    public _debug_write
    public _init_heap
    public _alloc
    public _free

_start:
    cld
    and esp, -16
    call kol_main
_exit:
    mov eax, SF_TERMINATE_PROCESS
    int 0x40
    ud2

_debug_write:
    push ebx
    mov eax, SF_BOARD
    mov ebx, SSF_DEBUG_WRITE
    mov cl , byte  [esp + 4 * 2]
    int 0x40
    pop ebx
    ret

_init_heap:
    push ebx
    mov eax, SF_SYS_MISC
    mov ebx, SSF_HEAP_INIT
    int 0x40
    pop ebx
    ret

_alloc:
    push ebx
    mov eax, SF_SYS_MISC
    mov ebx, SSF_MEM_ALLOC
    mov ecx, [esp + 4 * 2]
    int 0x40
    pop ebx
    ret

_free:
    push ebx
    mov eax, SF_SYS_MISC
    mov ebx, SSF_MEM_FREE
    mov ecx, [esp + 4 * 2]
    int 0x40
    pop ebx
    ret
