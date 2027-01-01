#!/bin/bash
# Builds controller-battery.elf for the PS5 on Linux or in WSL. Needs clang 18, lld 18 and ps5-payload-sdk (https://github.com/ps5-payload-dev/sdk).
# The SDK is looked for in /opt/ps5-payload-sdk; set PS5_PAYLOAD_SDK if yours is somewhere else.
set -e; cd "$(dirname "$0")"; SDK=${PS5_PAYLOAD_SDK:-/opt/ps5-payload-sdk}
"$SDK/bin/prospero-clang" -std=gnu11 -O2 -Wall -Wextra -Werror -o controller-battery.elf main.c; "$SDK/bin/prospero-strip" --strip-debug controller-battery.elf
ls -la controller-battery.elf; sha256sum controller-battery.elf
