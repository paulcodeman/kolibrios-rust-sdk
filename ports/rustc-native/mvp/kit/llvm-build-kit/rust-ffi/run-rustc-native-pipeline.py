"""Run upstream rustc itself from a fresh disk in KolibriOS."""
import json, os, shutil, subprocess as sp, sys, tempfile, time
from pathlib import Path
if len(sys.argv) not in (5,6):
    raise SystemExit("usage: run-rustc-object-gate.py compiler.kex native-qemu-fixtures-dir output-directory version|good|bad [sidecar-binary]")
kex, base, out = [Path(p).resolve() for p in sys.argv[1:4]]
mode=sys.argv[4]
sidecar=Path(sys.argv[5]).resolve() if len(sys.argv)==6 else None
assert mode in ("version","good","bad")
assert kex.stat().st_size <= 16*1024*1024
work = Path(__file__).resolve().parent.parent.parent
fixture=Path(__file__).resolve().parent
out.mkdir(parents=True, exist_ok=False)
assert not (out / 'RESULT.O').exists(), 'refusing stale output'
tools = base/'qemu/usr/bin'
with tempfile.TemporaryDirectory(prefix='kos-x86-gate-', dir=work) as temporary:
    temp=Path(temporary)
    fd=temp/'boot.img'
    template=(base/'short.img').read_bytes()
    fd.write_bytes(template)
    iso=(base/'short.iso').read_bytes()
    assert iso.count(template)==1
    pars=sp.check_output([tools/'mtype','-i',fd,'::SETTINGS/AUTORUN.DAT']).splitlines()
    autorun=temp/'autorun.dat'
    autorun.write_bytes(b'\r\n'.join(x for x in pars if not x.startswith((b'/SYS/ESKIN',b'/SYS/TITLE.KEX'))) +
        b'\r\n/SYS/DEVELOP/BOARD "" 100\r\n/SYS/STARTDRV.KEX "" 0\r\n')
    ram=os.environ.get('KOS_RAM_OBJECT_PROBE')=='1' and mode!='version'
    if ram:
        with autorun.open('ab') as f:
            f.write(b'/SYS/EXPOBJ.KEX "" 0\r\n')
        sp.run([tools/'mcopy','-i',fd,'-o',fixture/'export-object.kex','::EXPOBJ.KEX'],check=True)
    with autorun.open('ab') as f:
        f.write(b'/SYS/STARTLLD.KEX "" 0\r\n')
    sp.run([tools/'mcopy','-i',fd,'-o',fixture/'launch-native-linker.kex','::STARTLLD.KEX'],check=True)
    builtin=os.environ.get('KOS_BUILTIN_TARGET_PROBE')=='1' and mode!='version'
    launcher=fixture/(f'launch-{mode}-ram.kex' if ram else f'launch-{mode}-builtin.kex' if builtin else f'launch-{mode}.kex')
    for src,dst in [(autorun,'::SETTINGS/AUTORUN.DAT'),(base/'darknight.skn','::DEFAULT.SKN'),
                    (launcher,'::STARTDRV.KEX')]:
        sp.run([tools/'mcopy','-i',fd,'-o',src,dst],check=True)
    boot=temp/'boot.iso'
    boot.write_bytes(iso.replace(template,fd.read_bytes(),1))
    del iso
    disk=temp/'fixture.img'
    source_disk=Path(os.environ['KOS_FIXTURE_IMAGE']).resolve() if 'KOS_FIXTURE_IMAGE' in os.environ else work/'driver-fixture.img'
    sp.run(['cp','--sparse=always','--',source_disk,disk],check=True)
    vol=f'{disk}@@1048576'
    assert sp.run([tools/'mtype','-i',vol,'::RESULT.O'],capture_output=True).returncode
    assert sp.run([tools/'mtype','-i',vol,'::RUSTAPP.KEX'],capture_output=True).returncode
    for override,name in [('KOS_NATIVE_PIPELINE_LINKER','LINKIT.KEX'),
                          ('KOS_NATIVE_ENTRY','ENTRY.O'),
                          ('KOS_NATIVE_SCRIPT','RUSTAPP.LD')]:
        sp.run([tools/'mcopy','-i',vol,'-o',Path(os.environ[override]).resolve(),'::'+name],check=True)

    sp.run([tools/'mcopy','-i',vol,'-o',kex,'::RUSTC.KEX'],check=True)
    if sidecar is not None:
        sp.run([tools/'mcopy','-i',vol,'-o',sidecar,'::RUSTC.BIN'],check=True)

    if mode != 'version':
        source = fixture/f'codegen-{mode}.rs'
        if os.environ.get('KOS_NO_CORE_PROBE')=='1':
            source = fixture/('test-nocore-rustc.rs' if mode=='good' else 'test-nocore-bad.rs')
        sp.run([tools/'mcopy','-i',vol,'-o',source,f'::{mode.upper()}.RS'],check=True)

    env=os.environ.copy()
    env['LD_LIBRARY_PATH']=str(base/'qemu/usr/lib/x86_64-linux-gnu')
    vm=sp.Popen([tools/'qemu-system-i386','-machine','pc,accel=tcg','-m','512',
        '-bios',base/'qemu/usr/share/seabios/bios-256k.bin','-L',base/'bios',
        '-nic','none','-vga','std','-display','none','-boot','d','-drive',
        f'file={boot},format=raw,media=cdrom,if=ide,index=2,readonly=on',
        '-drive',f'file={disk},format=raw,if=ide,index=0,cache=directsync',
        '-monitor','none','-qmp','stdio'],
        stdin=sp.PIPE,stdout=sp.PIPE,text=True,env=env)
    def send(command, **opts):
        vm.stdin.write(json.dumps({'execute':command,'id':command,'arguments':opts})+'\n')
        vm.stdin.flush()
        while True:
            line=vm.stdout.readline()
            if not line:
                raise RuntimeError(f'guest closed during {command}')
            r=json.loads(line)
            if r.get('id')==command:
                if 'error' in r:
                    raise RuntimeError(r)
                return r.get('return')
    try:
        assert 'QMP' in json.loads(vm.stdout.readline())
        send('qmp_capabilities')
        time.sleep(int(os.environ.get("KOS_CAPTURE_SECONDS", "30")))
        send('screendump',filename=str(out/'codegen.ppm'))
        send('quit')
        vm.wait(timeout=10)
    finally:
        if vm.poll() is None:
            vm.terminate()
            vm.wait(timeout=10)
    if mode=='good':
        sp.run([tools/'mcopy','-i',vol,'::RESULT.O',out/'RESULT.O'],check=True)
        sp.run([tools/'mcopy','-i',vol,'::RUSTAPP.KEX',out/'RUSTAPP.KEX'],check=True)

    else:
        assert sp.run([tools/'mtype','-i',vol,'::RESULT.O'],capture_output=True).returncode
        assert sp.run([tools/'mtype','-i',vol,'::RUSTAPP.KEX'],capture_output=True).returncode
if mode!='good':
    p=out/'codegen.ppm'
    # Capture alone isn't enough; require a visible positive version or exact Rust diagnostic.
    crop=out/'board.png'
    sp.run(['convert',p,'-crop','400x350+624+270','-resize','800x700',crop],check=True)
    shot=sp.check_output(['tesseract',crop,'stdout','--psm','6'],text=True,stderr=sp.DEVNULL)
    print(shot)
    if mode=='version':
        assert 'rustc 1.' in shot.lower() and '-nightly' in shot and 'UPSTREAM DRIVER: RETURNED' in shot
    else:
        assert 'E0308' in shot or 'mismatched types' in shot.lower()
    raise SystemExit(0)
p=(out/'RESULT.O').read_bytes()
assert p[:7]==b'\x7fELF\x01\x01\x01' and p[16:20]==b'\x01\x00\x03\x00'
symbols=sp.check_output(['readelf','-sW',out/'RESULT.O'],text=True)
assert any('FUNC' in line and line.split()[-1]=='kolibri_rustc_add' and
           int(line.split()[2])>0 for line in symbols.splitlines() if 'kolibri_rustc_add' in line)
print(sp.check_output(['objdump','-dr',out/'RESULT.O'],text=True))

p=out/'codegen.ppm'
crop=out/'board.png'
sp.run(['convert',p,'-crop','400x350+624+270','-resize','800x700',crop],check=True)
shot=sp.check_output(['tesseract',crop,'stdout','--psm','6'],text=True,stderr=sp.DEVNULL)
print(shot)
assert 'GUEST RUST NATIVE LINK: PASS' in shot, shot
assert 'GUEST RUST OBJECT EXECUTION: PASS' in shot, shot
app=(out/'RUSTAPP.KEX').read_bytes()
assert app[:8]==b'MENUET01'
print('Fresh native build, link and execute verified:',len(app),'bytes')
import re
assert not re.search(r'(?mi)^\s*(?:error\s*[:\[]|RUSTC PANIC:)',shot), shot
assert 'UPSTREAM DRIVER: RETURNED' in shot, shot
