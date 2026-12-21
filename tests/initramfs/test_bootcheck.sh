#!/bin/busybox sh
# The BOOT check of "Optimize now" (launcher-adjustments 15.12): boot_request of
# initramfs/lib/storage.sh on a real FAT32 volume with lost clusters (directory entries removed
# without freeing their chains, as a push replaced by an older one or a power cut leaves them),
# with the fsck.fat of the builder (dosfstools 4.2, the version built static for the initramfs).
# The read-write mount of BOOT is faked with mtools on the card image.
# Runs in the builder container: busybox sh tests/initramfs/test_bootcheck.sh
set -u
cd "$(dirname "$0")"
. ../../initramfs/lib/storage.sh
export TMPDIR=$(mktemp -d)
export MTOOLS_SKIP_CHECK=1
W=$TMPDIR
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

S=2048                    # start of BOOT on the fake card
SIZE=131072               # 64 MiB: FAT32 with 512-byte clusters
OFF=$(( S * 512 ))
C=$W/card
B=$W/boot                 # the BOOT mount point
M=$W/roms                 # ROMS, a directory
CALLS=$W/calls
le() { set -- $(dd if="$1" bs=1 skip="$2" count="$3" 2>/dev/null | hexdump -v -e '/1 "%u "'); local v=0 m=1 b; for b; do v=$(( v + b * m )); m=$(( m * 256 )); done; echo $v; }
p1() { dd if="$C" bs=512 skip=$S count=$SIZE 2>/dev/null; }
p1_sum() { p1 | md5sum | cut -d' ' -f1; }
mt() { echo "$C@@$OFF"; }
# the clusters the volume says it uses (what df sees): all of them less the free count of the
# FSInfo sector (fsck.fat -n prints the count it would leave, not the one on the card)
used() { p1 > "$W/p1now"; echo $(( $(le "$W/p1now" 32 4) / $(le "$W/p1now" 13 1) - $(le "$W/p1now" 1000 4) )); }
clean() { with_part "$C" 1 fsck.fat -n > /dev/null 2>&1; }
recs() { mdir -b -i "$(mt)" ::/ 2>/dev/null | grep -c 'FSCK[0-9]*\.REC'; }
same_files() {
	local f
	for f in A.BIN SLOT.BIN DIR/B.BIN; do
		rm -f "$W/out"; mcopy -n -i "$(mt)" "::/$f" "$W/out" 2>/dev/null || return 1
		cmp -s "$W/out" "$W/src/$(basename "$f")" || return 1
	done
}

# card <lost>: BOOT with three files that stay and, with lost=1, two files whose root entries are
# marked deleted while the FAT keeps their chains (4000768 bytes of lost clusters)
LOST=4000768
card() {
	rm -f "$C" "$W/p1"; truncate -s 80M "$C"; truncate -s 64M "$W/p1"
	printf 'label: dos\nlabel-id: 0x1a2b3c4d\nstart=%s, size=%s, type=c\n' $S $SIZE | sfdisk -q "$C"
	mkfs.vfat -F 32 -s 1 -n BOOT "$W/p1" > /dev/null
	mcopy -i "$W/p1" "$W/src/A.BIN" "$W/src/SLOT.BIN" "$W/src/LOST1.BIN" "$W/src/LOST2.BIN" ::/
	mmd -i "$W/p1" ::/DIR
	mcopy -i "$W/p1" "$W/src/B.BIN" ::/DIR/
	if [ "$1" = 1 ]; then
		local root i
		root=$(( ($(le "$W/p1" 14 2) + $(le "$W/p1" 16 1) * $(le "$W/p1" 36 4)) * 512 ))
		for i in 0 1 2 3 4 5 6 7; do
			case "$(dd if="$W/p1" bs=1 skip=$(( root + i * 32 )) count=11 2>/dev/null)" in
			"LOST1   BIN"|"LOST2   BIN") printf '\345' | dd of="$W/p1" bs=1 seek=$(( root + i * 32 )) conv=notrunc 2>/dev/null ;;
			esac
		done
	fi
	dd if="$W/p1" of="$C" bs=512 seek=$S conv=notrunc 2>/dev/null
	rm -rf "$M" "$B"; mkdir -p "$M/system/card" "$M/logs" "$B"
	echo 41 > "$M/logs/.boot"; echo 41 > "$M/system/card/check-next-boot"; : > "$CALLS"
}

# fake vfat mount: the FSCK files of the root are copied into the mount point, and the ones
# deleted there are deleted on the card at the unmount
mount() {
	echo "mount $*" >> "$CALLS"
	case "$*" in *remount*) return 0 ;; esac
	[ -z "${RW_FAILS:-}" ] || return 1
	local f
	mdir -b -i "$(mt)" ::/ 2>/dev/null | sed -n 's|^::/\(FSCK[0-9]*\.REC\)$|\1|p' > "$W/mounted"
	while read -r f; do mcopy -n -i "$(mt)" "::/$f" "$B/$f"; done < "$W/mounted"
}
umount() {
	echo "umount $*" >> "$CALLS"
	[ -z "${UMOUNT_FAILS:-}" ] || return 1
	local f
	while read -r f; do [ -e "$B/$f" ] || mdel -i "$(mt)" "::/$f"; done < "$W/mounted"
	rm -f "$B"/*
}
b_off() { echo "boot off" >> "$CALLS"; [ -z "${BOOT_BUSY:-}" ]; }
b_on() { echo "boot on" >> "$CALLS"; }
run() { boot_request "$C" "$M" "$B" b_off b_on 2> "$W/log"; RC=$?; }
result() { cat "$M/system/card/last-boot-check"; }

mkdir -p "$W/src"
head -c 300000 /dev/urandom > "$W/src/A.BIN"
head -c 1048576 /dev/urandom > "$W/src/SLOT.BIN"
head -c 2000000 /dev/urandom > "$W/src/LOST1.BIN"
head -c 2000000 /dev/urandom > "$W/src/LOST2.BIN"
head -c 70000 /dev/urandom > "$W/src/B.BIN"

# the reference: the same card with the two files deleted the right way
card 0
mdel -i "$(mt)" ::/LOST1.BIN ::/LOST2.BIN
WANT=$(used)

### 1. Lost clusters: taken back, their FSCK files deleted, the files byte by byte
card 1
check "lost: the card has lost clusters" '! clean && [ "$(used)" -gt "$WANT" ]'
run
check "lost: ok with the bytes recovered" '[ $RC = 0 ] && [ "$(result)" = "ok $LOST" ] && [ ! -e "$M/system/card/last-boot-check.tmp" ]'
check "lost: clean after, the space of a right delete" 'clean && [ "$(used)" = "$WANT" ]'
check "lost: no FSCK file left" '[ "$(recs)" = 0 ]'
check "lost: the files byte by byte" 'same_files'
check "lost: BOOT off, read-write for the FSCK files, on again" '[ "$(tr "\n" "|" < "$CALLS")" = "boot off|mount -t vfat -o rw,noatime ${C}1 $B|umount $B|boot on|" ]'
check "lost: in the log" '[ "$(cat "$W/log")" = "lume: ROMS requested: BOOT checked: errors corrected, $LOST bytes of lost clusters into FSCK files
lume: ROMS requested: BOOT recovered: $LOST bytes" ]'
check "lost: the request is left for roms_request" '[ -e "$M/system/card/check-next-boot" ]'
SUM=$(p1_sum)
run
check "lost: the next check finds it clean, nothing written" '[ "$(result)" = "ok 0" ] && [ "$(p1_sum)" = "$SUM" ] && [ "$(cat "$W/log")" = "lume: ROMS requested: BOOT checked: clean" ]'

### 2. No request: one file test
card 1
rm "$M/system/card/check-next-boot"
SUM=$(p1_sum)
run
check "no request: nothing done" '[ $RC = 0 ] && [ ! -s "$CALLS" ] && [ ! -s "$W/log" ] && [ ! -e "$M/system/card/last-boot-check" ] && [ "$(p1_sum)" = "$SUM" ]'

### 3. BOOT in use: not checked, not mounted again
card 1
SUM=$(p1_sum)
BOOT_BUSY=1 run
check "busy: fail, BOOT untouched" '[ $RC = 0 ] && [ "$(result)" = "fail BOOT is in use" ] && [ "$(p1_sum)" = "$SUM" ] && [ "$(cat "$CALLS")" = "boot off" ]'

### 4. Not a FAT volume (or errors fsck.fat cannot correct): fail, nothing else
card 0
dd if=/dev/zero of="$C" bs=512 seek=$S count=64 conv=notrunc 2>/dev/null
SUM=$(p1_sum)
run
check "not FAT: fail, untouched, no read-write mount" '[ "$(result)" = "fail errors left" ] && [ "$(p1_sum)" = "$SUM" ] && [ "$(tr "\n" "|" < "$CALLS")" = "boot off|boot on|" ]'
check "not FAT: in the log" 'grep -q "^lume: ROMS requested: BOOT checked: uncorrected errors (code [0-9]*)$" "$W/log"'

### 5. BOOT does not mount read-write: the FSCK files stay, and the next request deletes them
card 1
RW_FAILS=1 run
check "rw fails: fail, the volume clean, the FSCK files kept" '[ "$(result)" = "fail BOOT not mounted to delete the FSCK files" ] && clean && [ "$(recs)" = 2 ] && same_files'
run
check "rw fails: the next request deletes and counts them" '[ "$(result)" = "ok $LOST" ] && [ "$(recs)" = 0 ] && [ "$(used)" = "$WANT" ]'

### 6. BOOT does not unmount: read-only again, not mounted twice
card 1
UMOUNT_FAILS=1 run
check "umount fails: remount read-only, no second mount" '[ "$(tr "\n" "|" < "$CALLS")" = "boot off|mount -t vfat -o rw,noatime ${C}1 $B|umount $B|mount -o remount,ro $B|" ] && grep -q "ERROR: failed to unmount BOOT after the check" "$W/log"'

### 7. Power cut after fsck.fat, before the FSCK files are deleted: the next boot finishes
card 1
with_part "$C" 1 fsck.fat -a > /dev/null 2>&1
check "cut after fsck: the FSCK files on the card" '[ "$(recs)" = 2 ] && clean'
run
check "cut after fsck: the next boot deletes them and counts them" '[ "$(result)" = "ok $LOST" ] && [ "$(recs)" = 0 ] && [ "$(used)" = "$WANT" ] && same_files'

### 8. Power cut in the middle of the writes of fsck.fat: the card holds the new bytes up to a
### point and the old ones after it (in the first FAT, between the FATs, in the second FAT, before
### the root directory); the next boot finishes the work
card 1
p1 > "$W/old"
cp "$W/old" "$W/new"
fsck.fat -a "$W/new" > /dev/null 2>&1
FAT=$(( $(le "$W/old" 14 2) * 512 )); FSZ=$(( $(le "$W/old" 36 4) * 512 )); ROOT=$(( FAT + 2 * FSZ ))
for cut in 1024 $(( FAT + FSZ / 2 )) $(( FAT + FSZ )) $(( FAT + FSZ + FSZ / 2 )) $ROOT; do
	cp "$W/old" "$W/torn"
	head -c "$cut" "$W/new" | dd of="$W/torn" conv=notrunc 2>/dev/null
	dd if="$W/torn" of="$C" bs=512 seek=$S conv=notrunc 2>/dev/null
	echo 41 > "$M/system/card/check-next-boot"; : > "$CALLS"
	run
	check "cut at byte $cut: finished at the next boot" '[ "${RC}" = 0 ] && [ "$(result | cut -d" " -f1)" = ok ] && clean && [ "$(recs)" = 0 ] && [ "$(used)" = "$WANT" ] && same_files'
done

### 9. boot_rec_drop alone: only the FSCK files of the root, their sizes summed
rm -rf "$B"; mkdir -p "$B/sub"
head -c 1000 /dev/zero > "$B/FSCK0000.REC"; head -c 24 /dev/zero > "$B/fsck0001.rec"
: > "$B/FSCK.REC"; : > "$B/sub/FSCK0002.REC"; : > "$B/SYSTEM"
check "rec drop: 1024 bytes, only the FSCK files" '[ "$(boot_rec_drop "$B")" = 1024 ] && [ ! -e "$B/FSCK0000.REC" ] && [ ! -e "$B/fsck0001.rec" ] && [ -e "$B/FSCK.REC" ] && [ -e "$B/sub/FSCK0002.REC" ] && [ -e "$B/SYSTEM" ]'
check "rec drop: none is 0" '[ "$(boot_rec_drop "$B/sub/..")" = 0 ]'

### 10. The init: the BOOT check of the request before the ROMS check, which deletes the request
unset -f mount umount
INIT=../../initramfs/init
line_of() { grep -n "$1" "$INIT" | head -n 1 | cut -d: -f1; }
check "init: boot_request right before roms_request" '[ $(( $(line_of "^		boot_request \"\$DISK\" /roms /boot boot_off boot_on$") + 1 )) = "$(line_of "roms_request \"\$DISK\"")" ]'
check "init: BOOT mounted read-only before it" '[ "$(line_of "^mount -t vfat -o ro,noatime \"\$BOOT\" /boot")" -lt "$(line_of "boot_request")" ]'

rm -rf "$W"
echo "$FAILS failure(s)"
[ $FAILS = 0 ]
