#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
for i in $(seq 1 40); do
  [ -s guest/lib/Target/X86/X86GenSubtargetInfo.inc ] && break
  sleep 2
done
readarray -t objs < <(tools/bin/ninja -C guest -t targets all |awk -F: '$1 ~ /(LLVMCoverage|LLVMMCA|LLVMX86TargetMCA)\.dir\/.*\.obj$/ {print $1}')
test "${#objs[@]}" -ge 25
tools/bin/ninja -C guest -j5 "${objs[@]}"
for n in LLVMCoverage LLVMMCA LLVMX86TargetMCA; do
  hit=()
  for o in "${objs[@]}"; do [[ $o != *"/$n.dir/"* ]] || hit+=("guest/$o"); done
  test "${#hit[@]}" -gt 0
  ar rcs "guest/lib/lib$n.a" "${hit[@]}"
done
rust-ffi/llvm-config-kolibri --libnames | tr ' ' '\n' >rust-ffi/verified-target-libs.list
for f in $(cat rust-ffi/verified-target-libs.list); do test -f "guest/lib/$f"; done
