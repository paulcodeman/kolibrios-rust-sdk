#!/bin/bash
set -euo pipefail
U=$(cd "$(dirname "$0")" && pwd)
K=$(cd "$U/../.." && pwd)
cd "$K"
bash "$U/build-numeric.sh"
# Reuse the checked C23 parser for all native integer widths.
sed -e 's/long __isoc23_strtol(/long long __isoc23_strtoll(/' \
    -e 's/unsigned long/unsigned long long/g' -e 's/LONG_MAX/LLONG_MAX/g' \
    -e 's/LONG_MIN/LLONG_MIN/g' -e 's/-(long)value:(long)value/-(long long)value:(long long)value/' \
    kos-integer-parse.c > "$U/numeric/strtoll-kolibri.c"
python3 - "$U/numeric/strtoll-kolibri.c" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
s=p.read_text()
a=s.index('long long __isoc23_strtoll')
q=s[a:].replace('long long __isoc23_strtoll','unsigned long long __isoc23_strtoull',1)
q=q.replace('(unsigned long long)LLONG_MAX+(unsigned long long)neg','ULLONG_MAX')
q=q[:q.index('    if(overflow){')]+'''    if(overflow){errno=ERANGE;return ULLONG_MAX;}
    return neg?0ULL-value:value;
}
'''
p.write_text(s+'\n'+q)
PY
cat >"$U/numeric/musl-errno.c" <<'EOF'
extern int *__errno_location(void);
int *___errno_location(void) { return __errno_location(); }
EOF
flags=(-m32 -march=i686 -fno-pie -fno-pic -fno-stack-protector -ffunction-sections -fdata-sections -Os -isystem "$K/sysroot/usr/include/x86_64-linux-gnu" -isystem /usr/include/x86_64-linux-gnu -isystem /usr/include/x86_64-linux-gnu/c++/14)
for f in strtoll-kolibri musl-errno; do
  gcc "${flags[@]}" -ffreestanding -fno-builtin -c "$U/numeric/$f.c" -o "$U/numeric/$f.o"
done
g++ "${flags[@]}" -std=c++17 -DLLVM_ON_KOLIBRIOS=1 -fno-exceptions -fno-rtti -I source/llvm/include -I guest/include -c "$U/llvm-platform-extra.cc" -o "$U/llvm-platform-extra.o"
ar rcs "$U/libstdc++.a" "$U/llvm-platform-extra.o" "$U"/numeric/{strtod-kolibri,string-eof,floatscan,shgetc,strtoll-kolibri,musl-errno}.o
