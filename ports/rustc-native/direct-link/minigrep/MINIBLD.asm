; Native rustc is the only builder. This test coordinates two processes,
; exports their fresh artifacts and starts the executable with actual args.
use32
org 0
if defined DRIVER_CLI | defined MISSING_CRATE
 CAPTURE_TEST = 1
end if
db 'MENUET01'
dd 1,start,image,mem,mem,0,0
start:
 cld
 call init_status
 if defined DRIVER_CLI
  mov eax,cli_probe
  mov edx,no_args
  call launch_wait
  test eax,eax
  jnz fail
  ; Use the raw kernel launcher: Command intentionally requires UTF-8.
  mov dword [capture_mode],1
  mov eax,compiler
  mov edx,no_args
  call launch_wait
  cmp eax,1
  jne fail
  mov edi,good_mark
  mov esi,cli_ok
  jmp finish
 end if
 if defined DNS_FIXTURE
 mov eax,ram_app
 call stat_path
 cmp eax,5
 jne fail
 mov eax,bin_args
 ; Run the native compiler and wait for its authenticated exit frame.
 mov eax,compiler
 mov edx,bin_args
 call launch_wait
 test eax,eax
 jnz fail
 mov eax,ram_app
 call stat_path
 test eax,eax
 jnz fail
 mov eax,ram_app
 mov edx,disk_app
 xor ecx,ecx
 call export_file
 mov edi,good_mark
 mov esi,success
 jmp finish
 else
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
 test eax,eax
 jnz fail
 mov eax,ram_lib
 mov edx,disk_lib
 mov ecx,1
 call export_file
 mov esi,lib_ok
 call trace

 if defined MISSING_CRATE
  mov dword [capture_mode],1
 end if
 mov eax,compiler
 mov edx,bin_args
 call launch_wait
 mov [build_status],eax
 mov eax,ram_app
 call stat_path
 cmp eax,5
 je .absent
 test eax,eax
 jnz fail
 cmp dword [build_status],0
 jne fail
 mov eax,ram_app
 mov edx,disk_app
 xor ecx,ecx
 call export_file
 mov esi,app_ok
 call trace
 mov eax,ram_app
 mov edx,query
 call launch_wait
 test eax,eax
 jnz fail
 mov edi,good_mark
 mov esi,success
 jmp finish
.absent:
 cmp dword [build_status],1
 jne fail
 if defined MISSING_CRATE
  ; The matching diagnostic came from the launched rustc's own stderr.
  mov eax,80
  mov ebx,diag_req
  int 0x40
  test eax,eax
  jnz fail
  cmp ebx,[diag_size]
  jne fail
 end if
 mov edi,missing_mark
 mov esi,missing
 jmp finish
 end if
fail:
 mov edi,fail_mark
 mov esi,failure
finish:
 mov [done_req+16],edi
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
; Register a private mailbox for the SDK's standard child exit frames.
init_status:
 mov eax,9
 mov ebx,info
 mov ecx,-1
 int 0x40
 cmp eax,-1
 je fail
 mov eax,[info+30]
 test eax,eax
 jz fail
 mov edi,status_pid
 mov ecx,8
.hex:
 rol eax,4
 mov edx,eax
 and edx,15
 mov dl,[hex+edx]
 mov [edi],dl
 inc edi
 loop .hex
 mov eax,60
 mov ebx,1
 mov ecx,inbox
 mov edx,inbox_end-inbox
 int 0x40
 test eax,eax
 jnz fail
 ret
launch_wait:
 mov [launch_req+24],eax
 mov esi,edx
 mov edi,payload
 mov ecx,args_end-payload
.copy:
 lodsb
 stosb
 test al,al
 jz .launch
 loop .copy
 jmp fail
.launch:
 if defined CAPTURE_TEST
  cmp dword [capture_mode],0
  je .ordinary
  mov eax,[status_pid]
  mov [capture_pid],eax
  mov eax,[status_pid+4]
  mov [capture_pid+4],eax
  if defined MISSING_CRATE
   mov esi,payload
   mov edi,capture_payload
   mov ecx,256-(capture_payload-capture_args)
   rep movsb
  end if
  mov dword [launch_req+8],capture_args
  jmp .request
.ordinary:
 end if
 mov dword [launch_req+8],status_args
.request:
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
 if defined CAPTURE_TEST
  cmp dword [capture_mode],0
  jne check_diagnostic
 end if
 ; Require exactly one status frame from the child. Disappearance is not success.
 mov dword [inbox],1
 mov ecx,[inbox+4]
 mov edx,[inbox+8]
 mov ebx,[inbox+12]
 mov esi,[inbox+16]
 mov eax,[inbox+20]
 mov dword [inbox+4],8
 mov dword [inbox],0
 cmp ecx,24
 jne fail
 cmp edx,[child]
 jne fail
 cmp ebx,8
 jne fail
 cmp esi,0x5354534B
 jne fail
 ret
