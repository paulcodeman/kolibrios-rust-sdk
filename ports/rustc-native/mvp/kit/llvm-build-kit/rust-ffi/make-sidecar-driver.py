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
payload_path: db '/hd0/1/RUSTC.BIN',0
error_text: db 'RUSTC LOADER: could not read compiler image',10,0
file_info: times 560 db 0
end_loader:
""")
print('PAYLOAD',len(payload),'bytes; entry',hex(entry),'crc32',hex(zlib.crc32(payload)))
