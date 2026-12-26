#!/bin/sh
# neogeo-pocket-core 1.1, 1.2 and 4.2: build the pinned Beetle NeoPop source, with the Lume patches,
# with the build() of the aport, check that the CPU flags of the environment reach the compiler
# lines and then run tests/ngp/load_test.c, flash_test.c, link_test.c and speed_test.c. Run inside the builder image, with the
# repository at /repo; the pinned tarball comes from .cache/distfiles or from TARBALL:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/ngp/run_tests.sh
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-mednafen-ngp
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
name=libretro-mednafen-ngp-$commit.tar.gz
tarball=${TARBALL:-$REPO/.cache/distfiles/$name}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$tarball" "$work/$name"
(cd "$work" && grep "  $name\$" "$APORT/APKBUILD" | sha512sum -c -)
tar -xzf "$work/$name" -C "$work"
src=$work/beetle-ngp-libretro-$commit
cp -a "$src" "$work/pristine"
for p in "$APORT"/*.patch; do
	(cd "$APORT" && grep "  ${p##*/}\$" APKBUILD | sha512sum -c -)
	case $p in */0002-*) cp -a "$src" "$work/before" ;; esac
	patch -s -F0 -d "$src" -p1 < "$p"
done

# Every compiler line of $1 has the flags $2, and its last -O is -O2; the link line has them too.
check_flags() {
	awk -v flags="$2" '
		/ -c -o | -o mednafen_ngp_libretro/ {
			if (/ -c -o /) compiled++; else linked++
			level = ""
			for (i = 1; i <= NF; i++) if ($i ~ /^-O/) level = $i
			missing = 0
			n = split(flags, want, " ")
			for (i = 1; i <= n; i++) if (index(" " $0 " ", " " want[i] " ") == 0) missing = 1
			if (missing || (/ -c -o / && level != "-O2")) { print "FAIL flags: " $0; bad = 1 }
		}
		END {
			if (compiled < 30 || linked != 1) { print "FAIL " compiled " compiler lines, " linked " links"; bad = 1 }
			if (!bad) print "flags [" flags "]: " compiled " compiler lines at -O2 and the link line"
			exit bad
		}' "$1"
}

# The CPU flags of the consoles (src/lume_tool/cores_lume.py), as a dry run: this PC is x86_64.
for flags in "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard" "-mcpu=cortex-a35"; do
	(
		export CFLAGS="-Os $flags" CXXFLAGS="-Os $flags" LDFLAGS="$flags"
		make -n -C "$src" platform=unix GIT_VERSION='" test"' > "$work/dry.log"
	)
	check_flags "$work/dry.log" "$flags"
done

# The build() of the aport, with a flag of the environment that stands for the distro and CPU ones.
(
	export CFLAGS="-Os -DLUME_CPU_FLAG" CXXFLAGS="-Os -DLUME_CPU_FLAG" LDFLAGS="-DLUME_CPU_FLAG"
	srcdir=$work
	. "$APORT/APKBUILD"
	cd "$src"
	build > "$work/build.log" 2>&1 || { cat "$work/build.log"; exit 1; }
)
grep -i -A6 'warning:' "$work/build.log" || true
check_flags "$work/build.log" -DLUME_CPU_FLAG
[ "$(find "$src" -name '*libretro.so')" = "$src/mednafen_ngp_libretro.so" ]

# Other cores to compare: only the files that differ are built again.
# build_other <name> <version> <sources> <patches that the sources do not have...>
build_other() {
	name=$1 version=$2 from=$3
	shift 3
	cp -a "$src" "$work/$name-core"
	[ $# = 0 ] || sed -n 's/^--- a\///p' "$@" | sort -u | while read -r f; do
		cp "$from/$f" "$work/$name-core/$f"
	done
	touch "$work/$name-core/libretro.c"
	make -C "$work/$name-core" platform=unix GIT_VERSION="\" $version\"" > "$work/$name.log" 2>&1 ||
		{ cat "$work/$name.log"; exit 1; }
}
build_other upstream test "$work/pristine" "$APORT"/*.patch
build_other before test "$work/before" "$APORT"/0002-*.patch
build_other version other "$src"

speed_patch=$APORT/0005-lume-speed.patch
cp -a "$src" "$work/slow"
patch -s -R -F0 -d "$work/slow" -p1 < "$speed_patch"
build_other slow test "$work/slow" "$speed_patch"

for t in load_test flash_test link_test speed_test; do
	gcc -std=gnu99 -O1 -g -Wall -Wextra -rdynamic -I"$src/libretro-common/include" \
		-o "$work/$t" "$REPO/tests/ngp/$t.c"
done
"$work/load_test" "$src/mednafen_ngp_libretro.so"
mkdir "$work/saves"
"$work/flash_test" "$src/mednafen_ngp_libretro.so" "$work/upstream-core/mednafen_ngp_libretro.so" \
	"$work/saves"
mkdir "$work/link"
"$work/link_test" "$src/mednafen_ngp_libretro.so" "$work/version-core/mednafen_ngp_libretro.so" \
	"$work/before-core/mednafen_ngp_libretro.so" "$work/link" 2> "$work/link.log" ||
	{ cat "$work/link.log"; exit 1; }

# The speed patch changes only the time: the same pictures, sound and states, from many random moments.
for seed in 1 2; do
	"$work/speed_test" "$src/mednafen_ngp_libretro.so" "$work/fast.$seed" "$seed"
	"$work/speed_test" "$work/slow-core/mednafen_ngp_libretro.so" "$work/slow.$seed" "$seed"
	cmp "$work/fast.$seed" "$work/slow.$seed"
	echo "ok   the speed patch: seed $seed, $(od -An -v -tx8 -w8 "$work/slow.$seed" | sort -u | wc -l) different frames, the same with and without it"
done
