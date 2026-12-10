#!/usr/bin/env python3
"""Extract the pinned stock floppy from the ISO and write a throwaway FAT32 MBR."""
import hashlib
from pathlib import Path
import struct
import sys

iso, out = map(Path, sys.argv[1:])
data = iso.read_bytes()
assert hashlib.sha256(data).hexdigest() == "a61cd1f42ffe76130d8b71b68044c5def7409b41c5802290252bbb8d5680f18e"
sector = 2048
primary = data[16 * sector : 17 * sector]
assert primary[:7] == b"\x01CD001\x01"
root = primary[156:190]
lba = struct.unpack_from("<I", root, 2)[0]
length = struct.unpack_from("<I", root, 10)[0]
directory = data[lba * sector : lba * sector + length]
i = 0
while i < len(directory):
    size = directory[i]
    if not size:
        i = (i // sector + 1) * sector
        continue
    entry = directory[i : i + size]
    i += size
    name = entry[33 : 33 + entry[32]].lower().split(b";", 1)[0]
    if name == b"kolibri.img":
        off = struct.unpack_from("<I", entry, 2)[0] * sector
        count = struct.unpack_from("<I", entry, 10)[0]
        floppy = data[off : off + count]
        break
else:
    raise SystemExit("kolibri.img missing from pinned ISO")
assert len(floppy) == 1_474_560
assert hashlib.sha256(floppy).hexdigest() == "88fbb9af2adf0133a66d4ba258d0f4ed5b8820a788705fc1e35d73c5df291fb2"
assert data.count(floppy) == 1
out.mkdir()
(out / "short.iso").write_bytes(data)
(out / "short.img").write_bytes(floppy)
mbr = bytearray(512)
mbr[446:462] = struct.pack("<8BII", 0x80, 0x20, 0x21, 0, 0x0C, 0xFE, 0xFF, 0xFF, 2048, 524288)
mbr[510:] = b"\x55\xaa"
(out / "fat32.mbr").write_bytes(mbr)
