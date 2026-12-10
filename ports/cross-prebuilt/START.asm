; QEMU smoke fixture, not an application startup or build shim.
use32
org 0
db 'MENUET01'
dd 1,start,image,mem,mem,0,0
start:
 mov eax,80
 mov ebx,run
 int 0x40
 or eax,-1
 int 0x40
align 4
if defined CURRENT_EXE
 run: dd 7,0,params,0,0,3,path
 path: db '/hd0/1/Run with spaces.KEX',0
 params: db '"not the executable"',0
else
 run: dd 7,0,0,0,0,3,path
 path: db '/hd0/1/HELLO.KEX',0
end if
image:
rb 4096
mem:
