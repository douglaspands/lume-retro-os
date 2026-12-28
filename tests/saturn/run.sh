#!/bin/sh
# Headless run of the Saturn emulator package on a PC, inside a container of its architecture:
# software OpenGL ES (llvmpipe), no display, the sound written to a file.
#
#   run.sh <package.apk or binary> <output folder> [emulator arguments, the disc with -i]
#
# The container needs the package's libraries, Mesa with llvmpipe, gcc and the dev files of
# SDL2, libpng and Mesa. See probe.c for PROBE_KEYS, PROBE_EVERY and PROBE_LAST.
#   LIMIT      seconds before the run is stopped (default 600)
#   RUN_HOME   home folder to keep between runs (default: a new one in the output folder)
here=$(dirname "$0")
apk=$1 out=$2
[ $# -ge 2 ] || { echo "usage: $0 <package.apk> <output folder> [emulator arguments]" >&2; exit 2; }
shift 2
mkdir -p "$out" "${RUN_HOME:-$out/home}" /run/xdg || exit 1
exec >"$out/log.txt" 2>&1
case $apk in
*.apk) apk add --quiet --allow-untrusted --no-network "$apk" || exit 1 ;;
*) cp "$apk" /usr/bin/yabasanshiro || exit 1 ;;
esac
gcc -O2 -shared -fPIC -o /run/probe.so "$here/probe.c" -lSDL2 -lpng -lGLESv2 -ldl || exit 1

export HOME="${RUN_HOME:-$out/home}" PROBE_DIR="$out" XDG_RUNTIME_DIR=/run/xdg
export SDL_VIDEO_DRIVER=offscreen SDL_VIDEODRIVER=offscreen EGL_PLATFORM=surfaceless
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe
export SDL_AUDIO_DRIVER=dummy SDL_AUDIODRIVER=dummy
LD_PRELOAD=/run/probe.so timeout "${LIMIT:-600}" /usr/bin/yabasanshiro "$@"
echo "EXIT $?"
