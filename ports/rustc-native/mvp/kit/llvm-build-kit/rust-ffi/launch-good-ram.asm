use32
org 0
db 'MENUET01'
dd 1,start,image_end,mem_end,mem_end,0,0
start:
 mov eax,80
 mov ebx,request
 int 0x40
 mov esi,eax
 mov ecx,8
.hex:
 rol esi,4
 mov eax,esi
 and eax,15
 mov al,[digits+eax]
 push ecx
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 pop ecx
 loop .hex
 mov ecx,10
 mov eax,63
 mov ebx,1
 int 0x40
 or eax,-1
 int 0x40
align 4
request: dd 7,0,params,0,0,3,path
params: db '-Zunstable-options -Zcodegen-backend=llvm --target i686-unknown-kolibrios --sysroot /hd0/1/SYSROOT --edition=2024 -C lto=off -C opt-level=1 --emit=obj --crate-type=rlib /hd0/1/GOOD.RS -o /tmp0/1/RESULT.O',0
path: db '/hd0/1/RUSTC.KEX',0
digits: db '0123456789ABCDEF'
image_end:
rb 4096
mem_end:
