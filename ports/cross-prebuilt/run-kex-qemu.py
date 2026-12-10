"""Run an already-built, unmodified KEX and read the real guest debug board."""
import json
import os
from pathlib import Path
import struct
import subprocess as sp
import sys
import tempfile
import time

fixture, start, app, out = map(Path, sys.argv[1:])
t = fixture / "qemu/usr/bin"
guest_name, expect = {
    "hello": ("HELLO.KEX", "CROSS KOLIBRI STD: PASS"),
    "root-build": ("HELLO.KEX", "KOLIBRI ROOT BUILD: PASS"),
    "scratch-dir": ("HELLO.KEX", "KOLIBRI STD SCRATCH: PASS"),
    "current-exe": ("Run with spaces.KEX", "KOLIBRI CURRENT EXE: PASS"),
}[os.environ.get("KOS_KEX_CASE", "hello")]
with tempfile.TemporaryDirectory() as tmp:
    d = Path(tmp)
    floppy, boot, disk = d / "boot.img", d / "boot.iso", d / "disk.img"
    base = (fixture / "short.img").read_bytes()
    floppy.write_bytes(base)
    autorun = sp.check_output([t/"mtype", "-i", floppy, "::SETTINGS/AUTORUN.DAT"])
    ini = d / "autorun.dat"
    ini.write_bytes(b"\r\n".join(x for x in autorun.splitlines()
                                 if not x.startswith((b"/SYS/ESKIN",b"/SYS/TITLE.KEX")))
                    + b'\r\n/SYS/DEVELOP/BOARD "" 100\r\n/SYS/START.KEX "" 0\r\n')
    sp.run([t/"mcopy", "-i", floppy, "-o", ini, "::SETTINGS/AUTORUN.DAT"], check=True)
    sp.run([t/"mcopy", "-i", floppy, "-o", start, "::START.KEX"], check=True)
    boot.write_bytes((fixture/"short.iso").read_bytes().replace(base, floppy.read_bytes(), 1))
    header = bytearray((fixture/"fat32.mbr").read_bytes())
    sectors = 131072
    struct.pack_into("<I", header, 458, sectors)
    with disk.open("wb") as f:
        f.write(header)
        f.truncate((2048 + sectors) * 512)
    vol = f"{disk}@@1048576"
    sp.run([t/"mformat", "-i", vol, "-F", "-T", str(sectors), "::"], check=True)
    sp.run([t/"mcopy", "-i", vol, app, f"::{guest_name}"], check=True)
    env = dict(os.environ, LD_LIBRARY_PATH=str(fixture/"qemu/usr/lib/x86_64-linux-gnu"))
    vm = sp.Popen([t/"qemu-system-i386", "-machine","pc,accel=tcg","-m","256",
                   "-bios",fixture/"qemu/usr/share/seabios/bios-256k.bin","-L",fixture/"bios",
                   "-nic","none","-vga","std","-display","none","-boot","d",
                   "-drive",f"file={boot},format=raw,media=cdrom,if=ide,index=2,readonly=on",
                   "-drive",f"file={disk},format=raw,if=ide,index=0",
                   "-monitor","none","-qmp","stdio"], stdin=sp.PIPE,stdout=sp.PIPE,text=True,env=env)
    def send(command, **args):
        vm.stdin.write(json.dumps({"execute":command,"id":command,"arguments":args})+"\n")
        vm.stdin.flush()
        for line in vm.stdout:
            response = json.loads(line)
            if response.get("id") == command:
                assert "error" not in response, response
                return
        raise RuntimeError(f"VM terminated before {command}")
    try:
        assert "QMP" in json.loads(vm.stdout.readline())
        send("qmp_capabilities")
        time.sleep(int(os.environ.get("KOS_CAPTURE_SECONDS", "18")))
        send("screendump", filename=str(out/"guest.ppm"))
        send("quit")
        vm.wait(timeout=10)
    finally:
        if vm.poll() is None:
            vm.terminate()
            vm.wait(timeout=10)
sp.run(["convert",out/"guest.ppm","-crop","400x365+624+270","-resize","1200x1095",out/"guest.png"],check=True)
shot=sp.check_output(["tesseract",out/"guest.png","stdout","--psm","6"],text=True,stderr=sp.DEVNULL,
                     env=dict(os.environ,OMP_THREAD_LIMIT="1"))
(out/"board.txt").write_text(shot)
print(shot)
assert expect in shot, shot
