"""Compile the same example sources for the current host and check their behavior."""
from pathlib import Path
import os
import subprocess as sp
import tempfile

root = Path(__file__).resolve().parents[1]
env = dict(os.environ, LC_ALL="C")
suffix = ".exe" if os.name == "nt" else ""
with tempfile.TemporaryDirectory(prefix="rust port examples ") as directory:
    work = Path(directory)
    source = work / "Sample Data.txt"
    source.write_bytes(b"alpha beta\nthree\r\n")

    def build(name, testing=False):
        result = work / (name + ("-test" if testing else "") + suffix)
        flags = ["--test"] if testing else []
        sp.run(["rustc", "--edition=2024", *flags, root / "examples" / f"{name}.rs",
                "-o", result], cwd=root, env=env, check=True)
        return result

    def check(binary, *args, data=b"", expected=()):
        result = sp.run([binary, *args], input=data, capture_output=True, timeout=10,
                        env=env, cwd=work, check=True)
        output = result.stdout.decode("utf-8").replace("\r\n", "\n")
        for value in expected:
            assert value in output, (binary, value, output)
        return result

    check(build("hello"), expected=("CROSS KOLIBRI STD: PASS",))
    check(build("console"), expected=("Hi from Rust!\n",))
    bf = build("bf")
    check(bf, data=b",.\nz\n\n", expected=("Enter BF code: z\n",))
    check(bf, data=b" " * 2048 + b"\n,.\nz\n\n", expected=("Enter BF code: z\n",))
    check(bf, data=b"[\n\n", expected=("Unmatched [",))
    hwa = build("hwa")
    check(hwa, data=b"\n\nq\n", expected=(
        "Button pressed: 0 times", "Button pressed: 1 time", "Button pressed: 2 times"))
    long = check(hwa, data=b" " * 2048 + b"\nq\n")
    assert b"Button pressed: 1 time" not in long.stdout
    check(build("dark"), data=b"\n\nq\n", expected=(
        "Current theme: Light", "Current theme: Dark"))
    fs_demo = build("fs_demo")
    check(fs_demo, source, expected=("File read OK: 18 bytes",))
    missing = check(fs_demo, work / "Missing.txt")
    assert b"File read failed" in missing.stderr
    check(build("tiny_wc"), source, expected=("Lines: 2  Words: 3  Bytes: 18",))
    for name in ("bf", "hwa", "tiny_wc"):
        check(build(name, testing=True))

print("All seven portable host examples passed.")
