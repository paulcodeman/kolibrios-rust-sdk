"""Stage an exact upstream CSV app and deterministic test inputs."""
from hashlib import sha256
from pathlib import Path
import shutil
import sys
import urllib.request

source_url = "https://raw.githubusercontent.com/BurntSushi/rust-csv/1.4.0/examples/tutorial-read-01.rs"
source_hash = "a46e9e0f6add4ee3458ea9f4b782a204bc6e9a1fba5a14e540371df4de829789"
fixture = Path(__file__).resolve().parent
destination = Path(sys.argv[1])
with urllib.request.urlopen(source_url, timeout=30) as reply:
    original = reply.read()
if sha256(original).hexdigest() != source_hash:
    raise ValueError("the upstream source checksum does not match")
(destination / "src").mkdir(parents=True)
(destination / "src/main.rs").write_bytes(original)
for name in ("Cargo.toml", "Cargo.lock"):
    shutil.copyfile(fixture / name, destination / name)
(destination / "Русский файл.csv").write_bytes(
    b"\xef\xbb\xbf" + 'ID,Title,Note\r\n0007,"Телефон, X20","line ""one""\r\nline two"\r\n'.encode()
)
(destination / "RAGGED.CSV").write_bytes(b"ID,Title\r\n0007\r\n")
print("Unchanged upstream rust-csv 1.4.0 example:", source_hash)
