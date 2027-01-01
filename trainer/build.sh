#!/bin/bash
# Builds gta6-trainer.elf for the PS5 on Linux or in WSL. Needs clang 18, lld 18 and ps5-payload-sdk (https://github.com/ps5-payload-dev/sdk).
# The SDK is looked for in /opt/ps5-payload-sdk; set PS5_PAYLOAD_SDK if yours is somewhere else. It must know firmware 14.42 (commit ca939c8d98 or newer).
set -e; cd "$(dirname "$0")"; SDK=${PS5_PAYLOAD_SDK:-/opt/ps5-payload-sdk}
o=$(mktemp -d); trap 'rm -rf "$o"' EXIT
python3 -I embed.py src/page.html "$o/page.h"
"$SDK/bin/prospero-clang" -std=gnu11 -O2 -Wall -Wextra -Werror -I"$o" -o "$o/gta6-trainer.elf" src/main.c src/core.c src/plat_ps5.c src/ptwalk.c
"$SDK/bin/prospero-strip" --strip-debug "$o/gta6-trainer.elf"
cp "$o/gta6-trainer.elf" gta6-trainer.elf; ls -la gta6-trainer.elf; sha256sum gta6-trainer.elf
