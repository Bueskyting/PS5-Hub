#!/bin/bash
# the tests, on a PC (needs only gcc and python3)
set -e; cd "$(dirname "$0")/.."; o=$(mktemp -d); trap 'rm -rf "$o"' EXIT
gcc -std=gnu11 -O1 -g -Wall -Wextra -Werror -fsanitize=address,undefined -fno-sanitize-recover=undefined -o "$o/t" test/test.c test/fake.c src/core.c
python3 -I test/names.py
"$o/t"
