#!/bin/sh
# saturn-emulator 2.1: runs discs on the Saturn core of the package three times (threads, no
# threads, interpreter) and requires the same picture, sound and work RAM in every frame. The
# core is armv7: run inside the armv7 builder image, that QEMU executes on the PC.
#
#   .venv/bin/python tests/yabause/make_disc.py cache/tmp/saturn-test/a.iso --seed 7 --audio
#   podman run --rm --network=none -v "$PWD":/repo:ro,z -v "$PWD"/cache/tmp/saturn-test:/work:z \
#     localhost/lume-builder:3.25-armv7 sh /repo/tests/yabause/run_tests.sh CORE.so /work/a.cue
#
# SYSTEM: folder of the core's system files (default: an empty one, so the built-in BIOS code)
# FRAMES: default 3000. OUT: where the logs, sound and pictures stay (default /work/out)
# HOST_ARGS: more options of host.c, as --press 600:start. More discs may follow the first.
set -u
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-yabause
OUT=${OUT:-/work/out}
FRAMES=${FRAMES:-3000}
[ $# -ge 2 ] || { echo "usage: run_tests.sh CORE.so DISC..." >&2; exit 2; }
core=$1
shift
mkdir -p "$OUT/empty"
SYSTEM=${SYSTEM:-$OUT/empty}

commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
name=libretro-yabause-$commit.tar.gz
tarball=${TARBALL:-$REPO/.cache/distfiles/$name}
mkdir -p "$OUT/src"
tar -xzf "$tarball" -C "$OUT/src" --strip-components=1 \
	"yabause-$commit/yabause/src/libretro/libretro-common/include" || exit 2
gcc -O2 -g -Wall -Wextra -rdynamic -I"$OUT/src/yabause/src/libretro/libretro-common/include" \
	-o "$OUT/host" "$REPO/tests/yabause/host.c" -ldl || exit 2

status=0
fail() {
	echo "FAIL: $*"
	status=1
}
for disc in "$@"; do
	base=$OUT/$(basename "${disc%.*}")
	for mode in threads single interpreter; do
		case $mode in
		threads) set -- ;;
		single) set -- --set yabause_numthreads=1 --set yabause_sound_thread=disabled ;;
		interpreter) set -- --set yabause_sh2_core=interpreter ;;
		esac
		dir=$base-$mode
		rm -rf "$dir"
		mkdir -p "$dir"
		# shellcheck disable=SC2086 # HOST_ARGS is a list of words
		"$OUT/host" "$core" "$disc" --system "$SYSTEM" --save "$dir" --frames "$FRAMES" --threads \
			--log "$dir/log" --wav "$dir/sound.wav" --ram "$dir/ram" "$@" ${HOST_ARGS:-} \
			> "$dir/run.txt" 2>&1 &
	done
	wait
	for mode in threads single interpreter; do
		grep -q "^closed: " "$base-$mode/run.txt" || { fail "$base $mode did not end"; tail -n 5 "$base-$mode/run.txt"; }
		grep -q "^rate: .* right$" "$base-$mode/run.txt" || fail "$base $mode: sound and frame rate disagree"
	done
	for mode in single interpreter; do
		for file in log sound.wav ram; do
			if cmp "$base-threads/$file" "$base-$mode/$file"; then
				echo "PASS: $(basename "$base"): $file is the same with threads and $mode"
			else
				fail "$base: $file, threads against $mode"
			fi
		done
	done
	grep "^thread " "$base-threads/run.txt"
done
exit $status
