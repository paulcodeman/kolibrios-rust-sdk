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
params: db 0
path: db '/hd0/1/LINKIT.KEX',0
digits: db '0123456789ABCDEF'
image_end:
rb 4096
mem_end:
