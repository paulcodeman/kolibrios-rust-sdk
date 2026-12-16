#!/usr/bin/env bash
# Test only the extracted ZIP, not the staging directory that produced it.
set -euo pipefail
if (( $# < 3 || $# > 4 )); then
  echo "Usage: $0 ARCHIVE.ZIP STOCK.ISO NEW-RESULTS-DIR [LOCAL-TOOLS-FIXTURE]" >&2
  exit 2
fi
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
zip=$(realpath -e -- "$1")
iso=$(realpath -e -- "$2")
results=$(realpath -m -- "$3")
mkdir "$results"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
unzip -q "$zip" -d "$work/payload"
(cd "$work/payload"; sha256sum --strict -c MANIFEST.SHA256)
test ! -e "$work/payload/MINIGREP.KEX"
python3 "$root/make-qemu-fixture.py" "$iso" "$work/fixture"
if (( $# == 4 )); then
  localtools=$(realpath -e -- "$4")
  ln -s "$localtools/qemu" "$work/fixture/qemu"
  ln -s "$localtools/bios" "$work/fixture/bios"
else
  mkdir "$work/fixture/qemu" "$work/fixture/bios"
  ln -s /usr "$work/fixture/qemu/usr"
  for asset in /usr/share/qemu/* /usr/share/seabios/*; do
    dest="$work/fixture/bios/${asset##*/}"
    [[ -e "$dest" || -L "$dest" ]] || ln -s "$asset" "$dest"
  done
  test -x /usr/bin/qemu-system-i386
  test -r /usr/share/seabios/bios-256k.bin
fi
fasm -dMISSING_CRATE=1 "$root/../direct-link/minigrep/MINIBLD.asm" "$work/payload/MISSBLD.KEX"
for mode in good missing-crate; do
  python3 "$root/../direct-link/minigrep/run-qemu.py" "$work/payload" "$work/fixture" \
      "$work/fixture/fat32.mbr" "$results/$mode" "$mode" | tee "$results/$mode.log"
done

# Optional additional test for CI. Compile only independent harnesses, not
# anything from the ZIP under test. Never include these probes in a release.
if [[ ${KOS_VERIFY_DRIVER_CLI:-0} == 1 ]]; then
  bash "$root/../direct-link/build-driver-cli.sh" "$work/payload" "$work/payload/DRVCLI.KEX"
  fasm -dDRIVER_CLI=1 "$root/../direct-link/minigrep/MINIBLD.asm" "$work/payload/CLIBLD.KEX"
  python3 "$root/../direct-link/minigrep/run-qemu.py" "$work/payload" "$work/fixture" \
      "$work/fixture/fat32.mbr" "$results/driver-cli" driver-cli | tee "$results/driver-cli.log"
fi

# Compile the original DNS fixture with rustc from the verified ZIP. Then run
# only the fresh KEX in a separate guest attached to the local DNS fixture.
if [[ ${KOS_VERIFY_NATIVE_DNS:-0} == 1 ]]; then
  dns="$root/../../../test/stock-dns"
  test ! -e "$work/payload/DNSGUEST.KEX"
  cp "$dns/guest.rs" "$work/payload/DNSGUEST.RS"
  python3 - "$work/payload" <<'PY'
from pathlib import Path
import sys

payload = Path(sys.argv[1])
args = (payload / "MINIMAIN.ARG").read_text()
for old, new in (
    ("--crate-name\nminigrep_cli\n", "--crate-name\ndns_guest\n"),
    ("--extern\nminigrep=/tmp0/1/libminigrep.rlib\n", ""),
    ("/hd0/1/MINIMAIN.RS\n", "/hd0/1/DNSGUEST.RS\n"),
    ("/tmp0/1/MINIGREP.KEX\n", "/tmp0/1/DNSGUEST.KEX\n"),
):
    assert args.count(old) == 1, old
    args = args.replace(old, new)
(payload / "DNSGUEST.ARG").write_text(args)
PY
  fasm -dDNS_FIXTURE=1 "$root/../direct-link/minigrep/MINIBLD.asm" "$work/payload/DNSBLD.KEX"
  python3 "$root/../direct-link/minigrep/run-qemu.py" "$work/payload" "$work/fixture" \
      "$work/fixture/fat32.mbr" "$results/dns-build" dns-build | tee "$results/dns-build.log"
  dns_tools=()
  if (( $# == 4 )); then dns_tools+=("$localtools"); fi
  bash "$dns/run.sh" "$results/dns-build/DNSGUEST.KEX" "$iso" "$results/dns-runtime" "${dns_tools[@]}" \
      | tee "$results/dns-runtime.log"
  sha256sum "$results/dns-build/DNSGUEST.KEX" "$results/dns-runtime/dns-receipt.txt" \
      > "$results/dns-proof.sha256"
fi
