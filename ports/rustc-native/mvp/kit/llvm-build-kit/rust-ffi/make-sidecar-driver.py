"""Generate a small standard MENUET01 loader plus the compiler bytes it reads."""
from pathlib import Path
import struct
import sys
import zlib

raw, out = map(Path, sys.argv[1:])
buf=raw.read_bytes()
magic,version,entry,image_end,memory,stack,params,path = struct.unpack_from('<8s7I',buf)
assert magic==b'MENUET01' and version==1
start=0x10000
assert start<=entry<image_end<=len(buf)<path<params<stack<=memory<0x30000000
payload=memoryview(buf)[start:len(buf)]
out.mkdir(parents=True,exist_ok=False)
(out/'RUSTC.BIN').write_bytes(payload)
(out/'rustc-loader.asm').write_text(f"""
use32
org 0
db 'MENUET01'
dd 1, start_loader, end_loader, {memory}, {stack}, {params}, {path}
start_loader:
 cld
 ; The kernel wrote the loader's absolute pathname to the KEX path buffer.
 ; Locate the sidecar beside this executable, not on a specific disk.
 mov esi, {path}
 mov ecx, {params - path}
 mov edi, payload_path
 xor ebp, ebp
 cmp byte [esi], '/'
 jne read_error
 ; An optional function-80 UTF-8 marker is not part of the filename.
 cmp byte [esi+1], 3
 jne .copy
 add esi, 2
 sub ecx, 2
 cmp byte [esi], '/'
 je .copy
 mov al, '/'
 stosb
 mov ebp, edi
.copy:
 test ecx, ecx
 jz read_error
 dec ecx
 lodsb
 test al, al
 jz .copy_end
 stosb
 cmp al, '/'
 jne .copy
 mov ebp, edi
 jmp .copy
.copy_end:
 test ebp, ebp
 jz read_error
 cmp ebp, edi
 je read_error
 mov edi, ebp
 mov esi, payload_basename
 mov ecx, payload_basename_end - payload_basename
 rep movsb
 ; Query the exact size before reading the independently shipped image.
 mov eax, 80
 mov ebx, info_request
 int 0x40
 test eax,eax
 jnz read_error
 cmp dword [file_info+32], {len(payload)}
 jne read_error
 cmp dword [file_info+36], 0
 jne read_error

load_chunk:
 mov ecx, {len(payload)}
 sub ecx, [request+4]
 jbe launch
 cmp ecx, 1024*1024
 jbe .amount
 mov ecx, 1024*1024
.amount:
 mov [request+12],ecx
 mov eax,80
 mov ebx,request
 int 0x40
 test eax,eax
 jnz read_error
 cmp ebx,[request+12]
 jne read_error
 add [request+4],ebx
 add [request+16],ebx
 jmp load_chunk
launch:
 ; Only jump after copying the entire known-good companion.
 mov eax, {entry}
 jmp eax
read_error:
 mov esi, error_text
.next:
 lodsb
 test al,al
 jz .quit
 mov cl,al
 mov eax,63
 mov ebx,1
 int 0x40
 jmp .next
.quit:
 mov eax,-1
 int 0x40
align 4
request: dd 0,0,0,0,{start}
 dd 3
 dd payload_path
info_request: dd 5,0,0,0,file_info
 dd 3
 dd payload_path
payload_basename: db 'RUSTC.BIN',0
payload_basename_end:
payload_path: times {params - path + 16} db 0
error_text: db 'RUSTC LOADER: could not read compiler image',10,0
file_info: times 560 db 0
end_loader:
""")
print('PAYLOAD',len(payload),'bytes; entry',hex(entry),'crc32',hex(zlib.crc32(payload)))
