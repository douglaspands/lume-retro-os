#!/bin/bash
# glibc-port-isolation 2.2/2.3: run as a glibc port (listed in the doomengines port.json on the
# test card, so port-run takes the glibc path through lume-glibc). Writes its findings to
# isolation-test.log in the port folder, then makes the loader fail on a missing library so
# game-end writes the "glibc library missing" event. No game is played.
GAMEDIR="$PWD/doomengines"
LOG="$GAMEDIR/isolation-test.log"
ARCH=$(uname -m)
case "$ARCH" in
aarch64) LOADER=/lib/ld-linux-aarch64.so.1 TRIPLET=aarch64-linux-gnu MUSL=aarch64 ;;
*) LOADER=/lib/ld-linux-armhf.so.3 TRIPLET=arm-linux-gnueabihf MUSL=armhf ;;
esac
{
	echo "arch=$ARCH"
	# 1. an Alpine library (jq's) is hidden from /usr/lib, and visible in the musl copy
	[ -e /usr/lib/libjq.so.1 ] && echo "alpine_lib_in_usr_lib=visible" || echo "alpine_lib_in_usr_lib=hidden"
	[ -e /opt/lume-musl/usr-lib/libjq.so.1 ] && echo "alpine_lib_in_copy=visible" || echo "alpine_lib_in_copy=missing"
	# 2. musl programs still run (jq needs libjq and libonig from /usr/lib)
	jq -n 1 >/dev/null 2>&1 && echo "musl_jq=runs" || echo "musl_jq=fails"
	echo "musl_path=$(tr '\n' ' ' < /etc/ld-musl-$MUSL.path 2>/dev/null)"
	# 3. the glibc loader cannot find the Alpine library any more
	if "$LOADER" --preload libjq.so.1 --list "/usr/lib/$TRIPLET/libz.so.1" 2>&1 | grep -q "cannot be preloaded"; then
		echo "glibc_preload_alpine_lib=not_found"
	else
		echo "glibc_preload_alpine_lib=loaded"
	fi
} > "$LOG" 2>&1
# 4. a real missing library: gzdoom without the port's own libs folder (its libfluidsynth is
# only there); the loader message goes to the frontend log, and game-end makes the event
if [ "$ARCH" = aarch64 ]; then
	cd "$GAMEDIR/engines/gzdoom_4.14.2" || exit 1
	exec ./gzdoom -iwad "$GAMEDIR/iwads/FREEDOOM1.WAD"
fi
# the GA36 has no gzdoom (aarch64 only): the base's loader running a base library that needs
# a name only Alpine has is not available, so only the checks above count there
exit 0
