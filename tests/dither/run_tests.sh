#!/bin/sh
# game-integrity-effects 2.3: the filter that joins the dithering of the Mega Drive, Sega CD and 32X.
# Tests lume_dither.h alone (tests/dither/dither_test.c, RGB565 and 15 bits), then builds the pinned
# Genesis Plus GX and PicoDrive as the image does (the patches of the generated Lume aports, in their
# order), once without the dither patch, and compares every frame (tests/dither/core_test.c).
# Run inside the builder image, with the repository at /repo and the folder of the pinned tarballs at
# DIST (default .cache/distfiles):
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/dither/run_tests.sh
# HEADER_ONLY=1: only the first part (what an emulated builder does in a short time).
# BENCH=1: also the time of the filter and of a whole frame of each core.
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
here=$REPO/tests/dither

# value NAME APKBUILD: the value of a variable
value() {
	sed -n "s/^$1=\"\(.*\)\"\$/\1/p" "$2"
}

# unpack TARBALL FOLDER: the sources, without their top folder
unpack() {
	mkdir -p "$2"
	tar -xzf "$DIST/$1" -C "$2" --strip-components=1
}

# patches APORT TREE [LEFT OUT...]: apply the patches of source=, in order, without fuzz
patches() {
	for p in $(sed -n '/^source="/,/^[[:space:]]*"$/p' "$REPO/aports/$1/APKBUILD" |
			sed -n 's/^[[:space:]]*\([0-9a-z-]*\.patch\)$/\1/p'); do
		case " ${3:-} " in *" $p "*) continue ;; esac
		patch -s -F0 -d "$2" -p1 < "$REPO/aports/$1/$p"
	done
}

# build TREE ARGUMENTS...: compile it
build() {
	tree=$1
	shift
	make -C "$tree" -f Makefile.libretro -j4 "$@" > "$tree.log" 2>&1 || { tail -n 60 "$tree.log"; exit 1; }
	grep -A6 'lume_dither.*warning:' "$tree.log" || true
}

gpgx=libretro-genesis-plus-gx
gpgx_commit=$(value _commit "$REPO/aports/$gpgx/APKBUILD")
pico=libretro-picodrive
pico_apkbuild=$REPO/aports/$pico/APKBUILD
pico_commit=$(value _commit "$pico_apkbuild")

unpack_pico() {
	unpack "$pico-$pico_commit.tar.gz" "$1"
	for part in dr_libs:platform/common/dr_libs libchdr:pico/cd/libchdr emu2413:pico/sound/emu2413 \
			cyclone:cpu/cyclone libpicofe:platform/libpicofe; do
		name=${part%%:*}
		rm -rf "$1/${part#*:}"
		unpack "$pico-$name-$(value "_commit_$name" "$pico_apkbuild").tar.gz" "$1/${part#*:}"
	done
}

unpack "$gpgx-$gpgx_commit.tar.gz" "$work/gpgx"
patches $gpgx-lume "$work/gpgx"
unpack_pico "$work/pico"
patches $pico-lume "$work/pico"
cmp "$work/gpgx/libretro/lume_dither.h" "$work/pico/platform/libretro/lume_dither.h"
echo "ok   the two cores have the same lume_dither.h"

include="-I$work/pico/platform/libretro/libretro-common/include"
flags="-std=gnu99 -g -Wall -Wextra"
for depth in "" -DUSE_15BPP_RENDERING; do
	echo "lume_dither.h ${depth:-RGB565}"
	gcc $flags -O2 $depth $include -I"$work/pico/platform/libretro" -o "$work/dither_test" "$here/dither_test.c"
	"$work/dither_test"
done
[ -z "${BENCH:-}" ] || "$work/dither_test" bench
[ -z "${HEADER_ONLY:-}" ] || exit 0

unpack "$gpgx-$gpgx_commit.tar.gz" "$work/upstream-gpgx"
patches $gpgx "$work/upstream-gpgx"
unpack_pico "$work/upstream-pico"
patches $pico "$work/upstream-pico"
echo "ok   the patches of the upstream aports apply without fuzz"

unpack "$gpgx-$gpgx_commit.tar.gz" "$work/gpgx-plain"
# the patches of the steady transparency and of the longer trail are made over the dither one
patches $gpgx-lume "$work/gpgx-plain" "0005-lume-dither.patch 0006-lume-steady-transparency.patch 0007-lume-longer-trail.patch"
unpack_pico "$work/pico-plain"
patches $pico-lume "$work/pico-plain" 0003-lume-dither.patch
[ ! -f "$work/gpgx-plain/libretro/lume_dither.h" ]
[ ! -f "$work/pico-plain/platform/libretro/lume_dither.h" ]

for tree in gpgx gpgx-plain; do
	build "$work/$tree" platform=unix GIT_VERSION='" test"'
done
for tree in pico pico-plain; do
	build "$work/$tree"
done

gcc $flags -O1 $include -o "$work/core_test" "$here/core_test.c"
mkdir "$work/gpgx-files" "$work/pico-files"
result=0
echo "Genesis Plus GX"
"$work/core_test" "$work/gpgx-files" genesis_plus_gx "$work/gpgx-plain/genesis_plus_gx_libretro.so" \
	"$work/gpgx/genesis_plus_gx_libretro.so" || result=1
echo "PicoDrive"
"$work/core_test" "$work/pico-files" picodrive "$work/pico-plain/picodrive_libretro.so" \
	"$work/pico/picodrive_libretro.so" || result=1
if [ -n "${BENCH:-}" ]; then
	"$work/core_test" "$work/gpgx-files" genesis_plus_gx "$work/gpgx-plain/genesis_plus_gx_libretro.so" \
		"$work/gpgx/genesis_plus_gx_libretro.so" bench
	"$work/core_test" "$work/pico-files" picodrive "$work/pico-plain/picodrive_libretro.so" \
		"$work/pico/picodrive_libretro.so" bench
fi
exit $result
