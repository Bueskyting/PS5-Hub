#!/bin/bash
# the whole program with the pretend game, page and all: test/web.sh [seconds]
set -e; cd "$(dirname "$0")/.."; o=$(mktemp -d); trap 'rm -rf "$o"' EXIT
python3 -I embed.py src/page.html "$o/page.h"
printf '#include "../src/plat.h"\n#include "fake.h"\n__attribute__((constructor)) static void go(void) { f_realclock = 1; f_build(); f_sethp(0, 120.f); uint32_t w = 3; memcpy(f_at(f_wanted[0] + 0x5EFC), &w, 4); f_drive(0); }\n' > "$o/go.c"; sed -i '1i #include <string.h>' "$o/go.c"; sed -i 's#"\.\./src/plat.h"#"plat.h"#' "$o/go.c"
gcc -std=gnu11 -O1 -g -Wall -Wextra -Werror -fsanitize=address,undefined -Isrc -Itest -I"$o" -o "$o/w" src/main.c src/core.c test/fake.c "$o/go.c"
timeout "${1:-60}" "$o/w" || true
