#!/bin/sh
# Also tests/flicker/ghost_test.c on the lume_ghost.h of the three cores that have it (the longer trail).
# game-integrity-effects 2.4: tests/flicker/flicker_test.c on the lume_flicker.h of the patches, which
# must be the same file in the four cores. The effect inside each core is tested by tests/lcd (Neo Geo
# Pocket and WonderSwan), tests/gpgx (Game Gear) and tests/bluemsx (MSX). Run inside the builder image,
# with the repository at /repo:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/flicker/run_tests.sh
# BENCH=1: also the time of the effect, beside the one of half of the frame before.
# KEEP=<folder>: leave the test program there, built static, to count instructions.
set -eu
REPO=${REPO:-/repo}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# header PATCH NAME: a file that the patch creates
header() {
	awk -v name="+++ b/$2" '
		/^--- / { on = 0 }
		on && /^\+/ { print substr($0, 2) }
		$0 == name { on = 1 }' "$1"
}

for core in mednafen-ngp:lume_flicker.h mednafen-wswan:lume_flicker.h \
		genesis-plus-gx:libretro/lume_flicker.h bluemsx:lume_flicker.h; do
	set -- "$REPO/aports/libretro-${core%%:*}"/*-lume-steady-transparency.patch
	header "$1" "${core#*:}" > "$work/${core%%:*}.h"
	[ -s "$work/${core%%:*}.h" ]
	cmp "$work/mednafen-ngp.h" "$work/${core%%:*}.h"
done
echo "ok   the four cores have the same lume_flicker.h"
mv "$work/mednafen-ngp.h" "$work/lume_flicker.h"
for core in mednafen-ngp:lume_ghost.h mednafen-wswan:lume_ghost.h genesis-plus-gx:libretro/lume_ghost.h; do
	set -- "$REPO/aports/libretro-${core%%:*}"/*-lume-longer-trail.patch
	header "$1" "${core#*:}" > "$work/${core%%:*}.h"
	[ -s "$work/${core%%:*}.h" ]
	cmp "$work/mednafen-ngp.h" "$work/${core%%:*}.h"
done
echo "ok   the three cores have the same lume_ghost.h"
mv "$work/mednafen-ngp.h" "$work/lume_ghost.h"
header "$REPO/aports/libretro-mednafen-ngp/0003-lume-lcd-ghosting.patch" lume_lcd.h > "$work/lume_lcd.h"
echo '#include <stdbool.h>' > "$work/boolean.h"

case $(uname -m) in
arm*) flags="-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard" ;;
aarch64) flags=-mcpu=cortex-a35 ;;
*) flags= ;;
esac
for name in flicker ghost; do
	gcc -std=gnu99 -O2 -g -Wall -Wextra $flags -I"$work" -o "$work/${name}_test" "$REPO/tests/flicker/${name}_test.c"
	"$work/${name}_test"
	[ -z "${BENCH:-}" ] || "$work/${name}_test" bench
	[ -z "${KEEP:-}" ] ||
		gcc -std=gnu99 -O2 $flags -static -I"$work" -o "$KEEP/$name-$(uname -m)" "$REPO/tests/flicker/${name}_test.c"
done