if defined CAPTURE_TEST
; Parse the retired child's captured diagnostic. A torn screenshot or
; missing stderr must not decide whether rustc handled the argument correctly.
check_diagnostic:
 mov dword [inbox],1
 mov ebp,[inbox+4]
 cmp ebp,24
 jb fail
 cmp ebp,inbox_end-inbox
 ja fail
 test ebp,3
 jnz fail
 add ebp,inbox
 mov esi,inbox+8
 mov edi,diag
.next:
 mov ecx,ebp
 sub ecx,esi
 cmp ecx,16
 jb fail
 mov eax,[child]
 cmp [esi],eax
 jne fail
 mov ebx,[esi+4]
 test ebx,3
 jnz fail
 cmp ebx,8
 jb fail
 sub ecx,8
 cmp ebx,ecx
 ja fail
 cmp dword [esi+8],0x5354534B
 je .status
 cmp dword [esi+8],'KERR'
 jne fail
 mov ecx,[esi+12]
 test ecx,ecx
 jz fail
 cmp ecx,256
 ja fail
 lea eax,[ecx+3]
 and eax,-4
 add eax,8
 cmp eax,ebx
 jne fail
 lea eax,[edi+ecx]
 cmp eax,diag_end
 ja fail
 lea ebx,[esi+ebx+8]
 add esi,16
 rep movsb
 mov esi,ebx
 jmp .next
.status:
 cmp ebx,8
 jne fail
 lea eax,[esi+16]
 cmp eax,ebp
 jne fail
 cmp dword [esi+12],1
 jne fail
 if defined MISSING_CRATE
  mov eax,edi
  sub eax,diag
  mov [diag_size],eax
 end if
 mov edx,edi
 sub edx,diagnostic_end-diagnostic
 mov ebx,diag
.scan:
 cmp ebx,edx
 ja fail
 mov esi,ebx
 mov edi,diagnostic
 mov ecx,diagnostic_end-diagnostic
 repe cmpsb
 je .found
 inc ebx
 jmp .scan
.found:
 mov dword [inbox+4],8
 mov dword [inbox],0
 mov eax,1
 ret
end if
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
done_req: dd 2,0,0,4,0,3,done_path
check_paths: dd ram_lib,ram_app,disk_lib,disk_app,done_path,0
compiler: db '/hd0/1/RUSTC.KEX',0
if defined DRIVER_CLI
cli_probe: db '/hd0/1/DRVCLI.KEX',0
no_args: db 0
cli_ok: db 'UPSTREAM RAW ARGV: PASS',10,0
diagnostic: db 'argument 1 is not valid Unicode'
diagnostic_end:
end if
if defined MISSING_CRATE
diagnostic: db 'libabsent.rlib'
diagnostic_end:
diag_req: dd 2,0,0
diag_size: dd 0
          dd diag,3,diag_path
diag_path: db '/hd0/1/MISSING.ERR',0
end if
lib_args: db '@/hd0/1/MINILIB.ARG',0
if defined DNS_FIXTURE
bin_args: db '@/hd0/1/DNSGUEST.ARG',0
else
bin_args: db '@/hd0/1/MINIMAIN.ARG',0
end if
ram_lib: db '/tmp0/1/libminigrep.rlib',0
if defined DNS_FIXTURE
ram_app: db '/tmp0/1/DNSGUEST.KEX',0
else
ram_app: db '/tmp0/1/MINIGREP.KEX',0
end if
disk_lib: db '/hd0/1/MINIGREP.RLB',0
if defined DNS_FIXTURE
disk_app: db '/hd0/1/DNSGUEST.KEX',0
else
disk_app: db '/hd0/1/MINIGREP.KEX',0
end if
done_path: db '/hd0/1/DONE.OK',0
good_mark: db 'GOOD'
missing_mark: db 'MISS'
fail_mark: db 'FAIL'
hex: db '0123456789abcdef'
if defined CAPTURE_TEST
capture_args: db '--capture-status='
capture_pid: db '00000000 '
 if defined MISSING_CRATE
capture_payload: times (256-($-capture_args)) db 0
 else
 db 0xFF,0
 end if
end if
status_args: db '--status='
status_pid: db '00000000 '
payload: times (256-($-status_args)) db 0
args_end:
query: db 'needle "/hd0/1/Текст с пробелами.txt"',0
lib_ok: db 'MINI NATIVE RLIB: PASS',10,0
app_ok: db 'MINI DIRECT KEX: PASS',10,0
if defined DNS_FIXTURE
success: db 'NATIVE DNS BUILD: PASS',10,0
else
success: db 'MINI GUEST RUN: DONE',10,0
end if
missing: db 'MINI DIRECT KEX: ABSENT',10,0
failure: db 'MINI DRIVER: FAIL',10,0
align 4
inbox: dd 0,8
if defined CAPTURE_TEST
        times 1022 dd 0
else
        times 62 dd 0
end if
inbox_end:
image:
if defined CAPTURE_TEST
capture_mode: rd 1
diag: rb 2048
diag_end:
end if
build_status: rd 1
child: rd 1
kind: rd 1
info: rb 1024
buf: rb 2097152
rb 4096
mem:
