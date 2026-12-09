#!/bin/bash
set -euo pipefail
U=$(cd "$(dirname "$0")" && pwd)
K=$(cd "$U/../.." && pwd)
M="$K/musl-math"
cd "$M"
mkdir -p "$U/numeric"
# Use musl's string-only float scanner; there is no underlying buffered FILE to refill.
sed -e '/#include <stdlib.h>/a #include <string.h>' \
    -e '/sh_fromstring(\&f, s);/a\	f.rend = (unsigned char *)s + strlen(s) + 1;' \
    src/stdlib/strtod.c > "$U/numeric/strtod-kolibri.c"
cat >"$U/numeric/string-eof.c" <<'EOF'
#include <stdio.h>
int kos_string_uflow(FILE *file) {
  (void)file;
  return EOF;
}
EOF
flags=(-m32 -march=i686 -Os -fno-stack-protector -ffunction-sections -fdata-sections -fno-pie -fno-pic -fno-builtin -nostdinc -I./src/include -I./arch/i386 -I./arch/generic -I./obj/src/internal -I./src/internal -I./obj/include -I./include)
for source in "$U/numeric/strtod-kolibri.c" "$U/numeric/string-eof.c" src/internal/floatscan.c src/internal/shgetc.c; do
  gcc "${flags[@]}" -D__uflow=kos_string_uflow -c "$source" -o "$U/numeric/$(basename "${source%.c}").o"
done
nm -u "$U"/numeric/*.o
