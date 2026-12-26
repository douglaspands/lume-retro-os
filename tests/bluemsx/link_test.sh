#!/bin/sh
# neogeo-pocket-core 5.2: build tests/bluemsx/link_test.c with the core inside. Runs in a builder
# image, with the repository at /repo, the tarball in TARBALL and a folder at /out;
# tests/bluemsx/link_test.py calls it:
#   link_test.sh build      /out/<arch>/link_test, static, with the flags of the lto_lume package
#   link_test.sh old        /out/old/link_test, the same with the core before 0011-lume-key-map.patch,
#                           which has the messages of version 1
#   link_test.sh sanitize   /out/asan/link_test, with the address and undefined sanitizers
# JOBS limits the compiler (4).
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-bluemsx
OUT=${OUT:-/out}
arch=$(apk --print-arch)
src=$(mktemp -d)

commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
name=libretro-bluemsx-$commit.tar.gz
cp "$TARBALL" "$src/$name"
(cd "$src" && grep "  $name\$" "$APORT/APKBUILD" | sha512sum -c - >/dev/null)
tar -xzf "$src/$name" -C "$src" --strip-components=1
for p in "$APORT"/*.patch; do
	case "$1:${p##*/}" in
	old:0011-*) break ;;
	esac
	patch -s -F0 -d "$src" -p1 < "$p"
done

case "$1" in
build|old)
	. /usr/share/abuild/default.conf
	case "$arch" in
	armv7) cpu="-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard" ;;
	aarch64) cpu="-mcpu=cortex-a35" ;;
	*) cpu="" ;;
	esac
	here=$OUT/$arch
	[ "$1" = build ] || here=$OUT/old
	flags="$CFLAGS $cpu -flto=${JOBS:-4} -O2"
	link="-static $cpu -flto=${JOBS:-4} -O2"
	;;
sanitize)
	here=$OUT/asan
	# the core counts on the usual result of unaligned words, large shifts and overflows; what is
	# left is what can break memory
	flags="-O1 -g -w -fno-omit-frame-pointer -fsanitize=address,undefined -fno-sanitize=alignment,shift,signed-integer-overflow"
	link="-fsanitize=address,undefined"
	;;
*)
	echo "usage: link_test.sh build|old|sanitize" >&2
	exit 2
	;;
esac
make -s -C "$src" platform=unix PLATFORM_DEFINES="$flags" LDFLAGS="${link#-static }" -j"${JOBS:-4}"
mkdir -p "$here"
gcc -std=gnu99 $flags -Wall -Wextra -Wno-unused-function -I"$src/libretro-common/include" -c -o "$src/link_test.obj" \
	"$REPO/tests/bluemsx/link_test.c"
find "$src" -name '*.o' > "$src/objects"
g++ $link -o "$here/link_test" "$src/link_test.obj" @"$src/objects" -lm

seed=$OUT/seed
if [ ! -d "$seed" ]; then
	rm -rf "$seed.new"
	mkdir -p "$seed.new/Machines"
	cp -r "$src/system/bluemsx/Databases" "$seed.new/"
	for m in "MSX - C-BIOS" "MSX2 - C-BIOS" "MSX2+ - C-BIOS"; do
		cp -r "$src/system/bluemsx/Machines/$m" "$seed.new/Machines/"
	done
	for m in "COL - ColecoVision:coleco" MSX:msx MSX2:msx2 MSX2+:msx2p; do
		mkdir "$seed.new/Machines/${m%:*}"
		cp "$APORT/machine-${m#*:}.ini" "$seed.new/Machines/${m%:*}/config.ini"
	done
	mv "$seed.new" "$seed"
fi
