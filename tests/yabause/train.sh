#!/bin/sh
# saturn-emulator 5.2: trains the profile of the GA36's Saturn core again. Needed after every patch
# that changes a function: the compiler gives up the profile of what changed, and of most of the
# file when lines moved. The counters do not depend on the machine: this runs in the armv7 builder
# image, that QEMU executes on the PC. The discs are the player's own, never in the project; use a
# few different games (light and heavy, 2D and 3D), and leave one out to check the gain with.
#
#   podman run --rm --network=none -v "$PWD":/repo:ro,z -v "$PWD"/cache/tmp/saturn-train:/work:z \
#     localhost/lume-builder:3.25-armv7 sh /repo/tests/yabause/train.sh /work/a.chd /work/b.chd
#   .venv/bin/python tests/yabause/pack_profile.py cache/tmp/saturn-train/profile
#
# SYSTEM: folder of the core's system files (default: an empty one, so the built-in BIOS code)
# FRAMES: default 5400. JOBS: of the compiler, default 2. Beside each disc, NAME.keys may hold more
# options of host.c for it, as --press 600:start, so that the game is played and not only shown.
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-yabause
WORK=${WORK:-/work}
FRAMES=${FRAMES:-5400}
JOBS=${JOBS:-2}
[ $# -ge 1 ] || { echo "usage: train.sh DISC..." >&2; exit 2; }

mkdir -p "$WORK/empty"
SYSTEM=${SYSTEM:-$WORK/empty}
rm -rf "$WORK/raw" "$WORK/profile" /b
mkdir -p "$WORK/raw" "$WORK/profile" /b

# the sources as the package has them
(
	srcdir=/b
	. /usr/share/abuild/default.conf
	. "$APORT/APKBUILD"
	dist=$REPO/.cache/distfiles
	tar -xzf "$dist/$pkgname-$_commit.tar.gz" -C /b --strip-components=1
	for p in $source; do
		case $p in *.patch) patch -s -p1 -d /b -i "$APORT/$p" ;; esac
	done
	rm -rf /b/yabause/src/libchdr-lume
	mkdir /b/yabause/src/libchdr-lume
	tar -xzf "$dist/libchdr-$_libchdr_ver.tar.gz" -C /b/yabause/src/libchdr-lume --strip-components=1

	flags="-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard -ffp-contract=off"
	flags="$flags -fprofile-generate=$WORK/raw -fprofile-update=prefer-atomic -fprofile-prefix-path=/b"
	export CFLAGS="$CFLAGS $flags" CXXFLAGS="$CXXFLAGS $flags" LDFLAGS="$LDFLAGS $flags"
	make -C /b/yabause/src/libretro platform=unix-armv DYNAREC=3 FASTMATH=0 HAVE_THREADS=1 \
		HAVE_MUSASHI=1 GIT_VERSION=training "-j$JOBS" > "$WORK/build.log" 2>&1 ||
		{ tail -n 20 "$WORK/build.log"; exit 1; }
)
gcc -O2 -rdynamic -I/b/yabause/src/libretro/libretro-common/include \
	-o /b/host "$REPO/tests/yabause/host.c" -ldl

# one after the other: the counters of a run are added when it ends
for disc in "$@"; do
	name=$(basename "${disc%.*}")
	keys=
	[ ! -f "${disc%.*}.keys" ] || keys=$(cat "${disc%.*}.keys")
	mkdir -p "$WORK/save-$name"
	# every picture drawn; shellcheck disable=SC2086 # keys is a list of words
	/b/host /b/yabause/src/libretro/yabause_libretro.so "$disc" --system "$SYSTEM" \
		--save "$WORK/save-$name" --frames "$FRAMES" --set yabause_frameskip=disabled $keys \
		> "$WORK/$name.txt" 2>&1 || { echo "FAIL: $name did not end"; tail -n 5 "$WORK/$name.txt"; exit 1; }
	echo "trained: $name"
done
find "$WORK/raw" -name "*.gcda" -exec cp {} "$WORK/profile/" \;
ls "$WORK"/profile/*.gcda > /dev/null
echo "the profile is in $WORK/profile"
