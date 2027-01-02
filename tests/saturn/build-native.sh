#!/bin/sh
# Native x86_64 build of the emulator with the SH-2 interpreter, for the long runs that are too
# slow under QEMU. It proves nothing about the ARM recompiler.
#
#   build-native.sh <patched source tree> <libchdr source tree> <work folder>
#
# The binary is <work folder>/build/src/retro_arena/yabasanshiro.
here=$(dirname "$0")
src=$1 chdr=$2 work=$3
[ $# -eq 3 ] || { echo "usage: $0 <source tree> <libchdr tree> <work folder>" >&2; exit 2; }
mkdir -p "$work" || exit 1
rm -rf "$work/yabause"
cp -rp "$src/yabause" "$work/yabause" || exit 1
[ -d "$work/yabause/libchdr" ] || cp -r "$chdr" "$work/yabause/libchdr"
gcc -O2 -c -o "$work/no_dynarec.o" "$here/no_dynarec.c" || exit 1

export CXXFLAGS="-O2 -g -fno-strict-aliasing -D_GNU_SOURCE -Wno-error=format-security"
export CFLAGS="$CXXFLAGS -Wno-implicit-function-declaration -Wno-incompatible-pointer-types -Wno-int-conversion"
export LDFLAGS="-Wl,--allow-multiple-definition"
cmake -S "$work/yabause" -B "$work/build" -G Ninja -DCMAKE_BUILD_TYPE=None \
	-DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DGIT_SHA1=test -DYAB_PORTS=retro_arena \
	-DYAB_WANT_DYNAREC_DEVMIYAX=OFF -DSH2_DYNAREC=OFF -DYAB_WANT_VULKAN=OFF \
	-DYAB_WANT_OPENAL=OFF -DUSE_EGL=ON \
	-DCMAKE_CXX_STANDARD_LIBRARIES="$work/no_dynarec.o" || exit 1
cmake --build "$work/build" -j "${JOBS:-8}"
