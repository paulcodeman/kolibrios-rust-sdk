use32
org 0
db 'MENUET01'
dd 1,start,image_end,mem_end,mem_end,0,0
start:
 mov ebp,325
.wait:
 mov eax,80
 mov ebx,meta
 int 0x40
 test eax,eax
 jnz .delay
 mov eax,80
 mov ebx,head
 int 0x40
 test eax,eax
 jnz .delay
 cmp ebx,36
 jne .delay
 cmp dword [kexhead],0x554e454d
 jne .delay
 cmp dword [kexhead+4],0x31305445
 jne .delay
 mov eax,[kexhead+16]
 cmp [info+32],eax
 jne .delay
 cmp dword [info+36],0
 jne .delay
 ; The stock native-link fixture auto-starts once without arguments.
 ; Avoid racing that invocation and leave debug-board output to the app.
 mov eax,5
 mov ebx,100
 int 0x40
 mov esi,marker
 call print
 mov eax,80
 mov ebx,request
 int 0x40
 test eax,eax
 jle .fail
 jmp .exit
.delay:
 mov eax,5
 mov ebx,15
 int 0x40
 dec ebp
 jnz .wait
.fail:
 mov esi,fail
 call print
.exit:
 mov eax,-1
 int 0x40
print:
 lodsb
 test al,al
 jz .ret
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 jmp print
.ret:
 ret
align 4
meta: dd 5,0,0,0,info,3,path
head: dd 0,0,0,36,kexhead,3,path
request: dd 7,0,params,0,0,3,path
params: db 'needle "/hd0/1/Текст с пробелами.txt"',0
path: db '/hd0/1/RUSTAPP.KEX',0
marker: db 'NATIVE MINIGREP: COMPLETE KEX',10,0
ok: db 'NATIVE MINIGREP: LOADER OK',10,0
fail: db 'NATIVE MINIGREP: LAUNCH FAILED',10,0
image_end:
info: rb 128
kexhead: rb 36
rb 4096
mem_end:
