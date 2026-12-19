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
case = os.environ.get("KOS_KEX_CASE", "hello")
guest_name, expect = {
    "native-kosld": ("HELLO.KEX", "KOSLD STOCK: PASS"),
    "hello": ("HELLO.KEX", "CROSS KOLIBRI STD: PASS"),
    "dns": ("HELLO.KEX", "KOLIBRI STD DNS ANSWERS: PASS"),
    "thread-lazy-futex": ("HELLO.KEX", "RUST LAZY FUTEX: PASS"),
    "thread-deadline": ("HELLO.KEX", "RUST FUTEX DEADLINE: PASS"),
    "thread-rw-once": ("HELLO.KEX", "RUST SHARED RW ONCE: PASS"),
    "thread-stack-registry": ("HELLO.KEX", "RUST STACK REGISTRY: PASS"),
    "thread-command-relay": ("HELLO.KEX", "RUST COMMAND WORKER RELAY: PASS"),
    "experimental-spawn-join": ("HELLO.KEX", "RUST STD SPAWN JOIN DETACH: PASS"),
    "experimental-owned-tls-stress": ("HELLO.KEX", "RUST OWNED TLS RESOURCE STRESS: PASS"),
    "experimental-foreign-slot": ("HELLO.KEX", "RUST OWNED TLS KEEPS FOREIGN SLOTS: PASS"),
    "experimental-supervised-exit": ("HELLO.KEX", "RUST SUPERVISED PROCESS EXIT: PASS"),
    "root-build": ("HELLO.KEX", "KOLIBRI ROOT BUILD: PASS"),
    "csv-app": ("HELLO.KEX", "UPSTREAM CSV GUEST: PASS"),
    "scratch-dir": ("HELLO.KEX", "KOLIBRI STD SCRATCH: PASS"),
    "current-dir": ("bin/RELATIVE.KEX", "KOLIBRI WORKING DIR: PASS"),
    "current-exe": ("Run with spaces.KEX", "KOLIBRI CURRENT EXE: PASS"),
    "app-ui": ("HELLO.KEX", "KOLIBRI APP UI: PASS"),
    "command-output": ("HELLO.KEX", "KOLIBRI COMMAND OUTPUT: PASS"),
    "process-capture": ("HELLO.KEX", "KOLIBRI PROCESS CAPTURE: PASS"),
    "process-stream": ("HELLO.KEX", "KOLIBRI PROCESS STREAM: PASS"),
    "command-spawn": ("HELLO.KEX", "KOLIBRI COMMAND SPAWN: PASS"),
    "command-context": ("HELLO.KEX", "KOLIBRI COMMAND CONTEXT: PASS"),
    "command-pipes": ("HELLO.KEX", "KOLIBRI COMMAND PIPES: PASS"),
    "file-times": ("HELLO.KEX", "KOLIBRI FILE TIMES: PASS"),
    "process-status": ("HELLO.KEX", "KOLIBRI PROCESS STATUS: PASS"),
    "wall-clock": ("HELLO.KEX", "KOLIBRI WALL CLOCK: PASS"),
}[case]
kosld_expected = (
    b"KOSLD UPSTREAM RESPONSE ARGV: PASS\n"
                      b"KOSLD BUNDLED LAYOUT: PASS\n"
    b"KOSLD DIRECT ARGV: PASS\n"
    b"KOSLD LONG ARGV: PASS\n"
    b"KOSLD STOCK: PASS\n"
)
kosld_receipt = None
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
    if case == "current-dir":
        for directory in ("bin", "project", "project/work dir", "project/work dir/данные"):
            sp.run([t/"mmd", "-i", vol, f"::{directory}"], check=True)
        for target, content in (
            ("bin/input.txt", b"executable directory"),
            ("project/work dir/input.txt", b"working directory"),
            ("project/work dir/данные/имя файла.txt", b"nested UTF-8"),
            ("project/parent.txt", b"parent directory"),
        ):
            data = d / "input.txt"
            data.write_bytes(content)
            sp.run([t/"mcopy", "-i", vol, data, f"::{target}"], check=True)
        for index in range(10):
            sp.run([t/"mcopy", "-i", vol, data,
                    f"::project/work dir/данные/page{index}.txt"], check=True)
        stream = d / "stream.bin"
        stream.write_bytes(bytes((i * 13 + (i >> 7)) & 255 for i in range(256 * 1024 + 17)))
        sp.run([t/"mcopy", "-i", vol, stream, "::project/work dir/stream.bin"], check=True)
    if case == "native-kosld":
        linker_fixture = Path(os.environ["KOS_LINKER_FIXTURE"]).resolve(strict=True)
        for name in ("KOSLD.KEX", "KEX.LD", "obj O'Brien.o", "RUSTAPP.LD", "ENTRY.O", "PAYLOAD.O"):
            sp.run([t/"mcopy", "-i", vol, linker_fixture/name, f"::{name}"], check=True)
    if case == "csv-app":
        csv_app = Path(os.environ["KOS_CSV_APP"]).resolve(strict=True)
        for source, target in (
            (csv_app, "CSV.KEX"),
            (csv_app.parent / "Русский файл.csv", "Русский файл.csv"),
            (csv_app.parent / "RAGGED.CSV", "RAGGED.CSV"),
        ):
            sp.run([t/"mcopy", "-i", vol, source, f"::{target}"], check=True)
    sp.run([t/"mcopy", "-i", vol, app, f"::{guest_name}"], check=True)
    if case == "file-times":
        sp.run([t/"mmd", "-i", vol, "::TIMEDIR"], check=True)
    env = dict(os.environ, LD_LIBRARY_PATH=str(fixture/"qemu/usr/lib/x86_64-linux-gnu"))
    extra = ["-usb", "-device", "usb-tablet"] if case == "app-ui" else []
    if case == "wall-clock":
        extra += ["-rtc", "base=2025-03-14T21:34:12,clock=vm"]
    network = ["-nic", "none"]
    if case == "dns":
        port = int(os.environ["KOS_DNS_FIXTURE_PORT"])
        if not 1 <= port <= 65535:
            raise ValueError("Invalid local DNS fixture port")
        # No SLIRP, bridge, host interface, or public DNS in this case.
        network = ["-netdev", f"socket,id=dnstest,connect=127.0.0.1:{port}",
                   "-device", "rtl8139,netdev=dnstest"]
    disk_cache = ",cache=directsync" if case == "native-kosld" else ""
    if case == "native-kosld":
        # The disk was just formatted and only fixture inputs were copied.
        stale = sp.run([t/"mtype", "-i", vol, "::KOSLD.OK"], capture_output=True)
        assert stale.returncode != 0, "pre-existing KOSLD receipt"
    vm = sp.Popen([t/"qemu-system-i386", "-machine","pc,accel=tcg","-m","256",
                   "-bios",fixture/"qemu/usr/share/seabios/bios-256k.bin","-L",fixture/"bios",
                   *network,"-vga","std","-display","none","-boot","d",
                   "-drive",f"file={boot},format=raw,media=cdrom,if=ide,index=2,readonly=on",
                   "-drive",f"file={disk},format=raw,if=ide,index=0{disk_cache}",
                   "-monitor","none","-qmp","stdio", *extra], stdin=sp.PIPE,stdout=sp.PIPE,text=True,env=env)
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
        capture_seconds = int(os.environ.get("KOS_CAPTURE_SECONDS", "18"))
        if case == "native-kosld":
            deadline = time.monotonic() + capture_seconds
            while time.monotonic() < deadline:
                probe = sp.run([t/"mtype", "-i", vol, "::KOSLD.OK"], capture_output=True)
                if probe.returncode == 0 and probe.stdout == kosld_expected:
                    break
                time.sleep(0.5)
        else:
            time.sleep(capture_seconds)
        if case == "app-ui":
            def key(code):
                send("send-key", keys=[{"type": "qcode", "data": code}])
                time.sleep(0.3)

            key("z")
            key("ret")
            time.sleep(3)
            initial = out / "guest-ui.ppm"
            send("screendump", filename=str(initial))
            with initial.open("rb") as f:
                assert f.readline().strip() == b"P6"
                width, height = map(int, f.readline().split())
            def click(x, y):
                send("input-send-event", events=[
                    {"type": "abs", "data": {"axis": "x", "value": x * 32767 // (width - 1)}},
                    {"type": "abs", "data": {"axis": "y", "value": y * 32767 // (height - 1)}},
                ])
                time.sleep(0.25)
                for down in (True, False):
                    send("input-send-event", events=[
                        {"type": "btn", "data": {"button": "left", "down": down}},
                    ])
                    time.sleep(0.3)

            # The probe's window is at (50, 50) with its button at client
            # (10, 42). Bring the debug board forward after the click:
            # console.obj intentionally keeps the finished console visible.
            click(108, 126)
            time.sleep(1)
            click(781, 10)
            time.sleep(1)
        send("screendump", filename=str(out/"guest.ppm"))
        send("quit")
        vm.wait(timeout=10)
    finally:
        if vm.poll() is None:
            vm.terminate()
            vm.wait(timeout=10)
    if case == "native-kosld":
        probe = sp.run([t/"mtype", "-i", vol, "::KOSLD.OK"], capture_output=True)
        if probe.returncode == 0:
            kosld_receipt = probe.stdout
            (out/"kosld-receipt.txt").write_bytes(kosld_receipt)
    if case == "dns":
        receipt = sp.check_output([t/"mtype", "-i", vol, "::DNSDLL.OK"])
        assert receipt == b"stock DNS: empty, servfail, unanswered, recovery pass", receipt
        (out/"dns-receipt.txt").write_bytes(receipt)
sp.run(["convert",out/"guest.ppm","-crop","400x365+624+270","-resize","1200x1095",out/"guest.png"],check=True)
shot=sp.check_output(["tesseract",out/"guest.png","stdout","--psm","6"],text=True,stderr=sp.DEVNULL,
                     env=dict(os.environ,OMP_THREAD_LIMIT="1"))
(out/"board.txt").write_text(shot)
print(shot)
if case == "native-kosld":
    assert kosld_receipt == kosld_expected, f"invalid/missing KOSLD guest receipt: {kosld_receipt!r}\n{shot}"
    print(kosld_receipt.decode("ascii"), end="")
else:
    assert expect in shot, shot
