#!/bin/sh
# Builds, inside the container of the builds (lume-builder, x86_64), a RetroArch without screen and
# sound for netplay.py, and its test core. The libraries go along, so it runs outside of it too.
#
#   netplay_build.sh <RetroArch source, patched> <name of this version> <output folder>
#
# netplay.py wants two versions: `before` (the patches up to 0038) and `after` (all of them).
# JOBS: parallel jobs (default 2). The container has no kernel headers: mount linux, asm and
# asm-generic of the PC's /usr/include read-only.
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=$1 name=$2
mkdir -p "$3/lib"
out=$(cd "$3" && pwd)
cd "$src"
# buttons of a player who never stops: others every 1/8 s, from the seed of the console
if ! grep -q RA_TEST_SEED input/drivers/test_input.c; then
	awk '
	/^#include <formats\/rjson.h>$/ { print; print "#include <features/features_cpu.h>"; next }
	/^   if \(port <= 0\)$/ && !done {
		print "   if (port == 0 && device == RETRO_DEVICE_JOYPAD && id < 16 && getenv(\"RA_TEST_SEED\"))"
		print "   {"
		print "      uint32_t h = (uint32_t)(cpu_features_get_time_usec() / 125000) * 16 + id;"
		print "      h = (h ^ (uint32_t)atoi(getenv(\"RA_TEST_SEED\"))) * 2654435761u;"
		print "      return ((h ^ (h >> 13)) >> 7) % 4 == 0;"
		print "   }"
		done = 1
	}
	{ print }' input/drivers/test_input.c > test_input.new
	mv test_input.new input/drivers/test_input.c
fi
grep -q RA_TEST_SEED input/drivers/test_input.c
# a sound output with a clock of its own (netplay_pace.py)
if ! grep -q audio_paced audio/audio_driver.c; then
	sed -i -e "s|^audio_driver_t \*audio_drivers\[\] = {|#include \"$here/paced_audio.c\"\n&\n   \&audio_paced,|" audio/audio_driver.c
fi
grep -q '&audio_paced' audio/audio_driver.c
[ -f config.mk ] || ./configure --disable-discord --disable-vg --disable-videocore \
	--disable-x11 --disable-wayland --disable-qt --disable-sdl --disable-sdl2 --disable-pulse \
	--disable-jack --disable-oss --disable-alsa --disable-ffmpeg --disable-vulkan --disable-opengl1 \
	--disable-opengl --disable-ssl --disable-udev --disable-freetype --disable-egl --disable-kms \
	--enable-networking --enable-dynamic
make -j"${JOBS:-2}"
cp retroarch "$out/retroarch-$name"
gcc -O2 -shared -fPIC -Ilibretro-common/include -o "$out/state_core_libretro.so" "$here/state_core.c"
cp -L /lib/ld-musl-x86_64.so.1 "$out/lib/"
for lib in libstdc++.so.6 libgcc_s.so.1; do
	[ ! -e "/usr/lib/$lib" ] || cp -L "/usr/lib/$lib" "$out/lib/"
done
echo "BUILT $name"
