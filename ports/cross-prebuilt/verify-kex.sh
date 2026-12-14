#!/usr/bin/env bash
# Execute a host-produced KEX, without rustc or an SDK inside the guest.
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
if (( $# < 3 || $# > 4 )); then
  echo "Usage: $0 PROGRAM.KEX STOCK.ISO NEW-RESULTS-DIR [LOCAL-TOOLS-FIXTURE]" >&2
  exit 2
fi
program=$(realpath -e -- "$1")
iso=$(realpath -e -- "$2")
results=$(realpath -m -- "$3")
mkdir "$results"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
python3 "$root/../rustc-native/release/make-qemu-fixture.py" "$iso" "$work/fixture"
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
fi
arguments=()
case "${KOS_KEX_CASE:-hello}" in
  thread-lazy-futex|thread-deadline|thread-rw-once|thread-stack-registry|thread-command-relay) ;;
  experimental-spawn-join|experimental-owned-tls-stress|experimental-foreign-slot|experimental-supervised-exit) ;;
  dns|csv-app|native-kosld|hello|scratch-dir|root-build|app-ui|process-status|process-capture|process-stream|command-output|command-spawn|command-context|command-pipes|file-times|wall-clock) ;;
  current-dir) arguments+=(-dCURRENT_DIR=1) ;;
  current-exe) arguments+=(-dCURRENT_EXE=1) ;;
  *) echo 'Unknown KEX smoke test case' >&2; exit 2 ;;
esac
fasm "${arguments[@]}" "$root/START.asm" "$work/START.KEX"
python3 "$root/run-kex-qemu.py" "$work/fixture" "$work/START.KEX" "$program" "$results"
