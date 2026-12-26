#!/bin/sh
# neogeo-pocket-core 4.1: build the shared serial cable and its bench, and run them. Run inside a
# builder image, with the repository at /repo:
#   podman run --rm --network=none -v "$PWD":/repo:z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tools/serial-link-harness/run_tests.sh
# Arguments: "build <file>" only builds a static bench there (for "peer" in another image);
# "peer <file>" runs the client of every test from that build. RETROARCH=<source folder> also
# checks the module against RetroArch's own libretro.h.
set -eu
REPO=${REPO:-/repo}
MOD=$REPO/aports/_lume_shared/serial-link
SRC="$REPO/tools/serial-link-harness/seriallink.c $MOD/lume_serial_link.c"
FLAGS="-std=gnu11 -g -Wall -Wextra -Wshadow -Werror -I$MOD"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

if [ "${1:-}" = build ]; then
	gcc $FLAGS -O2 -static -o "$2" $SRC
	exit
fi
gcc -std=c99 -pedantic -O2 -Wall -Wextra -Wshadow -Wconversion -Werror -c -o "$work/m.o" "$MOD/lume_serial_link.c"
if [ -n "${RETROARCH:-}" ]; then
	FLAGS="$FLAGS -DHAVE_LIBRETRO_H -I$RETROARCH/libretro-common/include"
fi
if [ "${1:-}" = peer ]; then
	gcc $FLAGS -O2 -o "$work/bench" $SRC
	"$work/bench" "$work/run" "$2"
	exit
fi
# the sanitizers do not run under the user mode of QEMU
if [ "$(uname -m)" = x86_64 ]; then
	gcc $FLAGS -O1 -fsanitize=address,undefined -fno-sanitize-recover=all -o "$work/san" $SRC
	"$work/san" "$work/run"
fi
gcc $FLAGS -O2 -o "$work/bench" $SRC
"$work/bench" "$work/run"
