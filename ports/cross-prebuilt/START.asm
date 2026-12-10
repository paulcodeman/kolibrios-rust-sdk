; QEMU smoke fixture, not an application startup or build shim.
use32
org 0
db 'MENUET01'
dd 1,start,image,mem,mem,0,0
start:
if defined CURRENT_DIR
 mov eax,30
 mov ebx,4
 mov ecx,working_dir
 mov edx,3
 int 0x40
end if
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
else if defined CURRENT_DIR
 run: dd 7,0,0,0,0,3,path
 path: db '/hd0/1/bin/RELATIVE.KEX',0
 working_dir: db '/hd0/1/project/work dir',0
else
 run: dd 7,0,0,0,0,3,path
 path: db '/hd0/1/HELLO.KEX',0
end if
image:
rb 4096
mem:
