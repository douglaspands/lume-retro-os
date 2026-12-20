#!/bin/busybox sh
# Growing the games partition (launcher-adjustments 15.11): lume-exfatgrow and roms_expand of
# initramfs/lib/storage.sh on real exFAT volumes in sparse image files.
# Runs in the builder container: busybox sh tests/initramfs/test_expand.sh
set -u
cd "$(dirname "$0")"
. ../../initramfs/lib/storage.sh
export TMPDIR=$(mktemp -d)
W=$TMPDIR
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

cc -O2 -Wall -Wextra -Werror -o "$W/grow" ../../aports/lume-initramfs-static/lume-exfatgrow.c || exit 1
EXFATGROW=$W/grow
S=2048                    # start of partition 2 in the fake cards of part 2
sum() { md5sum < "$1" | cut -d' ' -f1; }
clean() { fsck.exfat -n "$1" > "$W/fsck.out" 2>&1; }
bytes() { dd if="$1" bs=1 skip="$2" count="$3" 2>/dev/null | hexdump -v -e '/1 "%02x"'; }
le32() { set -- $(dd if="$1" bs=1 skip="$2" count=4 2>/dev/null | hexdump -v -e '/1 "%u "'); echo $(( $1 + $2 * 256 + $3 * 65536 + $4 * 16777216 )); }

# vol <file> <MiB>: an exFAT volume with 4 KiB clusters (one bitmap cluster covers 128 MiB), and
# garbage in the gap between the FAT and the clusters, as a card that had other data
vol() {
	local fat heap
	rm -f "$1"; truncate -s "$2M" "$1"
	mkfs.exfat -c 4K -L ROMS "$1" > /dev/null || exit 1
	fat=$(( $(le32 "$1" 80) + $(le32 "$1" 84) )); heap=$(le32 "$1" 88)
	tr '\000' '\377' < /dev/zero | dd of="$1" bs=512 seek="$fat" count=$(( heap - fat )) iflag=fullblock conv=notrunc 2>/dev/null
}

### 1. The program on a bare volume
V=$W/vol
vol "$V" 64
check "volume: clean before" 'clean "$V"'
N=$(le32 "$V" 92)
HEAP=$(le32 "$V" 88)
check "plan: nothing after it" '[ "$("$W/grow" --plan "$V" 0)" = "none 0 131072" ]'
SUM=$(sum "$V")
P=$("$W/grow" --plan "$V" 65536)
check "plan: all of 32 MiB" '[ "$P" = "all 33554432 196608" ]'
check "plan: writes nothing" '[ "$(sum "$V")" = "$SUM" ]'
P=$("$W/grow" --plan "$V" 1000000)
check "plan: part, up to the end of the bitmap cluster" '[ "$P" = "part $(( (32768 - N) * 4096 )) $(( HEAP + 32768 * 8 ))" ]'
check "plan: bad number refused" '! "$W/grow" --plan "$V" 12x 2>/dev/null && ! "$W/grow" --plan "$V" "" 2>/dev/null'

cp "$V" "$W/orig"; truncate -s 96M "$V"
R=$("$W/grow" --grow "$V" "$W/bak"); RC=$?
check "grow: done" '[ $RC = 0 ] && [ "$R" = "all 33554432 196608" ]'
check "grow: clean after" 'clean "$V"'
check "grow: cluster count and length" '[ "$(le32 "$V" 92)" = $(( N + 8192 )) ] && [ "$(le32 "$V" 72)" = 196608 ]'
check "grow: both boot regions equal" '[ "$(bytes "$V" 0 6144)" = "$(bytes "$V" 6144 6144)" ]'
check "grow: not dirty" '[ "$(bytes "$V" 106 2)" = 0000 ]'
check "grow: the same serial and label" '[ "$(bytes "$V" 100 4)" = "$(bytes "$W/orig" 100 4)" ] && exfatlabel "$V" 2>/dev/null | grep -q ROMS'
# only the tables change: every old cluster but the bitmap (cluster 2) and the root directory
ROOT=$(le32 "$V" 96)
cmp -l "$W/orig" "$V" 2>/dev/null | awk -v h="$HEAP" -v r="$ROOT" '
	{ b = $1 - 1; if (b >= h * 512) { c = int((b - h * 512) / 4096) + 2; if (c != 2 && c != r) n++ } } END { exit n > 0 }'
