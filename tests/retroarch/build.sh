#!/bin/sh
# Builds, inside a container with gcc, make and Mesa's dev files, one RetroArch per version of the
# video thread, with the context driver without a screen, and the test core.
#
#   build.sh <RetroArch source, patched> <folder of versions> <output folder>
#
# A version is a folder with video_thread_wrapper.c and .h. JOBS: parallel jobs (default 2).
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=$1 versions=$2 out=$3
mkdir -p "$out"
cp "$here/no_screen_ctx.c" "$src/gfx/drivers_context/drm_ctx.c"
cd "$src"
# the scripted keys go by the readings of the pad: the frames stop in a pause, and so would the keys
sed -i 's/uint64_t curr_frame            = video_st->frame_count;/static uint64_t readings; uint64_t curr_frame = video_st ? readings++ : 0;/' \
	input/drivers/test_input.c
grep -q 'readings++' input/drivers/test_input.c
[ -f config.mk ] || LDFLAGS=-rdynamic ./configure --disable-builtinzlib --disable-discord \
	--disable-vg --disable-videocore --disable-x11 --disable-wayland --disable-qt --disable-sdl \
	--disable-sdl2 --disable-pulse --disable-jack --disable-oss --disable-alsa --disable-ffmpeg \
	--disable-vulkan --disable-opengl1 --disable-ssl --disable-udev --disable-freetype \
	--disable-networking --disable-cheevos --enable-dynamic --enable-egl --enable-kms --enable-opengles
for v in "$versions"/*/; do
	name=$(basename "$v")
	cp "$v/video_thread_wrapper.c" "$v/video_thread_wrapper.h" gfx/
	make -j"${JOBS:-2}"
	cp retroarch "$out/retroarch-$name"
	echo "BUILT $name"
done
gcc -O2 -shared -fPIC -Ilibretro-common/include -o "$out/picture_core.so" "$here/picture_core.c"
gcc -O2 -shared -fPIC -Ilibretro-common/include -o "$out/lines_core.so" "$here/lines_core.c"
echo "BUILT core"
