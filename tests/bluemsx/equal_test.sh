#!/bin/sh
# neogeo-pocket-core 5.1: build the core as the lto_lume package does (the distro flags, the CPU of
# the console, LTO) and run tests/bluemsx/equal_test.c on it. Runs inside a builder image, with the
# repository at /repo, the tarball in TARBALL and a folder shared by the three architectures at
# /out; tests/bluemsx/equal_test.py calls it for each one, in this order:
#   equal_test.sh build    the core and the test, in /out/<arch>/
#   equal_test.sh run      every case: /out/<arch>/<case>.trace, .state (halfway) and .end
#   equal_test.sh cross    every state of every architecture, loaded here
#   equal_test.sh checks   (one architecture) no serialization, dirty memory, another folder
set -eu
stage=$1
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-bluemsx
OUT=${OUT:-/out}
FRAMES=${FRAMES:-3000}
HALF=$((FRAMES / 2))
CASES=${CASES:-"cbios-msx cbios-msx2 cbios-msx2+ msx msx2 msx2+ coleco msx-disk"}
arch=$(apk --print-arch)
here=$OUT/$arch
# the same paths everywhere: the state holds the ones of the game and of the BIOS files
eq=/tmp/equal

sources() { # <folder>
	commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
	name=libretro-bluemsx-$commit.tar.gz
	mkdir -p "$1"
	cp "$TARBALL" "$1/$name"
	(cd "$1" && grep "  $name\$" "$APORT/APKBUILD" | sha512sum -c - >/dev/null)
	tar -xzf "$1/$name" -C "$1" --strip-components=1
	for p in "$APORT"/*.patch ${EXTRA_PATCH:-}; do
		patch -s -F0 -d "$1" -p1 < "$p"
	done
}

compile() { # <sources> <out> <more flags>
	. /usr/share/abuild/default.conf
	case "$arch" in
	armv7) cpu="-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard" ;;
	aarch64) cpu="-mcpu=cortex-a35" ;;
	*) cpu="" ;;
	esac
	lume="$cpu -flto=auto"
	make -s -C "$1" platform=unix PLATFORM_DEFINES="$CFLAGS $lume -O2 $3" \
		LDFLAGS="$LDFLAGS $lume" -j"$(nproc)"
	mkdir -p "$2"
	cp "$1/bluemsx_libretro.so" "$2/"
	gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$1/libretro-common/include" -o "$2/equal_test" \
		"$REPO/tests/bluemsx/equal_test.c" "$2/bluemsx_libretro.so" -Wl,-rpath,"$2"
}

# a new bios/ with the seed of the package and the files of the test: a run leaves its clock memory
# and its disk writes behind
fresh() { # <folder> <binary> <case>
	rm -rf "$1"
	mkdir -p "$1/bios" "$1/work"
	cp -r "$OUT/seed/." "$1/bios/"
	"$2" files "$1/bios" "$1/work" "$3"
}

case "$stage" in
build)
	src=$(mktemp -d)
	sources "$src"
	compile "$src" "$here" ""
	if [ "$arch" = armv7 ]; then
		readelf -A "$here/bluemsx_libretro.so" | grep -E 'CPU_name|Advanced_SIMD_arch'
	fi
	if [ ! -d "$OUT/seed" ]; then
		seed=$OUT/seed.new
		rm -rf "$seed"
		mkdir -p "$seed/Machines/COL - ColecoVision" "$seed/Machines/MSX" "$seed/Machines/MSX2" \
			"$seed/Machines/MSX2+"
		cp -r "$src/system/bluemsx/Databases" "$seed/"
		for m in "MSX - C-BIOS" "MSX2 - C-BIOS" "MSX2+ - C-BIOS"; do
			cp -r "$src/system/bluemsx/Machines/$m" "$seed/Machines/"
		done
		cp "$APORT/machine-coleco.ini" "$seed/Machines/COL - ColecoVision/config.ini"
		cp "$APORT/machine-msx.ini" "$seed/Machines/MSX/config.ini"
		cp "$APORT/machine-msx2.ini" "$seed/Machines/MSX2/config.ini"
		cp "$APORT/machine-msx2p.ini" "$seed/Machines/MSX2+/config.ini"
		mv "$seed" "$OUT/seed"
	fi
	;;
run)
	for c in $CASES; do
		fresh $eq "$here/equal_test" "$c"
		LUME_PICTURE="$here/$c.ppm" "$here/equal_test" run "$c" $eq/bios $eq/work "$FRAMES" \
			"$here/$c.trace" -s "$HALF" "$here/$c.state" -s "$FRAMES" "$here/$c.end"
	done
	;;
cross)
	status=0
	for c in $CASES; do
		warms=${WARM:-5 700 $((HALF + 1)) $((HALF + 400))}
		if [ "$c" = msx-disk ]; then
			# the state has no disk in it: start with the disk that the game had when the state
			# was taken, and load before the other game writes on it
			warms=5
			fresh $eq "$here/equal_test" "$c"
			"$here/equal_test" run "$c" $eq/bios $eq/work "$HALF" $eq/half.trace >/dev/null
			rm -rf $eq-disk
			mkdir $eq-disk
			cp $eq/work/*.sav $eq-disk/
		fi
		for from in ${FROM:-armv7 aarch64 x86_64}; do
			for warm in $warms; do
				fresh $eq "$here/equal_test" "$c"
				[ "$c" != msx-disk ] || cp $eq-disk/* $eq/work/
				"$here/equal_test" load "$c" $eq/bios $eq/work "$FRAMES" "$here/$c.trace" "$HALF" \
					"$OUT/$from/$c.state" "$warm" || status=1
			done
		done
	done
	exit $status
	;;
checks)
	status=0
	src=$(mktemp -d)
	tmp=$(mktemp -d)
	sources "$src"
	compile "$src" "$here-dirty" "-ftrivial-auto-var-init=pattern -include $REPO/tests/bluemsx/dirty_malloc.h"
	for c in $CASES; do
		# taking a state changes nothing: picture and sound of a run that takes none
		fresh $eq "$here/equal_test" "$c"
		"$here/equal_test" run "$c" $eq/bios $eq/work "$FRAMES" $tmp/quiet.trace -n >/dev/null
		cut -d' ' -f1-3 "$here/$c.trace" > $tmp/a
		cut -d' ' -f1-3 $tmp/quiet.trace > $tmp/b
		if cmp $tmp/a $tmp/b; then echo "ok   $c: no state taken"; else echo "FAIL $c: no state taken"; status=1; fi
		# nothing is used before it is set. A frame buffer may be shown before its first full
		# drawing: the picture, which the machine never reads back, may differ in up to 2 frames,
		# each seen once more in the frame after it (the TV persistence mixes the two)
		cut -d' ' -f1,3 $tmp/a > $tmp/sound
		for fill in 0 167 255; do
			fresh $eq "$here/equal_test" "$c"
			LUME_FILL=$fill "$here-dirty/equal_test" run "$c" $eq/bios $eq/work "$FRAMES" $tmp/dirty.trace \
				-s "$FRAMES" $tmp/dirty.end >/dev/null
			cut -d' ' -f1-3 $tmp/dirty.trace > $tmp/b
			cut -d' ' -f1,3 $tmp/dirty.trace > $tmp/dirty.sound
			pictures=$(diff $tmp/a $tmp/b | grep -c '^+[0-9]') || true
			if cmp $tmp/sound $tmp/dirty.sound && [ "$pictures" -le 4 ]; then
				echo "ok   $c: memory filled with $fill, $pictures picture(s) differ"
			else
				echo "FAIL $c: memory filled with $fill, $pictures picture(s) differ:" $(diff $tmp/a $tmp/b | sed -n "s/^+\([0-9]*\) .*/\1/p" | head -n 12)
				status=1
			fi
			"$here/equal_test" diff "$here/$c.end" $tmp/dirty.end || true
		done
		# the game and the BIOS in another folder: only the paths may differ in the state
		fresh $eq-in-another-folder "$here/equal_test" "$c"
		"$here/equal_test" run "$c" $eq-in-another-folder/bios $eq-in-another-folder/work "$FRAMES" \
			$tmp/folder.trace -s "$FRAMES" $tmp/folder.end >/dev/null
		cut -d' ' -f1-3 $tmp/folder.trace > $tmp/b
		if cmp $tmp/a $tmp/b; then echo "ok   $c: another folder"; else echo "FAIL $c: another folder"; status=1; fi
		"$here/equal_test" diff "$here/$c.end" $tmp/folder.end | cut -c1-110 || true
	done
	exit $status
	;;
*)
	echo "usage: equal_test.sh build|run|cross|checks" >&2
	exit 2
	;;
esac
