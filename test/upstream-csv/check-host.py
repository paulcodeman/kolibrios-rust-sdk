"""Check the ordinary native desktop build before running its KEX."""
from pathlib import Path
import subprocess
import sys

binary = Path(sys.argv[1]).resolve(strict=True)
fixtures = Path(sys.argv[2])
for name, code, message in (
    ("Русский файл.csv", 0, 'StringRecord(["0007", "Телефон, X20", "line \\"one\\"\\r\\nline two"])\n'),
    ("RAGGED.CSV", 1, "found record with 1 fields, but the previous record has 2 fields"),
    ("ABSENT.CSV", 1, None),
):
    result = subprocess.run([binary, fixtures / name], capture_output=True)
    assert result.returncode == code and not result.stderr, result
    output = result.stdout.decode("utf-8").replace("\r\n", "\n")
    assert output and (message is None or message in output), result
    if code == 0:
        assert output == message, result
print("UPSTREAM CSV DESKTOP: PASS")
