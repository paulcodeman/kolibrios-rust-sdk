use32
org 0
db 'MENUET01'
dd 1,start,image,mem,mem,0,0
start:
 cld
 if defined RELOCATED_FLAT | defined RELOCATED_BIN
  ; A child inherits this working directory, distinct from both install paths.
  mov eax,30
  mov ebx,4
  mov ecx,other_cwd
  mov esi,3
  int 0x40
  mov eax,30
  mov ebx,5
  mov ecx,buf
  mov edx,512
  mov esi,3
  int 0x40
  cmp eax,8
  jne fail
  cmp dword [buf],'/tmp'
  jne fail
  cmp dword [buf+4],'0/1'
  jne fail
 end if
 if STALE = 1
  mov eax,80
  mov ebx,make_stale
  int 0x40
  test eax,eax
  jne fail
 end if
 mov eax,80
 mov ebx,launch
 int 0x40
 test eax,eax
 jle fail
 mov [child],eax
 mov ebp,1800
.wait:
 mov eax,18
 mov ebx,21
 mov ecx,[child]
 int 0x40
 test eax,eax
 jz .collect
 mov eax,5
 mov ebx,10
 int 0x40
 dec ebp
 jnz .wait
 jmp fail
.collect:
 mov eax,80
 mov ebx,read
 int 0x40
 if STALE = 1
  test eax,eax
  jz .stale_read
  cmp eax,6
  jne fail
 .stale_read:
  cmp ebx,8
  jne fail
  cmp dword [buf],'STAL'
  jne fail
  cmp dword [buf+4],'E OK'
  jne fail
  mov esi,stale_success
 else if GOOD = 0
  cmp eax,5
  jne fail
  mov esi,absent
 else
  test eax,eax
  jz .valid_read
  cmp eax,6
 .valid_read:
  jne fail
  cmp ebx,36
  jbe fail
  cmp dword [buf],'MENU'
  jne fail
  cmp dword [buf+4],'ET01'
  jne fail
  cmp ebx,[buf+16]
  jne fail
  mov [export+12],ebx
  mov eax,80
  mov ebx,export
  int 0x40
  test eax,eax
  jnz fail
  cmp ebx,[export+12]
  jne fail
  mov eax,80
  mov ebx,run
  int 0x40
  test eax,eax
  jle fail
  mov esi,success
 end if
 jmp finish
fail:
 mov esi,failed
finish:
 lodsb
 test al,al
 jz .exit
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 jmp finish
.exit:
 mov eax,-1
 int 0x40
align 4
launch: dd 7,0,params,0,0,3,rustc
run: dd 7,0,0,0,0,3,kex
export: dd 2,0,0,0,buf,3,artifact
read: dd 0,0,0,2097152,buf,3,kex
make_stale: dd 2,0,0,8,sentinel,3,kex
other_cwd: db '/tmp0/1',0
rustc:
 if defined RELOCATED_FLAT
  db '/hd0/1/Portable Rust/RUSTC.KEX',0
 else if defined RELOCATED_BIN
  db '/hd0/1/Portable Rust/BIN/RUSTC.KEX',0
 else
  db '/hd0/1/RUSTC.KEX',0
 end if
kex: db '/tmp0/1/NEWAPP.KEX',0
artifact: db '/hd0/1/NEWAPP.KEX',0
; Exercise one quoted response-file argument with spaces in the filename.
params: db '"@/hd0/1/BUILD JOB.ARG"',0
success: db 'DIRECT KEX EXPORT: PASS',10,0
absent: db 'DIRECT KEX ABSENT: PASS',10,0
stale_success: db 'DIRECT KEX STALE: PASS',10,0
failed: db 'DIRECT KEX TEST: FAIL',10,0
sentinel: db 'STALE OK'
image:
child: rd 1
buf: rb 2097152
rb 4096
mem:
