; Native rustc is the only builder. This test coordinates two processes,
; exports their fresh artifacts and starts the executable with actual args.
use32
org 0
db 'MENUET01'
dd 1,start,image,mem,mem,0,0
start:
 cld
 mov ebx,check_paths
.check:
 mov eax,[ebx]
 test eax,eax
 jz .build
 push ebx
 call stat_path
 pop ebx
 cmp eax,5
 jne fail
 add ebx,4
 jmp .check
.build:
 mov eax,compiler
 mov edx,lib_args
 call launch_wait
 mov eax,ram_lib
 mov edx,disk_lib
 mov ecx,1
 call export_file
 mov esi,lib_ok
 call trace

 mov eax,compiler
 mov edx,bin_args
 call launch_wait
 mov eax,ram_app
 call stat_path
 cmp eax,5
 je .absent
 test eax,eax
 jnz fail
 mov eax,ram_app
 mov edx,disk_app
 xor ecx,ecx
 call export_file
 mov esi,app_ok
 call trace
 mov eax,ram_app
 mov edx,query
 call launch_wait
 mov esi,success
 jmp finish
.absent:
 mov esi,missing
 jmp finish
fail:
 mov esi,failure
finish:
 call trace
 mov eax,80
 mov ebx,done_req
 int 0x40
 or eax,-1
 int 0x40
stat_path:
 mov [stat_req+24],eax
 mov eax,80
 mov ebx,stat_req
 int 0x40
 ret
launch_wait:
 mov [launch_req+24],eax
 mov [launch_req+8],edx
 mov eax,80
 mov ebx,launch_req
 int 0x40
 test eax,eax
 jle fail
 mov [child],eax
 mov ebp,3600
.wait:
 mov eax,18
 mov ebx,21
 mov ecx,[child]
 int 0x40
 test eax,eax
 jz .retired
 mov eax,5
 mov ebx,10
 int 0x40
 dec ebp
 jnz .wait
 jmp fail
.retired:
 ret
export_file:
 mov [read_req+24],eax
 mov [write_req+24],edx
 mov [kind],ecx
 mov eax,80
 mov ebx,read_req
 int 0x40
 test eax,eax
 jz .read
 cmp eax,6
 jne fail
.read:
 cmp ebx,36
 jbe fail
 cmp ebx,2097152
 jae fail
 cmp dword [kind],1
 jne .kex
 cmp dword [buf],'!<ar'
 jne fail
 cmp dword [buf+4],0x0A3E6863
 jne fail
 jmp .write
.kex:
 cmp dword [buf],'MENU'
 jne fail
 cmp dword [buf+4],'ET01'
 jne fail
 cmp [buf+16],ebx
 jne fail
.write:
 mov [write_req+12],ebx
 mov eax,80
 mov ebx,write_req
 int 0x40
 test eax,eax
 jnz fail
 cmp ebx,[write_req+12]
 jne fail
 ret
trace:
 lodsb
 test al,al
 jz .done
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 jmp trace
.done:
 ret
align 4
stat_req: dd 5,0,0,0,info,3,0
launch_req: dd 7,0,0,0,0,3,0
read_req: dd 0,0,0,2097152,buf,3,0
write_req: dd 2,0,0,0,buf,3,0
done_req: dd 2,0,0,4,done_mark,3,done_path
check_paths: dd ram_lib,ram_app,disk_lib,disk_app,done_path,0
compiler: db '/hd0/1/RUSTC.KEX',0
lib_args: db '@/hd0/1/MINILIB.ARG',0
bin_args: db '@/hd0/1/MINIMAIN.ARG',0
ram_lib: db '/tmp0/1/libminigrep.rlib',0
ram_app: db '/tmp0/1/MINIGREP.KEX',0
disk_lib: db '/hd0/1/MINIGREP.RLB',0
disk_app: db '/hd0/1/MINIGREP.KEX',0
done_path: db '/hd0/1/DONE.OK',0
done_mark: db 'DONE'
query: db 'needle "/hd0/1/Текст с пробелами.txt"',0
lib_ok: db 'MINI NATIVE RLIB: PASS',10,0
app_ok: db 'MINI DIRECT KEX: PASS',10,0
success: db 'MINI GUEST RUN: DONE',10,0
missing: db 'MINI DIRECT KEX: ABSENT',10,0
failure: db 'MINI DRIVER: FAIL',10,0
image:
child: rd 1
kind: rd 1
info: rb 560
buf: rb 2097152
rb 4096
mem:
