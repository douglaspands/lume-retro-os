#!/bin/sh
# Task 2.2: every local core loads in RetroArch (dlopen + libretro API), with no content.
# Runs in an alpine:<container.ALPINE_VERSION> container with /repo (out/repo) and /keys mounted.
set -u
cp /keys/lume.rsa.pub /etc/apk/keys/
# Nintendo 64 and PSP (psp-n64-portmaster 2.4): only their _lume builds exist in the image
# Doom (doom-core): the upstream build and the _lume one are both in the image and ship the
# same prboom.wad seed, so installing them together also checks their replaces=
CORES="snes9x2005-plus genesis-plus-gx picodrive fbneo pcsx-rearmed fbalpha2012-cps1 fbalpha2012-cps2 fbalpha2012-neogeo mednafen-pce-fast fbalpha2012 mame2003-plus mame2000 parallel-n64-lume mupen64plus-next-lume ppsspp-lume prboom prboom-lume"
# The LTO variants of the _lume builds (lume-gpu 5.2, lume_tool.cores_lume): built for the
# consoles only, so they load only in an armv7 or aarch64 container (podman --platform
# linux/arm/v7 or linux/arm64, with out/repo/<arch>); the x86_64 run skips them
LTO_CORES="fceumm-lto-lume nestopia-lto-lume gambatte-lto-lume gpsp-lto-lume snes9x2005-plus-lto-lume genesis-plus-gx-lto-lume picodrive-lto-lume fbneo-lto-lume fbalpha2012-lto-lume fbalpha2012-cps1-lto-lume fbalpha2012-cps2-lto-lume fbalpha2012-neogeo-lto-lume pcsx-rearmed-lto-lume mednafen-pce-fast-lto-lume mame2003-plus-lto-lume mame2000-lto-lume stella-lto-lume parallel-n64-lto-lume mupen64plus-next-lto-lume prboom-lto-lume"
case "$(apk --print-arch)" in
armv7|aarch64) CORES="$CORES $LTO_CORES" ;;
esac
PKGS="retroarch"
for c in $CORES; do PKGS="$PKGS libretro-$c"; done
apk add -q -X /repo $PKGS >/dev/null || exit 1

cat > /tmp/null.cfg <<'EOF'
video_driver = "null"
audio_driver = "null"
input_driver = "null"
menu_driver = "null"
EOF
FAILS=0
for so in /usr/lib/libretro/*_libretro.so; do
	name=$(basename "$so" _libretro.so)
	log=$(timeout 20 retroarch --appendconfig /tmp/null.cfg -L "$so" --max-frames=1 --verbose 2>&1)
	# Loaded: dlopen worked and the core answered (runs one frame or asks for content).
	if echo "$log" | grep -q "Loading dynamic libretro core" \
		&& ! echo "$log" | grep -q "Failed to open libretro core"; then
		echo "PASS $name"
	else
		echo "FAIL $name"; echo "$log" | tail -n 5; FAILS=$((FAILS + 1))
	fi
done
for c in $CORES; do
	f=/usr/lib/libretro/$(echo "$c" | tr - _)_libretro.so
	[ -f "$f" ] || { echo "FAIL missing $f"; FAILS=$((FAILS + 1)); }
done
echo "failures: $FAILS"
[ $FAILS -eq 0 ]
