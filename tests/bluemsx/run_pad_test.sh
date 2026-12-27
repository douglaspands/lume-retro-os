#!/bin/sh
# msx-core 1.2, 1.4, 3.3 and 5.2: build the pinned blueMSX source with the Lume patches applied and run
# tests/bluemsx/{machine,pad,keys,picture}_test.c against the core. Run inside the builder image, with
# the repository at /repo; the pinned tarball comes from .cache/distfiles or from TARBALL:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/bluemsx/run_pad_test.sh
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-bluemsx
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
name=libretro-bluemsx-$commit.tar.gz
tarball=${TARBALL:-$REPO/.cache/distfiles/$name}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$tarball" "$work/$name"
(cd "$work" && grep "  $name\$" "$APORT/APKBUILD" | sha512sum -c -)
tar -xzf "$work/$name" -C "$work"
src=$work/blueMSX-libretro-$commit
for p in "$APORT"/*.patch; do
	patch -s -F0 -d "$src" -p1 < "$p"
done
make -s -C "$src" platform=unix PLATFORM_DEFINES="-O2 -w" -j"$(nproc)"

# the seed of the package: C-BIOS and our machines, no proprietary file
seed=$work/bios
mkdir -p "$seed/Machines/COL - ColecoVision" "$seed/Machines/MSX" "$seed/Machines/MSX2" \
	"$seed/Machines/MSX2+" "$work/saves" "$work/machine"
cp -r "$src/system/bluemsx/Databases" "$seed/"
for m in "MSX - C-BIOS" "MSX2 - C-BIOS" "MSX2+ - C-BIOS"; do
	cp -r "$src/system/bluemsx/Machines/$m" "$seed/Machines/"
done
cp "$APORT/machine-coleco.ini" "$seed/Machines/COL - ColecoVision/config.ini"
cp "$APORT/machine-msx.ini" "$seed/Machines/MSX/config.ini"
cp "$APORT/machine-msx2.ini" "$seed/Machines/MSX2/config.ini"
cp "$APORT/machine-msx2p.ini" "$seed/Machines/MSX2+/config.ini"

gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/machine_test" \
	"$REPO/tests/bluemsx/machine_test.c" "$src/bluemsx_libretro.so" -lm -Wl,-rpath,"$src"
gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/pad_test" \
	"$REPO/tests/bluemsx/pad_test.c" "$src/bluemsx_libretro.so" -Wl,-rpath,"$src"
gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/keys_test" \
	"$REPO/tests/bluemsx/keys_test.c" "$src/bluemsx_libretro.so" -Wl,-rpath,"$src"
gcc -std=gnu99 -O1 -g -Wall -Wextra -Wno-missing-field-initializers -I"$src" -I"$src/libretro-common/include" \
	-I"$src/Src/Input" -I"$src/Src/Common" -I"$src/deps/zlib" -c -o "$work/keys_code_test.obj" "$REPO/tests/bluemsx/keys_code_test.c"
(cd "$src" && g++ -o "$work/keys_code_test" "$work/keys_code_test.obj" Src/Media/Sha1.o deps/zlib/*.o)
gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/picture_test" \
	"$REPO/tests/bluemsx/picture_test.c" "$src/bluemsx_libretro.so" -lm -Wl,-rpath,"$src"
status=0
# no key map of this machine: the ones that keys_test makes are its own
# nor the mouse of this machine
export LUME_INPUT_DEVICES="$work/none"
export LUME_KEYS_DIR="$work/none" LUME_KEYS_CARD_TABLE="$work/none" LUME_KEYS_TABLE="$work/none"
# before pad_test, which puts a fake coleco.rom in the seed
"$work/machine_test" "$seed" "$src/system/bluemsx/Machines/MSX2+/config.ini" "$work/machine" || status=1
"$work/pad_test" msx "$seed" "$work/saves" || status=1
"$work/pad_test" coleco "$seed" "$work/saves" || status=1
"$work/pad_test" mouse "$seed" "$work/saves" || status=1
"$work/keys_code_test" "$work/machine" || status=1
"$work/keys_test" msx "$seed" "$work/saves" || status=1
"$work/keys_test" coleco "$seed" "$work/saves" || status=1
"$work/picture_test" msx "$seed" "$work/saves" || status=1
"$work/picture_test" coleco "$seed" "$work/saves" || status=1
exit $status
