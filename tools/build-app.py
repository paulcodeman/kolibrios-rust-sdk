#!/usr/bin/env python3
"""Build a Rust program for KolibriOS, Linux or Windows."""
import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess as sp
import sys
import tempfile

NIGHTLY = "nightly-2026-11-12"
REVISION = "3ef0c22cdb86ac42dc6b8f0f1ec36857daa6f2a1"
KOLIBRI = "i686-unknown-kolibrios"


def require_file(path):
    if not path.is_file():
        raise ValueError(f"Required file not found: {path}")
    return path


def rustc_version(rustc):
    return dict(line.split(": ", 1) for line in
                sp.check_output([rustc, "-vV"], encoding="utf-8").splitlines() if ": " in line)


def kolibri_configuration(kit, use_cargo):
    if not kit:
        raise ValueError("For KolibriOS, give --kit PATH to the unpacked cross compiler.")
    kit = kit.resolve()
    name = "rustc.exe" if os.name == "nt" else "rustc"
    rustc = require_file(kit / "rustc/bin" / name)
    packed = rustc_version(rustc)
    if packed.get("commit-hash") != REVISION:
        raise ValueError(f"This SDK requires a KolibriOS kit built with {NIGHTLY}.")
    if use_cargo:
        rustc = Path(sp.check_output(
            ["rustup", "which", "--toolchain", NIGHTLY, "rustc"], encoding="utf-8"
        ).strip())
        installed = rustc_version(rustc)
        if installed.get("commit-hash") != REVISION or installed.get("host") != packed.get("host"):
            raise ValueError(f"Install the matching desktop toolchain: rustup toolchain install {NIGHTLY}")
    support = kit / "kolibri"
    lib = support / f"sysroot/lib/rustlib/{KOLIBRI}/lib"
    if len(list(lib.glob("libstd-*.rlib"))) != 1:
        raise ValueError(f"Cannot find a unique KolibriOS std in {lib}")
    require_file(support / f"{KOLIBRI}.json")
    suffix = ".exe" if os.name == "nt" else ""
    lld = require_file(kit / "rustc/lib/rustlib" / packed["host"] / "bin" / f"rust-lld{suffix}")
    linker = [
        "-Clto=off", "-Clinker-flavor=ld.lld", f"-Clinker={lld}",
        "-Clink-arg=--oformat=binary", "-Clink-arg=-m", "-Clink-arg=elf_i386",
        f"-Clink-arg=-T{require_file(support / 'RUSTAPP.LD')}",
        f"-Clink-arg={require_file(support / 'ENTRY.O')}",
    ]
    return rustc, support, support / "sysroot", linker


def select_binary(cargo, manifest, requested, env):
    meta = json.loads(sp.check_output([
        *cargo, "metadata", "--no-deps", "--format-version", "1",
        "--manifest-path", manifest,
    ], cwd=manifest.parent, env=env))
    packages = meta["packages"]
    matching = [p for p in packages if Path(p["manifest_path"]).resolve() == manifest]
    if not matching:
        defaults = meta["workspace_default_members"]
        matching = [p for p in packages if p["id"] in defaults]
    choices = [(p["name"], p["id"], t["name"]) for p in matching for t in p["targets"]
               if "bin" in t["kind"] and (requested is None or t["name"] == requested)]
    if not choices:
        raise ValueError("No matching Cargo binary; check --bin and the manifest.")
    if len(choices) != 1:
        choices_text = ", ".join(sorted(f"{p}/{b}" for p, _, b in choices))
        raise ValueError(f"Choose one binary with --bin or its package Cargo.toml: {choices_text}")
    return choices[0]


def build_cargo(cargo, manifest, package, package_id, binary, target_args, linker, env):
    command = [
        *cargo, "rustc", "--manifest-path", manifest, "--package", package, "--bin", binary,
        "--release", "--locked", "--message-format=json-render-diagnostics", *target_args,
    ]
    if linker:
        command += ["--", *linker]
    outputs = set()
    with sp.Popen(command, cwd=manifest.parent, env=env, stdout=sp.PIPE,
                  encoding="utf-8", errors="replace") as proc:
        for line in proc.stdout:
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                print(line, end="")
                continue
            if msg.get("reason") == "compiler-message":
                sys.stderr.write(msg["message"].get("rendered") or "")
            if (msg.get("reason") == "compiler-artifact" and msg.get("executable")
                    and msg.get("package_id") == package_id and msg["target"]["name"] == binary
                    and "bin" in msg["target"]["kind"]):
                outputs.add(Path(msg["executable"]))
        code = proc.wait()
    if code:
        raise sp.CalledProcessError(code, command)
    if len(outputs) != 1:
        raise ValueError("Cargo did not report exactly one executable.")
    return require_file(outputs.pop())


