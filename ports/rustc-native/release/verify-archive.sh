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
