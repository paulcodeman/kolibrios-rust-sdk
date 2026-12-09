import lzma,struct,sys
from pathlib import Path
src,dst=map(Path,sys.argv[1:])
raw=src.read_bytes()
a=lzma.compress(raw,format=lzma.FORMAT_ALONE,preset=3)
assert a[0]==0x5d and a[13]==0
b=b"KPCK"+struct.pack("<II",len(raw),1)+a[14:18][::-1]+a[18:]
assert lzma.decompress(a[:14]+b[12:16][::-1]+b[16:],format=lzma.FORMAT_ALONE)==raw
assert len(b)<=16*1024*1024,(len(b),len(raw))
dst.write_bytes(b)
print(len(raw),len(b))
