#!/usr/bin/env python3
"""Build a KolibriOS Cargo project and validate its flat .kex executables."""

import argparse
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


def validate_kex(path):
    data = path.read_bytes()
    if len(data) < 36 or data[:8] != b"MENUET01":
        raise ValueError(f"{path.name}: missing MENUET01 header")
    version, entry, image, memory, stack, params, app_path = struct.unpack_from("<7I", data, 8)
    if not (version == 1 and 36 <= entry < image == len(data) <= app_path < params < stack == memory
            and params == app_path + 1024 and stack >= params + 256 + 65536 and stack % 16 == 0):
        raise ValueError(f"{path.name}: invalid entry, image, buffer or stack bounds")


def build(args):
    kind = "bin" if args.bin else "example"
    name = args.bin or args.example
    command = ["cargo", "build", "--message-format=json-render-diagnostics"]
    if not args.debug:
        command.append("--release")
    if args.locked:
        command.append("--locked")
    command.extend([f"--{kind}", name] if name else ["--examples"])
    result = subprocess.run(command, stdout=subprocess.PIPE,
                            text=True, encoding="utf-8")
    executables = {}
    for line in result.stdout.splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            print(line, file=sys.stderr)
            continue
        if event.get("reason") == "compiler-message":
            print(event.get("message", {}).get("rendered") or "", end="", file=sys.stderr)
        if (event.get("reason") == "compiler-artifact" and event.get("executable")
                and kind in event["target"]["kind"]):
            executables[event["target"]["name"]] = Path(event["executable"])
    result.check_returncode()
    if not executables or (name and name not in executables):
        raise ValueError("Cargo produced no matching executable")
    host = next(line.split(": ", 1)[1] for line in subprocess.check_output(
        ["rustc", "-vV"], encoding="utf-8").splitlines() if line.startswith("host: "))
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], encoding="utf-8").strip()
    objcopy = Path(sysroot) / "lib" / "rustlib" / host / "bin" / (
        "llvm-objcopy.exe" if os.name == "nt" else "llvm-objcopy")
    if not objcopy.is_file():
        raise ValueError("llvm-objcopy is missing; install llvm-tools-preview with rustup")
    output = Path(args.out_dir).resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".build-kex-", dir=output) as temp:
        for target, executable in sorted(executables.items()):
            if Path(target).name != target or "/" in target or "\\" in target:
                raise ValueError(f"invalid Cargo target name: {target}")
            staged = Path(temp) / (target + ".kex")
            subprocess.run([objcopy, "-O", "binary", "--strip-all", executable, staged], check=True)
            validate_kex(staged)
        for staged in sorted(Path(temp).iterdir()):
            destination = output / staged.name
            staged.replace(destination)
            print(destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--example", help="build a named Cargo example in the current project")
    target.add_argument("--bin", help="build a binary in the current Cargo project")
    parser.add_argument("--debug", action="store_true", help="use the debug profile instead of release")
    parser.add_argument("--locked", action="store_true", help="require an up-to-date Cargo.lock")
    parser.add_argument("--out-dir", default="target/kex")
    try:
        build(parser.parse_args())
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"build_kex: {error}\n")
