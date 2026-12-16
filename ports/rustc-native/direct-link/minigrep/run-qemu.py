"""Verify the unmodified Rust Book minigrep through native rustc on stock KolibriOS."""
import json, os, struct, subprocess as sp, sys, tempfile, time
from pathlib import Path
def read_board(out):
    crop = out / 'board.png'
    sp.run(['convert', out/'board.ppm', '-crop', '400x365+624+270',
            '-resize', '1200x1095', crop], check=True)
    env = dict(os.environ, OMP_THREAD_LIMIT="1")
    return sp.check_output(['tesseract', crop, 'stdout', '--psm', '6'],
                           text=True, stderr=sp.DEVNULL, env=env)


def good_output_visible(shot):
    return 'Only needle wins' in shot and 'Another needle match' in shot


def wait_for_good_board(screenshot, read):
    # The file receipt can become visible before BOARD paints the terminal
    # tail. Poll the live display, but never accept the receipt as output proof.
    for attempt in range(6):
        if attempt:
            time.sleep(1)
        screenshot()
        shot = read()
        # Do not let an observed decoy disappear in a later frame.
        if 'must not print' in shot.lower() or good_output_visible(shot):
            break
    return shot


product,b,mbr,out=map(lambda s: Path(s).resolve(),sys.argv[1:5]); mode=sys.argv[5]
out.mkdir()
assert mode in ("good", "missing-crate", "driver-cli", "dns-build")
app_name = "DNSGUEST.KEX" if mode == "dns-build" else "MINIGREP.KEX"
t=b/'qemu/usr/bin'
with tempfile.TemporaryDirectory(prefix='guest-minigrep-direct-', dir=os.environ.get("KOS_TMPDIR")) as tmp:
    d=Path(tmp); boot=d/'boot.iso'; floppy=d/'boot.img'; disk=d/'disk.img'
    baseimg=(b/'short.img').read_bytes(); floppy.write_bytes(baseimg)
    iso=(b/'short.iso').read_bytes(); assert iso.count(baseimg)==1
    ini=sp.check_output([t/'mtype','-i',floppy,'::SETTINGS/AUTORUN.DAT'])
    ini_path=d/'autorun.dat'
    ini_path.write_bytes(b'\r\n'.join(x for x in ini.splitlines() if not x.startswith((b'/SYS/ESKIN',b'/SYS/TITLE.KEX'))) +
        b'\r\n/SYS/DEVELOP/BOARD "" 100\r\n/SYS/TESTLINK.KEX "" 0\r\n')
    harness = {"driver-cli": "CLIBLD.KEX", "dns-build": "DNSBLD.KEX", "missing-crate": "MISSBLD.KEX"}.get(mode, "MINIBLD.KEX")
    program=product/harness
    for a,v in [(ini_path,'SETTINGS/AUTORUN.DAT'),(program,'TESTLINK.KEX')]:
        sp.run([t/'mcopy','-i',floppy,'-o',a,f'::{v}'],check=True)
    boot.write_bytes(iso.replace(baseimg,floppy.read_bytes(),1)); del iso
    with mbr.open('rb') as f: header=bytearray(f.read(512))
    start=struct.unpack_from('<I',header,454)[0]; assert start==2048 and header[450]==0x0C
    sectors=524288; struct.pack_into('<I',header,458,sectors)
    with disk.open('wb') as f: f.write(header); f.truncate((start+sectors)*512)
    vol=f'{disk}@@{start*512}'
    sp.run([t/'mformat','-i',vol,'-F','-T',str(sectors),'::'],check=True)
    sp.run([t/'mcopy','-s','-i',vol,'-o',*sorted(product.iterdir()),'::'],check=True)
    for name in (app_name,"MINIGREP.RLB","DONE.OK","ARCHIVE.OK","LLVM.OK","MISSING.ERR"):
        assert sp.run([t/'mtype','-i',vol,'::'+name],capture_output=True).returncode, name
    if mode == "missing-crate":
        negative=d/"MINIMAIN.ARG"
        normal=(product/negative.name).read_text()
        assert normal.count("=/tmp0/1/libminigrep.rlib")==1
        negative.write_text(normal.replace("=/tmp0/1/libminigrep.rlib","=/tmp0/1/libabsent.rlib"))
        sp.run([t/'mcopy','-i',vol,'-o',negative,'::MINIMAIN.ARG'],check=True)
    env=os.environ.copy(); env['LD_LIBRARY_PATH']=str(b/'qemu/usr/lib/x86_64-linux-gnu')
    vm=sp.Popen([t/'qemu-system-i386','-machine','pc,accel=tcg','-m','512','-bios',b/'qemu/usr/share/seabios/bios-256k.bin','-L',b/'bios','-nic','none','-vga','std','-display','none','-boot','d','-drive',f'file={boot},format=raw,media=cdrom,if=ide,index=2,readonly=on','-drive',f'file={disk},format=raw,if=ide,index=0,cache=directsync','-monitor','none','-qmp','stdio'],stdin=sp.PIPE,stdout=sp.PIPE,text=True,env=env)
    def send(name, **args):
        vm.stdin.write(json.dumps({'execute':name,'id':name,'arguments':args})+'\n'); vm.stdin.flush()
        while line:=vm.stdout.readline():
            reply=json.loads(line)
            if reply.get('id')==name:
                if 'error' in reply: raise RuntimeError(reply)
                return
        raise RuntimeError(f'VM ended during {name}')
    shot = None
    try:
        assert 'QMP' in json.loads(vm.stdout.readline())
        send('qmp_capabilities')
        deadline=time.monotonic()+int(os.environ.get('KOS_CAPTURE_SECONDS','365'))
        outcome=None
        while time.monotonic()<deadline:
            time.sleep(3)
            probe=sp.run([t/'mtype','-i',vol,'::DONE.OK'],capture_output=True)
            if probe.returncode == 0 and probe.stdout in (b'GOOD', b'MISS', b'FAIL'):
                outcome = probe.stdout
                break
        def screenshot():
            send('screendump', filename=str(out/'board.ppm'))

        if mode == 'good' and outcome == b'GOOD':
            shot = wait_for_good_board(screenshot, lambda: read_board(out))
        else:
            screenshot()
        send('quit'); vm.wait(timeout=10)
    finally:
        if vm.poll() is None: vm.terminate();vm.wait(timeout=10)
    result=sp.run([t/'mcopy','-i',vol,'::'+app_name,out/app_name],capture_output=True)
    lib=sp.run([t/'mcopy','-i',vol,'::MINIGREP.RLB',out/'libminigrep.rlib'],capture_output=True)

    if mode == "missing-crate" and outcome == b'MISS':
        stderr = sp.check_output([t/'mtype','-i',vol,'::MISSING.ERR'])
        assert b'libabsent.rlib' in stderr and b'extern location' in stderr, stderr
        (out/'missing-stderr.txt').write_bytes(stderr)
        print("GUEST MISSING CRATE STDERR: PASS")

    if mode == "driver-cli" and outcome != b'GOOD':
        # Capture available evidence before the temporary disk is deleted.
        for guest_name, local_name in (
            ("CLIPHASE.TXT", "driver-cli-phase.txt"),
            ("CLIERR.TXT", "driver-cli-panic.txt"),
            ("ARCHIVE.OK", "archive-receipt.txt"),
            ("LLVM.OK", "native-llvm-fatal-receipt.txt"),
        ):
            probe = sp.run([t/'mtype', '-i', vol, '::'+guest_name], capture_output=True)
            if probe.returncode == 0:
                (out/local_name).write_bytes(probe.stdout)

    if mode == "driver-cli" and outcome == b'GOOD':
        receipt = sp.check_output([t/'mtype','-i',vol,'::ARCHIVE.OK'])
        assert receipt == b'GUEST ARCHIVE PUBLICATION: PASS\n', receipt
        (out/'archive-receipt.txt').write_bytes(receipt)
        print(receipt.decode("ascii").strip())
        fatal = sp.check_output([t/'mtype','-i',vol,'::LLVM.OK'])
        assert fatal == b'GUEST NATIVE LLVM FATAL: PASS\n', fatal
        (out/'native-llvm-fatal-receipt.txt').write_bytes(fatal)
        print(fatal.decode("ascii").strip())

if mode == "dns-build" and outcome == b'GOOD':
    assert result.returncode == 0, result.stderr
    program = (out/app_name).read_bytes()
    assert len(program) >= 36 and program[:8] == b'MENUET01'
    assert struct.unpack_from('<I', program, 16)[0] == len(program)
    print(f"NATIVE DNS KEX BUILT IN KOLIBRIOS: {len(program)} bytes")
    sys.exit(0)

if mode == "driver-cli" and outcome == b'GOOD':
    assert result.returncode and lib.returncode, "CLI probes must not produce build artifacts"
    print("GUEST DRIVER CLI: PASS (status, streams, help, sysroot, raw Unicode, quoted Cyrillic linker operands, no overwrite and actual LLD diagnostic)")
    sys.exit(0)

if shot is None:
    shot = read_board(out)
(out/'board.txt').write_text(shot); print(shot)
if mode == 'driver-cli':
    raise AssertionError(f"driver CLI assertions failed: {outcome!r}")
if mode == "dns-build":
    raise AssertionError(f"native DNS build failed: {outcome!r}")
expected = b'MISS' if mode == "missing-crate" else b'GOOD'
assert outcome == expected, f"guest outcome {outcome!r}, expected {expected!r}:\n{shot}"
print(f'GUEST VERDICT: {outcome.decode("ascii")}')
assert not lib.returncode, lib.stderr
if mode == 'good':
    assert 'MINI NATIVE RLIB: PASS' in shot, shot
archive=(out/'libminigrep.rlib').read_bytes()
assert archive.startswith(b'!<arch>\n')
assert len(archive)>36
print(f'GUEST RLIB: {len(archive)} bytes')
if mode=='good':
    # GOOD already proves that the freshly built KEX was launched and sent
    # status zero from its own PID. The duplicate DONE trace can be clipped.
    assert not result.returncode and 'MINI DIRECT KEX: PASS' in shot, shot
    p=(out/'MINIGREP.KEX').read_bytes()
    assert p[:8]==b'MENUET01' and struct.unpack_from('<I',p,16)[0]==len(p)
    assert good_output_visible(shot), shot
    # The cooperative linker writes into rustc's capture, not the debug board.
    assert 'must not print' not in shot.lower(), shot
    print(f'GUEST LINKED KEX: {len(p)} bytes')
else:
    assert result.returncode, 'negative build produced an executable'
    print('GUEST LINKED KEX: absent')