def validate_kex(path):
    with path.open("rb") as f:
        header = f.read(36)
    length = path.stat().st_size
    if len(header) != 36 or not header.startswith(b"MENUET01"):
        raise ValueError("The linker did not produce a KolibriOS executable.")
    version, entry, end, memory, stack, _, _ = struct.unpack_from("<7I", header, 8)
    if not (version == 1 and 36 <= entry < end == length <= 16 * 1024 * 1024
            and end <= stack <= memory):
        raise ValueError("Invalid KEX layout or image exceeds the 16 MiB loader limit.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path, help="Cargo project directory, Cargo.toml, or a .rs file")
    parser.add_argument("target", choices=("kolibrios", "linux", "windows"))
    parser.add_argument("--kit", type=Path, default=os.environ.get("KOLIBRI_RUST_KIT"))
    parser.add_argument("--bin", help="Cargo binary name (required if there are multiple)")
    parser.add_argument("-o", "--output", type=Path, help="default: dist/BINARY with target extension")
    args = parser.parse_args()
    program = args.program.resolve()
    if program.is_dir():
        program /= "Cargo.toml"
    require_file(program)
    standalone = program.suffix == ".rs"
    if not standalone and program.suffix != ".toml":
        parser.error("Provide a Cargo project, its manifest or a single .rs file.")
    if standalone and args.bin:
        parser.error("--bin is only for Cargo projects.")

    env = os.environ.copy()
    cargo, rustc, linker = ["cargo"], "rustc", []
    suffix = {"windows": ".exe", "linux": "", "kolibrios": ".kex"}[args.target]
    if args.target == "kolibrios":
        rustc, support, sysroot, linker = kolibri_configuration(args.kit, use_cargo=not standalone)
        # A JSON path gives Rust a different target identity from the named tuple.
        env["RUST_TARGET_PATH"] = str(support)
        cargo = ["rustup", "run", NIGHTLY, "cargo"]
        # The target sysroot must not leak into host build scripts or proc macros.
        if not standalone:
            env["RUSTC"] = str(rustc)
            env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(["-Zunstable-options", "--sysroot", str(sysroot)])
        target_args = ["--target", KOLIBRI]
    else:
        host = rustc_version(rustc)["host"]
        platform = "-linux-" if args.target == "linux" else "-windows-"
        if platform in host:
            triple = host
        elif args.target == "windows":
            triple = "x86_64-pc-windows-gnu"
        else:
            triple = "x86_64-unknown-linux-gnu"
        target_args = ["--target", triple]

    if standalone:
        name = program.stem
    else:
        package, package_id, name = select_binary(cargo, program, args.bin, env)
    output = (args.output or Path("dist") / f"{name}{suffix}").absolute()
    if suffix and output.suffix.lower() != suffix:
        parser.error(f"Output for {args.target} must end in {suffix}.")
    if os.path.lexists(output):
        parser.error(f"Output already exists: {output}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="rust-build-", dir=output.parent) as temp:
        temp = Path(temp)
        if standalone:
            executable = temp / ("app" + suffix)
            flags = target_args
            if args.target == "kolibrios":
                flags = ["-Zunstable-options", *target_args, "--sysroot", sysroot]
            sp.run([rustc, "--edition=2024", "-O", "--crate-name", "sdk_app", *flags,
                    *linker, program, "-o", executable], check=True, env=env)
        else:
            env["CARGO_TARGET_DIR"] = str(temp / "cargo-target")
            executable = build_cargo(cargo, program, package, package_id, name,
                                     target_args, linker, env)
        if args.target == "kolibrios":
            validate_kex(executable)
        # Promote a complete executable and never replace an existing output.
        ready = temp / ("checked" + suffix)
        shutil.copy2(executable, ready)
        os.link(ready, output)
    print(f"Built {output}")


if __name__ == "__main__":
    try:
        main()
    except sp.CalledProcessError as error:
        sys.exit(f"Build failed (exit status {error.returncode}).")
    except (OSError, ValueError) as error:
        sys.exit(f"Build failed: {error}")
