use32
org 0
db 'MENUET01'
dd 1,start,image_end,mem_end,mem_end,0,0
start:
 cld
 mov esi,stale_paths
.check:
 lodsd
 test eax,eax
 jz .begin
 mov [stat_req+24],eax
 mov eax,80
 mov ebx,stat_req
 int 0x40
 cmp eax,5 ; only not-found proves there is no stale output
 jne .stale
 jmp .check
.begin:
 mov esi,first_steps
.spawn_next:
 lodsd
 test eax,eax
 jz .wait_begin
 call launch
 jmp .spawn_next
.wait_begin:
 mov ebp,1200
.wait:
 mov dword [stat_req+24],obj_ok
 mov eax,80
 mov ebx,stat_req
 int 0x40
 test eax,eax
 jnz .later
 mov dword [stat_req+24],meta_ok
 mov eax,80
 mov ebx,stat_req
 int 0x40
 test eax,eax
 jz .stage2
.later:
 mov eax,5
 mov ebx,10
 int 0x40
 dec ebp
 jnz .wait
 mov esi,timeout
 jmp finish
.stage2:
 mov esi,lib_ready
 call print
 mov eax,5
 mov ebx,100
 int 0x40
 mov eax,expobj
 call launch
 mov eax,binstart
 call launch
 mov ebp,1200
.wait_main:
 mov dword [stat_req+24],main_ok
 mov eax,80
 mov ebx,stat_req
 int 0x40
 test eax,eax
 jz .link
 mov eax,5
 mov ebx,10
 int 0x40
 dec ebp
 jnz .wait_main
 mov esi,main_timeout
 jmp finish
.link:
 mov eax,startlld
 call launch
 mov ebp,800
.wait_app:
 mov dword [stat_req+24],app
 mov eax,80
 mov ebx,stat_req
 int 0x40
 test eax,eax
 jnz .later_app
 mov eax,80
 mov ebx,read_kex
 int 0x40
 test eax,eax
 jnz .later_app
 cmp ebx,36
 jne .later_app
 cmp dword [kexhead],0x554e454d
 jne .later_app
 cmp dword [kexhead+4],0x31305445
 jne .later_app
 mov eax,[kexhead+16]
 cmp [info+32],eax
 jne .later_app
 cmp dword [info+36],0
 jne .later_app
 ; The current linker invokes the same executable once without parameters.
 mov eax,5
 mov ebx,200
 int 0x40
 mov esi,complete_kex
 call print
 mov dword [exec_req+8],match_params
 mov eax,app
 call launch
 jmp done
.later_app:
 mov eax,5
 mov ebx,15
 int 0x40
 dec ebp
 jnz .wait_app
 mov esi,app_timeout
 jmp finish
.stale:
 mov esi,stale
 jmp finish
launch:
 mov [exec_req+24],eax
 mov eax,80
 mov ebx,exec_req
 int 0x40
 test eax,eax
 jg .ok
 mov esi,failed
 jmp finish
.ok:
 ret
finish:
 call print
done:
 mov eax,-1
 int 0x40
print:
 lodsb
 test al,al
 jz .ok
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 jmp print
.ok:
 ret
align 4
stat_req: dd 5,0,0,0,info,3,0
exec_req: dd 7,0,0,0,0,3,0
stale_paths: dd minilib,libmeta,obj_ok,meta_ok,mainobj,main_ok,app,ramlib,rammeta,ramobj,0
first_steps: dd expmo,expmm,metastart,0
minilib: db '/hd0/1/MINILIB.O',0
libmeta: db '/hd0/1/libminigrep.rmeta',0
obj_ok: db '/hd0/1/MINIOBJ.OK',0
meta_ok: db '/hd0/1/MINIMETA.OK',0
main_ok: db '/hd0/1/MAINOBJ.OK',0
mainobj: db '/hd0/1/RESULT.O',0
app: db '/hd0/1/RUSTAPP.KEX',0
ramlib: db '/tmp0/1/minigrep.o',0
rammeta: db '/tmp0/1/libminigrep.rmeta',0
ramobj: db '/tmp0/1/RESULT.O',0
expmo: db '/hd0/1/EXPMO.KEX',0
expmm: db '/hd0/1/EXPMM.KEX',0
expobj: db '/hd0/1/EXPMAIN.KEX',0
startlld: db '/hd0/1/STARTLLD.KEX',0
metastart: db '/hd0/1/METAOBJ.KEX',0
binstart: db '/hd0/1/BINSTART.KEX',0
read_kex: dd 0,0,0,36,kexhead,3,app
match_params: db 'needle "/hd0/1/Текст с пробелами.txt"',0
complete_kex: db 'NATIVE MINIGREP: COMPLETE KEX',10,0
app_timeout: db 'MINIGREP BUILD: NO COMPLETE KEX',10,0
stale: db 'STALE DISK',10,0
timeout: db 'MINIGREP BUILD: NO LIBRARY OUTPUT',10,0
main_timeout: db 'MINIGREP BUILD: NO MAIN OBJECT',10,0
failed: db 'MINIGREP BUILD: COULD NOT START HELPER',10,0
lib_ready: db 'MINIGREP BUILD: LIBRARY READY',10,0
image_end:
info: rb 128
kexhead: rb 36
rb 4096
mem_end:
