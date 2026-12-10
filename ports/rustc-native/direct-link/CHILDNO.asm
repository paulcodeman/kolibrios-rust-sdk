; Non-cooperative replacement launched only in the verification fixture.
use32
org 0
db 'MENUET01'
dd 1,start,image,mem,mem,0,0
start:
 mov eax,-1
 int 0x40
image:
rb 4096
mem:
