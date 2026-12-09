#!/usr/bin/env python3
"""Check host FASM failure handling and an independent application on Windows/Linux."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
PYTHON = Path(sys.executable)

def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)

def test_fasm(work):
    project = work / "host build script"
    project.mkdir()
    shutil.copytree(ROOT / "src", project / "src")
    binary = project / ("build-script.exe" if os.name == "nt" else "build-script")
    run("rustc", "--edition=2021", ROOT / "build.rs", "-o", binary, cwd=ROOT)
    out = work / "assembly output"
    out.mkdir()
    env = dict(os.environ, OUT_DIR=str(out))
    link_line = "cargo:rustc-link-search="
    good = run(binary, cwd=project, env=env, stdout=subprocess.PIPE, text=True)
    lib = out / "libsyscalls.a"
    previous = lib.read_bytes()
    assert previous.startswith(b"\x7fELF") and link_line in good.stdout
    source = project / "src" / "syscalls.S"
    source_bytes = source.read_bytes()
    source.write_bytes(source_bytes + b"\nintentional invalid assembly\n")
    bad = subprocess.run([binary], cwd=project, env=env, capture_output=True, text=True)
    assert bad.returncode != 0, bad
    assert "fasm failed on" in bad.stderr and link_line not in bad.stdout, bad
    assert not lib.exists(), "an old object survived a failed FASM run"
    source.write_bytes(source_bytes)
    missing = subprocess.run([binary], cwd=project,
                             env=dict(env, FASM=str(work / "absent-fasm.exe")),
                             capture_output=True, text=True)
    assert missing.returncode != 0 and "could not launch fasm" in missing.stderr, missing
    assert link_line not in missing.stdout, missing
    run(binary, cwd=project, env=env)
    assert lib.read_bytes() == previous
    print("Host FASM: success, failure without stale output, missing tool, and recovery passed.")

def test_downstream(work):
    project = work / "separate Cargo app"
    project.mkdir()
    (project / "src").mkdir()
    shutil.copytree(ROOT / ".cargo", project / ".cargo")
    for name in ("i686-kolibri.json", "link.x", "rust-toolchain.toml"):
        shutil.copyfile(ROOT / name, project / name)
    # A real path dependency, without symlink privileges on Windows.
    dependency = json.dumps(ROOT.as_posix(), ensure_ascii=False)
    (project / "Cargo.toml").write_text(f"""
[package]
name = "hello-kolibri"
version = "0.1.0"
edition = "2021"
[dependencies]
kos = {{ path = {dependency} }}
[profile.dev]
panic = "abort"
[profile.release]
panic = "abort"
""", encoding="utf-8")
    (project / "src" / "main.rs").write_text(r'''
#![no_std]
#![no_main]
use kos::system::debug_write;
#[no_mangle]
pub extern "C" fn kol_main() {
    debug_write("Hello from a separate Cargo app!\n");
}
''', encoding="utf-8")
    run(PYTHON, ROOT / "tools" / "build_kex.py", "--bin", "hello-kolibri", cwd=project)
    binary = project / "target" / "kex" / "hello-kolibri.kex"
    assert binary.read_bytes().startswith(b"MENUET01")
    print("Downstream Cargo app: validated hello-kolibri.kex.")

if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="Kolibri SDK ") as temp:
        work = Path(temp)
        test_fasm(work)
        test_downstream(work)