check "grow: no other cluster touched" '[ $? = 0 ]'
check "grow: nothing left to do" '[ "$("$W/grow" --plan "$V" 0)" = "none 0 196608" ]'
"$W/grow" --restore "$V" "$W/bak"; RC=$?
truncate -s 64M "$V"
check "restore: byte by byte" '[ $RC = 0 ] && cmp -s "$V" "$W/orig"'

# the new clusters are usable: a second growth, and the bitmap bits of the first are free
truncate -s 96M "$V"; "$W/grow" --grow "$V" "$W/bak" > /dev/null
truncate -s 112M "$V"; "$W/grow" --grow "$V" "$W/bak" > /dev/null
check "grow twice: clean" 'clean "$V" && [ "$(le32 "$V" 92)" = $(( N + 12288 )) ]'
truncate -s 600M "$V"
R=$("$W/grow" --grow "$V" "$W/bak")
check "grow to the limit of the tables: part, clean" '[ "${R%% *}" = part ] &&[ "$(le32 "$V" 92)" = 32768 ] && clean "$V"'
check "grow at the limit: none" '[ "$("$W/grow" --grow "$V" "$W/bak" | cut -d" " -f1)" = none ]'

### 1b. Refusals: nothing written, exit 1
refuse() {  # name, offset, printf bytes, expected reason; the checksum is made right when $5 is set
	cp "$W/orig" "$V"; truncate -s 96M "$V"
	printf "$3" | dd of="$V" bs=1 seek="$2" conv=notrunc 2>/dev/null
	SUM=$(sum "$V"); rm -f "$W/bak2"
	OUT=$("$W/grow" --grow "$V" "$W/bak2" 2>&1); RC=$?
	check "refused: $1" '[ $RC = 1 ] && [ "$OUT" = "refused: '"$4"'" ] && [ "$(sum "$V")" = "$SUM" ] && [ ! -e "$W/bak2" ]'
}
refuse "dirty" 106 '\002' "the volume is dirty"
check "plan --mounted accepts the dirty flag" '[ "$("$W/grow" --plan --mounted "$V" 0 | cut -d" " -f1)" = all ] && ! "$W/grow" --plan "$V" 0 2>/dev/null'
refuse "media failure" 106 '\004' "the volume reports a media failure"
refuse "TexFAT" 110 '\002' "2 FATs (TexFAT)"
refuse "4 KiB sectors" 108 '\014' "sector size is not 512"
refuse "not exFAT" 3 'NTFS' "not exFAT"
refuse "boot checksum" 93 '\001' "bad boot checksum"
# the bitmap (cluster 2) chained to another cluster that is not the next one
refuse "bitmap not contiguous" $(( $(le32 "$W/orig" 80) * 512 + 8 )) '\011\000\000\000' "the allocation bitmap is not contiguous"
cp "$W/orig" "$V"; truncate -s 96M "$V"; SUM=$(sum "$V")
OUT=$("$W/grow" --grow "$V" "$W/no/such/folder" 2>&1); RC=$?
check "refused: no place for the backup" '[ $RC = 1 ] && [ "$(sum "$V")" = "$SUM" ]'
"$W/grow" --grow "$V" "$W/bak" > /dev/null; SUM=$(sum "$V")
head -c 3000 "$W/bak" > "$W/short"; OUT=$("$W/grow" --restore "$V" "$W/short" 2>&1); RC=$?
check "restore: a truncated backup changes nothing" '[ $RC = 1 ] && [ "$OUT" = "refused: bad backup" ] && [ "$(sum "$V")" = "$SUM" ]'

### 2. roms_expand on a whole card: BOOT + ROMS, and a copied card with space after ROMS
card() {  # <MiB of the card>: ROMS of 64 MiB at sector 2048 * 9
	C=$W/card; S=18432
	vol "$W/p2" 64
	rm -f "$C"; truncate -s "$1M" "$C"
	printf 'label: dos\nlabel-id: 0x1a2b3c4d\nstart=2048, size=16384, type=c\nstart=%s, size=131072, type=7\n' "$S" | sfdisk -q "$C"
	dd if="$W/p2" of="$C" bs=512 seek="$S" conv=notrunc 2>/dev/null
	printf 'boot code' | dd of="$C" conv=notrunc 2>/dev/null
	M=$W/roms; rm -rf "$M"; mkdir -p "$M/system/card" "$M/logs"
	echo 41 > "$M/logs/.boot"; echo 41 > "$M/system/card/expand-next-boot"; : > "$CALLS"
}
CALLS=$W/calls
umount() { echo "umount" >> "$CALLS"; [ -z "${UMOUNT_FAILS:-}" ]; }
m_roms() { echo "mount" >> "$CALLS"; }
b_off() { echo "boot off" >> "$CALLS"; [ -z "${BOOT_BUSY:-}" ]; }
b_on() { echo "boot on" >> "$CALLS"; }
run() { roms_expand "$C" "$M" m_roms b_off b_on 2> "$W/log"; RC=$?; }
result() { cat "$M/system/card/last-expand-result"; }
p2_clean() { with_part "$C" 2 clean; }

card 120
run
check "card: grown to the end" '[ $RC = 0 ] && [ "$(part_field "$C" 2 size)" = $(( 120 * 2048 - S )) ] && p2_clean'
check "card: same start and type, BOOT untouched" '[ "$(part_field "$C" 2 start)" = $S ] && [ "$(part_field "$C" 2 type)" = 7 ] && [ "$(part_field "$C" 1 start)" = 2048 ] && [ "$(part_field "$C" 1 size)" = 16384 ]'
check "card: signature and boot code kept" '[ "$(bytes "$C" 440 4)" = 4d3c2b1a ] && [ "$(dd if="$C" bs=9 count=1 2>/dev/null)" = "boot code" ]'
check "card: result, boot number, request gone" '[ "$(result)" = "ok 49283072" ] && [ "$(cat "$M/system/card/last-expand")" = 42 ] && [ ! -e "$M/system/card/expand-next-boot" ]'
check "card: everything unmounted first, mounted after" '[ "$(tr "\n" " " < "$CALLS")" = "umount boot off boot on mount " ]'
check "card: log" 'grep -qx "lume: ROMS expand: expanded: 49283072 bytes" "$W/log"'
check "card: no temporary left" '[ -z "$(ls "$M/system/card" | grep tmp)" ] && [ ! -e "$W/expand.bak" ]'
SUM=$(sum "$C"); : > "$CALLS"; run
check "card: the next boot does nothing" '[ $RC = 0 ] && [ ! -s "$CALLS" ] && [ ! -s "$W/log" ] && [ "$(sum "$C")" = "$SUM" ]'
echo 42 > "$M/system/card/expand-next-boot"; run
check "card: asked again with no room" '[ "$(result)" = "fail no room to grow" ] && [ "$(sum "$C")" = "$SUM" ] && [ ! -e "$M/system/card/expand-next-boot" ]'

card 400
run
check "big card: part, the rest stays unused" '[ "$(le32 "$C" $(( S * 512 + 92 )))" = 32768 ] && [ $(( S + $(part_field "$C" 2 size) )) -lt $(( 400 * 2048 )) ] && p2_clean && [ "$(result | cut -d" " -f1)" = ok ]'

### 2b. Failures: the card comes back byte by byte
same() { [ "$(sum "$C")" = "$SUM" ]; }
for n in 1 2 3 4 5; do
	card 120; SUM=$(sum "$C")
	export LUME_EXFATGROW_STOP_AFTER=$n
	# the undo writes too: it runs without the stop
	grow_undo() { LUME_EXFATGROW_STOP_AFTER=-1 "$EXFATGROW" --restore "$2" "$1"; }
	run
	unset LUME_EXFATGROW_STOP_AFTER
	check "failure after write $n: put back byte by byte" '[ $RC = 0 ] && same && [ "$(result)" = "fail failed: test stop" ] && grep -q "not expanded: failed: test stop" "$W/log"'
done
card 120; SUM=$(sum "$C")
real_clean=$(sed -n 's/^fsck_clean() //p' ../../initramfs/lib/storage.sh)
K=0; fsck_clean() { K=$((K + 1)); [ $K -lt 2 ]; }
run
eval "fsck_clean() $real_clean"
check "check after it fails: put back byte by byte" 'same && [ "$(result)" = "fail the check after the expansion found errors" ]'
card 120; printf 'start=150000, size=2048, type=83\n' | sfdisk -q --append "$C"; SUM=$(sum "$C"); run
check "a third partition: refused" 'same && [ "$(result)" = "fail the games partition is not the last one" ]'
card 120; SUM=$(sum "$C"); UMOUNT_FAILS=1 run
check "ROMS busy: request kept" '[ $RC = 0 ] && same && [ -e "$M/system/card/expand-next-boot" ] && [ "$(cat "$CALLS")" = umount ]'
card 120; SUM=$(sum "$C"); BOOT_BUSY=1 run
check "BOOT busy: ROMS mounted again, nothing changed" '[ $RC = 0 ] && same && [ "$(result)" = "fail BOOT is in use" ] && [ "$(tail -n 1 "$CALLS")" = mount ]'

### 2c. A power cut after each write: nothing is undone; the next boot checks the volume and goes on
for n in 1 2 3 4 5; do
	card 120
	SZ=$(( 120 * 2048 - S ))
	resize_p2 "$C" "$SZ"
	LUME_EXFATGROW_STOP_AFTER=$n with_part "$C" 2 grow_run "$W/lost" > /dev/null 2>&1
	R=$(setup_storage "$C" 2> "$W/log0")
	check "power cut after write $n: the next boot checks it" '[ "$R" = "ok checked" ] && grep -q "0x0002 VolumeDirty" "$W/log0" && p2_clean'
	run
	check "power cut after write $n: finished at the next boot" '[ "$(le32 "$C" $(( S * 512 + 72 )))" = $SZ ] && p2_clean && [ "$(result | cut -d" " -f1)" = ok ]'
done
# only the table was changed
card 120; resize_p2 "$C" $(( 120 * 2048 - S )); run
check "power cut after the table: finished at the next boot" '[ "$(result)" = "ok 49283072" ] && p2_clean'
# the main boot region cut in the middle: the repair before the second try to mount
# (the new first sector with the old checksum, and the other way round)
for cut in "0 11" "11 1"; do
	card 120; cp "$C" "$W/before"; run
	SEEK=${cut% *}; COUNT=${cut#* }
	dd if="$W/before" of="$C" bs=512 skip=$(( S + SEEK )) seek=$(( S + SEEK )) count="$COUNT" conv=notrunc 2>/dev/null
	check "torn boot region ($cut): not clean" '! p2_clean'
	: > "$CALLS"; roms_repair_mount "$C" m_roms 2> "$W/log"; RC=$?
	check "torn boot region ($cut): repaired from its copy, checked, mounted" '[ $RC = 0 ] && [ "$(cat "$CALLS")" = mount ] && p2_clean && [ "$(le32 "$C" $(( S * 512 + 72 )))" = $(( 120 * 2048 - S )) ] && grep -q "repaired from its copy" "$W/log"'
done
SUM=$(sum "$C"); : > "$CALLS"; roms_repair_mount "$C" m_roms 2> "$W/log"; RC=$?
check "a good boot region: nothing written, no second try" '[ $RC = 1 ] && same && [ ! -s "$CALLS" ] && [ ! -s "$W/log" ]'
dd if=/dev/zero of="$C" bs=512 seek=$(( S + 4 )) count=12 conv=notrunc 2>/dev/null; SUM=$(sum "$C")
roms_repair_mount "$C" m_roms 2>/dev/null; RC=$?
check "both regions bad: nothing written" '[ $RC = 1 ] && same'
unset -f umount

### 3. The init
INIT=../../initramfs/init
check "init: one more try when ROMS does not mount" 'grep -q "if mount_roms || roms_repair_mount \"\$DISK\" mount_roms; then" "$INIT"'
check "init: the expansion after the check request" 'grep -A 9 "roms_request \"\$DISK\"" "$INIT" | grep -q "roms_expand \"\$DISK\" /roms mount_roms boot_off boot_on"'

rm -rf "$W"
echo "failures: $FAILS"
[ $FAILS -eq 0 ]
