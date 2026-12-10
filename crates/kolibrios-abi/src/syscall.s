.text
.global __kolibrios_abi_call
__kolibrios_abi_call:
    push ebx
    push esi
    push edi
    mov eax, [esp + 16]
    mov ebx, [esp + 20]
    mov ecx, [esp + 24]
    mov edx, [esp + 28]
    mov esi, [esp + 32]
    mov edi, [esp + 36]
    int 0x40
    pop edi
    pop esi
    pop ebx
    ret
