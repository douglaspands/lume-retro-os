#!/bin/sh
# game-integrity-effects 1.1: the counters of effects.h on pictures of known result, then the host
# with the Super Nintendo core and two programs made here. Run inside the builder image, with the
# repository at /repo and the folder of the pinned tarballs at DIST (default .cache/distfiles):
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/effects/run_tests.sh
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. "$REPO/tests/effects/build_cores.sh"
status=0

gcc -std=gnu99 -O2 -g -Wall -Wextra -fsanitize=address,undefined -o "$work/effects_test" \
	"$REPO/tests/effects/effects_test.c" 2> "$work/gcc.log" ||
	gcc -std=gnu99 -O2 -g -Wall -Wextra -o "$work/effects_test" "$REPO/tests/effects/effects_test.c"
"$work/effects_test" "$work" || status=1

build_snes
build_host
for name in wide pseudo; do
	"$work/effects_host" "$snes_core" "$work/$name.sfc" "$work/$name" 1 1300
done
expect() {	# expect <file> <pattern> <what>
	if grep -q "$2" "$work/$1"; then echo "ok   $3"; else echo "FAIL $3"; head -n 2 "$work/$1"; status=1; fi
}
expect wide.json '"frames": 1300.*"wide": 1[23]' "background mode 5 comes out in 512 columns"
expect wide.json '"probe_pseudo": 0, "probe_mode56": 1[23]' "and the probe sees mode 5"
expect pseudo.json '"frames": 1300.*"wide": 0' "the pseudo 512 comes out in 256 columns"
expect pseudo.json '"probe_pseudo": 1[23][0-9]*, "probe_mode56": 0' "and the probe sees the pseudo 512"
# red and blue, half of each: the core has already mixed the two screens
colour=$(tail -c 3 "$work/pseudo-o001200.ppm" | od -An -tu1 | tr -s ' ')
echo "     colour of the pseudo 512:$colour"
case "$colour" in
" 1"[12][0-9]" 0 1"[12][0-9]) echo "ok   the core shows it as half of each screen" ;;
*) echo "FAIL the core shows it as half of each screen"; status=1 ;;
esac
exit $status
