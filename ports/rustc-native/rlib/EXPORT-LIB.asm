use32
org 0
db 'MENUET01'
dd 1,start,end_image,end_mem,end_mem,0,0
start:
 mov esi,entered
 call print_line
 mov esi,200
.wait:
 mov eax,80
 mov ebx,read_req
 int 0x40
 cmp eax,0
 je .maybe
 cmp eax,6
 je .maybe
 jmp .delay
.maybe:
 cmp ebx,52
 jb .delay
 cmp dword [filebuf],0x72613c21
 jne .delay
 cmp dword [filebuf+4],0x0a3e6863
 jne .delay
 mov [write_req+12],ebx
 mov eax,80
 mov ebx,write_req
 int 0x40
 test eax,eax
 jnz .fail
 cmp ebx,[write_req+12]
 jne .fail
 mov esi,ok
 jmp .print
.delay:
 mov eax,5
 mov ebx,15
 int 0x40
 dec esi
 jnz .wait
 mov esi,missing
 jmp .print
.fail:
 mov esi,fail
.print:
 call print_line
 jmp .quit
print_line:
 lodsb
 test al,al
 jz .return
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 jmp print_line
.return:
 ret
start.quit:
 or eax,-1
 int 0x40
align 4
read_req: dd 0,0,0,1048576,filebuf,3,in_path
write_req: dd 2,0,0,0,filebuf,3,out_path
in_path: db '/tmp0/1/libminigrep.rlib',0
out_path: db '/hd0/1/libminigrep.rlib',0
entered: db "RUSTC OBJECT EXPORT: START",10,0
missing: db "RUSTC OBJECT EXPORT: ABSENT",10,0
ok: db 'RUSTC OBJECT EXPORT: PASS',10,0
fail: db 'RUSTC OBJECT EXPORT: FAIL',10,0
end_image:
filebuf: rb 1048576
rb 4096
end_mem:
