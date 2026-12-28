#!/bin/sh
# What the emulator does with a disc that is missing or damaged: it must say why and leave, or
# go on with read errors, and never crash. Same container as run.sh.
#
#   bad-discs.sh <package.apk or binary> <output folder> <a good .chd>
#
# The damaged copies live only in the container.
here=$(dirname "$0")
apk=$1 out=$2 disc=$3
[ $# -eq 3 ] || { echo "usage: $0 <package.apk or binary> <output folder> <disc.chd>" >&2; exit 2; }
tmp=/run/bad-discs
mkdir -p "$tmp" "$out" || exit 1
size=$(stat -c %s "$disc")

: >"$tmp/empty.chd"
dd if=/dev/urandom of="$tmp/garbage.chd" bs=64k count=16 2>/dev/null
dd if="$disc" of="$tmp/short.chd" bs=1M count=$((size / 1048576 / 3)) 2>/dev/null
# whole, with 64 KiB of noise in every 512 KiB after the first and before the hunk map at the end
cp "$disc" "$tmp/noise.chd"
at=16
while [ $((at * 65536)) -lt $((size - 4 * 1048576)) ]; do
	dd if=/dev/urandom of="$tmp/noise.chd" bs=64k count=1 seek=$at conv=notrunc 2>/dev/null
	at=$((at + 8))
done

failed=0
for name in missing empty garbage short noise; do
	LIMIT=${LIMIT:-90} PROBE_LAST=${PROBE_LAST:-200} LUME_SATURN_STATS= \
		sh "$here/run.sh" "$apk" "$out/$name" -i "$tmp/$name.chd"
	code=$(sed -n 's/^EXIT //p' "$out/$name/log.txt")
	reason=$(grep -m 1 '^yabasanshiro:' "$out/$name/log.txt")
	result=ok
	# 124 is the time limit and 128 or more a signal
	case $code in 124 | 12[89] | 1[3-9]? | '') result=FAILED ;; esac
	[ -n "$reason" ] || result=FAILED
	# only the disc with holes may go on; the others have nothing to play
	[ "$name" = noise ] || [ "$code" = 1 ] || result=FAILED
	[ "$result" = ok ] || failed=1
	echo "$result $name: exit=$code $reason"
done
exit $failed
