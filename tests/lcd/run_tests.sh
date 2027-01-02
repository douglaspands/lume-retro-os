#!/bin/sh
# neogeo-pocket-core 2.3: build the pinned Beetle NeoPop and Beetle WonderSwan with the Lume patches
# and run tests/lcd/lcd_test.c on each. Run inside the builder image, with the repository at /repo
# and the folder of the pinned tarballs at DIST (default .cache/distfiles):
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/lcd/run_tests.sh
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
status=0

for system in ngp wswan; do
	aport=$REPO/aports/libretro-mednafen-$system
	commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$aport/APKBUILD")
	src=$work/beetle-$system-libretro-$commit
	tar -xzf "$DIST/libretro-mednafen-$system-$commit.tar.gz" -C "$work"
	for p in "$aport"/*.patch; do
		patch -s -F0 -d "$src" -p1 < "$p"
	done
	core=$src/mednafen_${system}_libretro.so
	make -C "$src" platform=unix GIT_VERSION='" test"' -j4 > "$work/build.log" 2>&1 ||
		{ cat "$work/build.log"; exit 1; }
	grep -A6 'lume_\(lcd\|flicker\|ghost\).*warning:' "$work/build.log" || true
	cp "$core" "$work/copy.so"
	gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/lcd_test" \
		"$REPO/tests/lcd/lcd_test.c"
	"$work/lcd_test" "$system" "$core" "$work/copy.so" || status=1
done
exit $status
