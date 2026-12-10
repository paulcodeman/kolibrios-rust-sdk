"""Verify a guest Rust source compiles, links and runs in stock KolibriOS."""
import json, os, struct, subprocess as sp, sys, tempfile, time
from pathlib import Path
product,b,mbr,out=map(lambda s: Path(s).resolve(),sys.argv[1:5]); mode=sys.argv[5]
out.mkdir()
relocated = mode in ("relocated-flat", "relocated-bin")
assert relocated or mode in ("good", "type-error", "link-error", "stale", "no-status", "long-response")
here=Path(__file__).resolve().parent
t=b/'qemu/usr/bin'
with tempfile.TemporaryDirectory(prefix='guest-rust-direct-', dir=os.environ.get("KOS_TMPDIR")) as tmp:
    d=Path(tmp); boot=d/'boot.iso'; floppy=d/'boot.img'; disk=d/'disk.img'
    baseimg=(b/'short.img').read_bytes(); floppy.write_bytes(baseimg)
    iso=(b/'short.iso').read_bytes(); assert iso.count(baseimg)==1
    ini=sp.check_output([t/'mtype','-i',floppy,'::SETTINGS/AUTORUN.DAT'])
    ini_path=d/'autorun.dat'
    ini_path.write_bytes(b'\r\n'.join(x for x in ini.splitlines() if not x.startswith((b'/SYS/ESKIN',b'/SYS/TITLE.KEX'))) +
        b'\r\n/SYS/DEVELOP/BOARD "" 100\r\n/SYS/TESTLINK.KEX "" 0\r\n')
    program=here/{"good":"POSITIVE.KEX","long-response":"POSITIVE.KEX","stale":"STALE.KEX","relocated-flat":"FLAT.KEX","relocated-bin":"BIN.KEX"}.get(mode, "NEGATIVE.KEX")
    for a,v in [(ini_path,'SETTINGS/AUTORUN.DAT'),(program,'TESTLINK.KEX')]:
        sp.run([t/'mcopy','-i',floppy,'-o',a,f'::{v}'],check=True)
    boot.write_bytes(iso.replace(baseimg,floppy.read_bytes(),1)); del iso
    with mbr.open('rb') as f: header=bytearray(f.read(512))
    start=struct.unpack_from('<I',header,454)[0]; assert start==2048 and header[450]==0x0C
    sectors=524288; struct.pack_into('<I',header,458,sectors)
    with disk.open('wb') as f: f.write(header); f.truncate((start+sectors)*512)
    vol=f'{disk}@@{start*512}'
    sp.run([t/'mformat','-i',vol,'-F','-T',str(sectors),'::'],check=True)
    if relocated:
        # Keep the launcher's assets at the volume root but move both compiler
        # files and the sysroot. There must be no root-level RUSTC.BIN or SYSROOT
        # for an old compiler or loader to find by accident.
        root_assets = [p for p in sorted(product.iterdir()) if p.name not in
                       ("RUSTC.KEX", "RUSTC.BIN", "SYSROOT")]
        sp.run([t/'mcopy','-s','-i',vol,'-o',*root_assets,'::'],check=True)
        installed = "::Portable Rust"
        sp.run([t/'mmd','-i',vol,installed],check=True)
        compiler_dir = installed
        if mode == "relocated-bin":
            compiler_dir += "/BIN"
            sp.run([t/'mmd','-i',vol,compiler_dir],check=True)
            tree = product/"SYSROOT"/"LIB"
        else:
            tree = product/"SYSROOT"
        sp.run([t/'mcopy','-s','-i',vol,tree,installed],check=True)
        sp.run([t/'mcopy','-i',vol,product/"RUSTC.KEX",product/"RUSTC.BIN",
                compiler_dir],check=True)
    else:
        sp.run([t/'mcopy','-s','-i',vol,'-o',*sorted(product.iterdir()),'::'],check=True)
    if mode == "no-status":
        sp.run([t/'mcopy','-i',vol,'-o',here/'CHILDNO.KEX','::KOSLD.KEX'],check=True)
    entry = "MISSING.O" if mode == "link-error" else "ENTRY.O"
    script = "/hd0/1/RUSTAPP.LD"
    if mode == "long-response":
        # These are guest FAT names, not host paths. Require the exact spelling
        # through Rust startup, the linker's response file and its filesystem.
        entry = "Вход с пробелами.o"
        script = "/hd0/1/Схема сборки.ld"
        for host, guest in [(product/'ENTRY.O', entry), (product/'RUSTAPP.LD', script.removeprefix("/hd0/1/"))]:
            sp.run([t/'mcopy','-i',vol,'-o',host,'::'+guest],check=True)
    args=[
        "-Zunstable-options","-Zcodegen-backend=llvm",
        "--target","/hd0/1/i686-unknown-kolibrios.json",
        "--sysroot","/hd0/1/SYSROOT","--edition=2024",
        "-C","opt-level=1","-C","lto=off","-C","linker-flavor=ld.lld","-C","linker=/hd0/1/KOSLD.KEX",
        "-C","link-arg=-T"+script,
        "-C","link-arg=/hd0/1/" + entry,
        "--emit=link","--crate-name","direct",
        "/hd0/1/" + ("BAD.RS" if mode=="type-error" else "HELLO.RS"),
        "-o","/tmp0/1/NEWAPP.KEX",
    ]
    if relocated:
        i = args.index("--sysroot")
        del args[i:i+2]
    if mode == "long-response":
        extra = ["-L/hd0/1/Длинный путь для линкера " + str(i) for i in range(10)]
        assert len(" ".join(extra).encode("utf-8")) > 255
        args[:0] = ["-Clink-arg=" + arg for arg in extra]
    argfile=d/"BUILD.ARG"
    argfile.write_text("\n".join(args)+"\n", encoding="utf-8")
    sp.run([t/'mcopy','-i',vol,argfile,"::BUILD JOB.ARG"],check=True)
    assert sp.run([t/'mtype','-i',vol,'::NEWAPP.KEX'],capture_output=True).returncode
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
    try:
        assert 'QMP' in json.loads(vm.stdout.readline())
        send('qmp_capabilities'); time.sleep(int(os.environ.get('KOS_CAPTURE_SECONDS','145')))
        send('screendump',filename=str(out/'board.ppm')); send('quit'); vm.wait(timeout=10)
    finally:
        if vm.poll() is None: vm.terminate();vm.wait(timeout=10)
    result=sp.run([t/'mcopy','-i',vol,'::NEWAPP.KEX',out/'NEWAPP.KEX'],capture_output=True)
    if not result.returncode:
        p=(out/'NEWAPP.KEX').read_bytes()
        assert p[:8]==b'MENUET01' and struct.unpack_from('<I',p,16)[0]==len(p)
        print(f'GUEST LINKED KEX: {len(p)} bytes')
    else:
        print('GUEST LINKED KEX: absent')

crop=out/'board.png'
sp.run(['convert',out/'board.ppm','-crop','400x365+624+270','-resize','1200x1095',crop],check=True)
ocr_env=dict(os.environ, OMP_THREAD_LIMIT="1")
shot=sp.check_output(['tesseract',crop,'stdout','--psm','6'],text=True,stderr=sp.DEVNULL,env=ocr_env)
(out/'board.txt').write_text(shot); print(shot)
if relocated or mode in ('good', 'long-response'):
    assert not result.returncode and 'DIRECT KEX EXPORT: PASS' in shot and 'NATIVE KOLIBRI STD: PASS' in shot, shot
else:
    assert result.returncode
    if mode=='stale':
        assert 'DIRECT KEX STALE: PASS' in shot and 'output already exists' in shot, shot
    else:
        assert 'DIRECT KEX ABSENT: PASS' in shot, shot
        if mode=='type-error':
            assert 'E0308' in shot or 'mismatched types' in shot, shot
        elif mode=='no-status':
            assert 'unambiguous' in shot, shot
        else:
            assert 'MISSING.O' in shot and 'KOSLD: LINK FAILED' in shot, shot
