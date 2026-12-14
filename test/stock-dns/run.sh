#!/usr/bin/env bash
# The QEMU guest has only a private Ethernet link to the test server.
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
if (( $# < 3 || $# > 4 )); then
  echo "Usage: $0 PROGRAM.KEX STOCK.ISO NEW-RESULTS-DIR [LOCAL-TOOLS-FIXTURE]" >&2
  exit 2
fi
work=$(mktemp -d)
srv=
trap 'if [[ -n $srv ]]; then kill "$srv" 2>/dev/null || true; wait "$srv" 2>/dev/null || true; fi; rm -rf -- "$work"' EXIT
python3 "$root/server.py" > "$work/net.log" 2>&1 &
srv=$!
for ((i=0;i<50;i++)); do
  [[ -s "$work/net.log" ]] && break
  kill -0 "$srv" 2>/dev/null || break
  sleep .1
done
read -r port < "$work/net.log"
[[ "$port" =~ ^[0-9]+$ ]]
KOS_DNS_FIXTURE_PORT="$port" KOS_KEX_CASE=dns KOS_CAPTURE_SECONDS=26 \
  bash "$root/../../ports/cross-prebuilt/verify-kex.sh" "$@"
cp "$work/net.log" "$3/dns-network.log"
grep -q 'Intentionally no response for silent.test' "$3/dns-network.log"
[[ $(grep -c '^Answered ' "$3/dns-network.log") -eq 6 ]]
grep -Fxq 'stock DNS: empty, servfail, unanswered, recovery pass' "$3/dns-receipt.txt"
