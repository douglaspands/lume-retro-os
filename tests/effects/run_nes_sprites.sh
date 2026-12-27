#!/bin/sh
# game-integrity-effects: the NES sprites drawn by turns, on lists of sprites of known result, with
# the header the patch adds to the pinned core; and the whole core builds. In the builder image:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/effects/run_nes_sprites.sh
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. "$REPO/tests/effects/build_cores.sh"

build_nes
strings "$nes_core" | grep -q '^fceumm_steady_sprites$' && echo "ok   the core has the option"
for flags in "-O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all" -O2; do
	# shellcheck disable=SC2086
	gcc -std=gnu99 $flags -Wall -Wno-unused-function -I"$src/src" -o "$work/nes_sprites" \
		"$REPO/tests/effects/nes_sprites_test.c"
	"$work/nes_sprites"
done
