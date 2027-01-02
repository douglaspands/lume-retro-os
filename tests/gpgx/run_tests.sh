#!/bin/sh
# game-integrity-effects 2.1: build the pinned Genesis Plus GX as the image does (the patches of
# the generated Lume aport, in its order) and once without the Game Gear LCD patch (nor the ones made
# over it: the dither one, tested in tests/dither, and the ones of the steady transparency and of the longer trail), and run
# tests/gpgx/gpgx_lcd_test.c on both. Also checks that the patch applies alone, as the upstream
# aport does. Run inside the builder image, with the repository at /repo and the folder of the
# pinned tarballs at DIST (default .cache/distfiles):
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/gpgx/run_tests.sh
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

aport=$REPO/aports/libretro-genesis-plus-gx-lume
patch_name=0004-lume-game-gear-lcd.patch
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$aport/APKBUILD")
tarball=$DIST/libretro-genesis-plus-gx-$commit.tar.gz
patches=$(sed -n '/^source="/,/^[[:space:]]*"$/p' "$aport/APKBUILD" |
	sed -n 's/^[[:space:]]*\([0-9a-z-]*\.patch\)$/\1/p')

# unpack NAME: a fresh copy of the sources in $work/NAME
unpack() {
	mkdir "$work/$1"
	tar -xzf "$tarball" -C "$work/$1"
}

# build NAME: compile $work/NAME and copy the core to $work/NAME.so
build() {
	src=$work/$1/Genesis-Plus-GX-$commit
	make -C "$src" -f Makefile.libretro platform=unix GIT_VERSION='" test"' -j4 \
		> "$work/$1.log" 2>&1 || { cat "$work/$1.log"; exit 1; }
	cp "$src/genesis_plus_gx_libretro.so" "$work/$1.so"
}

unpack alone
patch -s -F0 -d "$work/alone/Genesis-Plus-GX-$commit" -p1 \
	< "$REPO/aports/libretro-genesis-plus-gx/$patch_name"
echo "ok   the patch applies alone, without fuzz"

unpack plain
unpack lume
for p in $patches; do
	patch -s -F0 -d "$work/lume/Genesis-Plus-GX-$commit" -p1 < "$aport/$p"
	[ "$p" = "$patch_name" ] || [ "$p" = 0005-lume-dither.patch ] ||
		[ "$p" = 0006-lume-steady-transparency.patch ] ||
		[ "$p" = 0007-lume-longer-trail.patch ] ||
		patch -s -F0 -d "$work/plain/Genesis-Plus-GX-$commit" -p1 < "$aport/$p"
done
[ -f "$work/lume/Genesis-Plus-GX-$commit/libretro/lume_gg_lcd.h" ]
build plain
build lume
grep -A6 'lume_\(gg_lcd\|flicker\|ghost\).*warning:' "$work/lume.log" || true
cp "$work/lume.so" "$work/copy.so"

gcc -std=gnu99 -O1 -g -Wall -Wextra \
	-I"$work/lume/Genesis-Plus-GX-$commit/libretro/libretro-common/include" \
	-o "$work/gpgx_lcd_test" "$REPO/tests/gpgx/gpgx_lcd_test.c"
mkdir "$work/roms"
"$work/gpgx_lcd_test" "$work/roms" "$work/plain.so" "$work/lume.so" "$work/copy.so"
