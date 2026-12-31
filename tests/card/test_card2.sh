#!/bin/busybox sh
# launcher-adjustments 20.2: Lume built fresh on the card of slot 2 (card2, request build-card2 of
# card-event). Runs in the builder container: busybox sh tests/card/test_card2.sh
# The cards are image files (no loop device): the system card with its boot area and table, card 2
# of several sizes. The device's busybox mkfs.vfat makes BOOT; mount and umount are replaced by
# mtools on the image of the partition (the container cannot mount).
set -u
cd "$(dirname "$0")/../.."
REPO=$PWD
. initramfs/lib/storage.sh
LIB="$REPO/aports/lume-core/files/usr/libexec/lume"
C2="$REPO/aports/lume-saves/files/usr/libexec/lume/card2"
EV="busybox sh $REPO/aports/lume-saves/files/usr/libexec/lume/card-event"
W=$(mktemp -d)
export TMPDIR=$W MTOOLS_SKIP_CHECK=1
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }
sum() { sha256sum < "$1" | cut -d' ' -f1; }
bytes() { dd if="$1" bs=1 skip="$2" count="$3" 2>/dev/null | hexdump -v -e '/1 "%02x"'; }
le32() { set -- $(dd if="$1" bs=1 skip="$2" count=4 2>/dev/null | hexdump -v -e '/1 "%u "'); echo $(( $1 + $2 * 256 + $3 * 65536 + $4 * 16777216 )); }

AREA=4096            # the boot area of the test cards (sectors before BOOT; 262144 on the consoles)
BOOTN=131072         # BOOT: 64 MiB (2 GiB on the consoles)
P2S=$((AREA + BOOTN))

mkdir -p "$W/card" "$W/logs" "$W/progress" "$W/bin"
echo 160 > "$W/logs/boot-n"
# sysfs: both disks with two partitions, each with its CID; the system card is known by its mounts
CID0=035344534331364780aabbccdd013a11 CID1=1b534d454231515430112233440148c3
for d in 0 1; do
	mkdir -p "$W/sys/mmcblk$d/device" "$W/sys/mmcblk$d/mmcblk${d}p1" "$W/sys/mmcblk$d/mmcblk${d}p2"
	ln -s "mmcblk$d/mmcblk${d}p1" "$W/sys/mmcblk${d}p1"; echo 1 > "$W/sys/mmcblk${d}p1/partition"
	ln -s "mmcblk$d/mmcblk${d}p2" "$W/sys/mmcblk${d}p2"; echo 2 > "$W/sys/mmcblk${d}p2/partition"
	echo SD > "$W/sys/mmcblk$d/device/type"; echo $((d + 5)) > "$W/sys/mmcblk$d/diskseq"
done
echo $CID0 > "$W/sys/mmcblk0/device/cid"; echo $CID1 > "$W/sys/mmcblk1/device/cid"

### the fake mount and umount: the partition image <-> a folder, with mtools
cat > "$W/bin/mount" <<'EOF'
#!/bin/sh
# mount -t vfat -o <opts> <image> <dir>
eval "img=\${$(($# - 1))}"; eval "dir=\${$#}"
case "$*" in *" -o rw"*) mode=rw ;; *) mode=ro ;; esac
[ -n "${MOUNT_FAILS:-}" ] && exit 32
rm -rf "$dir"; mkdir -p "$dir"
mcopy -s -n -i "$img" '::*' "$dir/" 2>/dev/null
# a bad read of card 2: a file differs when it is read back
[ -n "${MOUNT_TAMPER:-}" ] && [ "$mode" = ro ] && echo changed > "$dir/VERSION"
printf '%s %s\n' "$img" "$mode" > "$dir.state"
echo "mount $mode" >> "$MOUNT_LOG"
EOF
cat > "$W/bin/umount" <<'EOF'
#!/bin/sh
dir=$1
read -r img mode < "$dir.state" || exit 1
if [ "$mode" = rw ]; then
	for f in "$dir"/* ; do [ -e "$f" ] && { mcopy -s -o -i "$img" "$f" :: || exit 1; }; done
fi
rm -rf "$dir" "$dir.state"; mkdir -p "$dir"
echo "umount" >> "$MOUNT_LOG"
EOF
printf '#!/bin/sh\nexit 1\n' > "$W/bin/false"
chmod +x "$W/bin/mount" "$W/bin/umount" "$W/bin/false"

### the system card: a boot area of noise, the table with the Lume signature (BOOT and ROMS)
SRC=$W/dev/mmcblk0
mkdir -p "$W/dev"
truncate -s 400M "$SRC"
dd if=/dev/urandom of="$SRC" bs=512 seek=1 count=$((AREA - 1)) conv=notrunc 2>/dev/null
printf 'label: dos\nlabel-id: 0x4c554d32\nstart=%s, size=%s, type=c, bootable\nstart=%s, type=7\n' "$AREA" "$BOOTN" "$P2S" | sfdisk -q "$SRC"
printf 'boot code' | dd of="$SRC" conv=notrunc 2>/dev/null
SRC_SUM=$(sum "$SRC")

### the running /boot: both slot sets, leftovers of a push, a slot file no set cites
B=$W/boot
slot() {  # <console> <name> <text>: a slot file; prints its SLOTS line
	printf '%s' "$3" > "$W/s"
	local h; h=$(sum "$W/s")
	mkdir -p "$B/$1/slot"; mv "$W/s" "$B/$1/slot/$2-${h%"${h#????????????}"}"
	echo "slot $2 slot/$2-${h%"${h#????????????}"} $h ${#3} -"
}
mkdir -p "$B/dtbs/rk3326" "$B/ga36" "$B/r36s"
echo "build: 20261221-120000" > "$B/VERSION"
echo "boot.ini of the R36S" > "$B/boot.ini"
echo "dtb" > "$B/dtbs/rk3326/rk3326-r36s-v5.dtb"
echo "zImage" > "$B/ga36/zImage"
echo "Image" > "$B/r36s/Image"
echo "a factory file" > "$B/name with space.txt"
for c in ga36 r36s; do
	{ echo "lume-slots 1"; echo "build 20261221-120000"; echo "console $c"; slot $c base "base of $c new"; slot $c lume "lume of $c new"; echo "end 2 0"; } > "$W/SLOTS"
	mv "$W/SLOTS" "$B/$c/SLOTS"
	{ echo "lume-slots 1"; echo "build 20261220-120000"; echo "console $c"; slot $c base "base of $c old"; echo "end 1 0"; } > "$W/SLOTS"
	mv "$W/SLOTS" "$B/$c/SLOTS.old"
done
slot ga36 base "a stale slot no set cites" > /dev/null
echo "half sent" > "$B/ga36/zImage.new"
echo "the previous kernel" > "$B/r36s/Image.old"
echo "a new set" > "$B/r36s/SLOTS.new"
# what card 2 must get
(cd "$B" && find . -type f | sed 's|^\./||' | grep -v -e '\.new$' -e 'zImage\.new' -e 'Image\.old$' | grep -v "slot/base-$(printf '%s' "a stale slot no set cites" | sha256sum | cut -c1-12)" | sort) > "$W/expected"

mounts() {  # the mounts of the running system (and an extra line)
	printf '%sp1 %s vfat ro,noatime 0 0\n%sp2 /storage exfat rw 0 0\n%s' "$SRC" "$B" "$SRC" "${1:-}" > "$W/mounts"
}
mounts
export CARD_LIBDIR="$LIB" CARD_DIR="$W/card" LOGS_RAM="$W/logs" PROGRESS_DIR="$W/progress" CARD_MOUNTS="$W/mounts" \
	CARD_DEV="$W/dev" CARD2_SYS="$W/sys" CARD2_BOOT="$B" CARD2_WORK="$W/work" \
	CARD2_PID="$W/card2.pid" MKFS_VFAT="busybox mkfs.vfat" CARD2_MOUNT="$W/bin/mount" CARD2_UMOUNT="$W/bin/umount" \
	MOUNT_LOG="$W/mount.log" CARD_PARTS="$W/parts" CARD_PID=1
D=$W/dev/mmcblk1
newcard() {  # <MiB>: a used card in slot 2 (another table, data everywhere)
	rm -f "$D"; truncate -s "$1M" "$D"
	tr '\000' '\252' < /dev/zero | dd of="$D" bs=1M count=8 conv=notrunc iflag=fullblock 2>/dev/null
	printf 'label: dos\nlabel-id: 0x12345678\nstart=2048, type=c\n' | sfdisk -q "$D"
	echo $(($1 * 2048)) > "$W/sys/mmcblk1/size"
	: > "$W/mount.log"; forget_status
}
forget_status() { rm -f "$W/parts/card2" "$W/card/state"; }
run() { env "$@" busybox sh "$C2" > "$W/out" 2>&1; }   # run [VAR=value...]
# the key card2 of the state of lume-card (docs/SERVICOS.md, section 9)
status() { sed -n 's/^card2 //p' "$W/card/state" 2>/dev/null; }
events() { cat "$W/logs/events.pending" 2>/dev/null; }
untouched() { [ "$(sum "$SRC")" = "$SRC_SUM" ]; }
p() { part_field "$D" "$@"; }

### 1. a 300 MiB card: built
newcard 300
run
N=$((300 * 2048))
check "built: status ok with the ROMS bytes" '[ "$(status)" = "ok $(( (N - P2S) * 512 ))" ]'
check "built: the state is the frozen sample (contract version 1, the pid of the service)" '[ "$(cat "$W/card/state")" = "$(printf "version 1\ncard2 ok %s\npid 1" $(( (N - P2S) * 512 )))" ]'
check "built: the system card untouched" 'untouched'
check "built: the Lume signature, written last" '[ "$(bytes "$D" 440 4)" = 324d554c ]'
check "built: the boot code of the system card" '[ "$(dd if="$D" bs=9 count=1 2>/dev/null)" = "boot code" ]'
check "built: the boot area equal to the system card" '[ "$(dd if="$D" bs=512 skip=1 count=$((AREA - 1)) 2>/dev/null | sha256sum)" = "$(dd if="$SRC" bs=512 skip=1 count=$((AREA - 1)) 2>/dev/null | sha256sum)" ]'
check "built: BOOT where the system has it, active, FAT32" '[ "$(p 1 start)" = $AREA ] && [ "$(p 1 size)" = $BOOTN ] && [ "$(p 1 type)" = c ] && [ "$(bytes "$D" 446 1)" = 80 ]'
check "built: ROMS from the next MiB to the end, exFAT" '[ "$(p 2 start)" = $P2S ] && [ "$(p 2 size)" = $((N - P2S)) ] && [ "$(p 2 type)" = 7 ] && [ -z "$(p 3 start)" ]'
dd if="$D" of="$W/p1" bs=512 skip=$AREA count=$BOOTN 2>/dev/null
dd if="$D" of="$W/p2" bs=512 skip=$P2S 2>/dev/null
check "built: BOOT is a clean FAT labelled BOOT" 'fsck.fat -n "$W/p1" > /dev/null 2>&1 && mlabel -s -i "$W/p1" :: | grep -q BOOT'
BK=$(( $(le32 "$W/p1" 48) >> 16 ))   # BPB_BkBootSec, the copy of the boot sector
check "built: BOOT hidden sectors = its start, in the boot sector and its copy" '[ "$(le32 "$W/p1" 28)" = $AREA ] && [ "$BK" -gt 0 ] && [ "$(le32 "$W/p1" $((BK * 512 + 28)))" = $AREA ]'
rm -rf "$W/got"; mkdir "$W/got"; mcopy -s -n -i "$W/p1" '::*' "$W/got/"
check "built: BOOT has exactly the files to copy" '[ "$(cd "$W/got" && find . -type f | sed "s|^\./||" | sort)" = "$(cat "$W/expected")" ]'
check "built: every file equal to the system one" '(cd "$W/got" && while read -r f; do cmp -s "$f" "$B/$f" || exit 1; done < "$W/expected")'
check "built: no push leftover, no stale slot" '[ ! -e "$W/got/ga36/zImage.new" ] && [ ! -e "$W/got/r36s/Image.old" ] && [ ! -e "$W/got/r36s/SLOTS.new" ] && [ -e "$W/got/ga36/SLOTS.old" ] && [ "$(ls "$W/got/ga36/slot" | wc -l)" = 3 ]'
check "built: ROMS is a clean exFAT labelled ROMS, empty" 'fsck.exfat -n "$W/p2" > /dev/null 2>&1 && exfatlabel "$W/p2" 2>/dev/null | grep -q ROMS'
check "built: BOOT written once, then read back read-only" '[ "$(tr "\n" " " < "$W/mount.log")" = "mount rw umount mount ro umount " ]'
check "built: events" 'events | grep -q " 160 card OK card2: started: 300 MiB card, ROMS 234 MiB$" && events | grep -q " 160 card OK card2: built: BOOT $(grep -c "" "$W/expected") files, ROMS $(( (N - P2S) * 512 )) bytes$"'
check "built: the long task, 4 steps, done" 'grep -qx "state=done" "$W/progress/card2" && grep -qx "step=4" "$W/progress/card2" && grep -qx "total=4" "$W/progress/card2" && grep -qx "title=ld_tcard2" "$W/progress/card2"'
check "built: nothing left behind" '[ ! -e "$W/work" ] && [ ! -e "$W/card2.pid" ] && [ -z "$(ls -A "$W/card" | grep tmp)" ]'
# the initramfs of either console boots it from slot 1 (the signature is the system card's) and
# keeps it as ROMS: the next boot only checks its partition 2
check "built: the initramfs takes its ROMS as it is" '[ "$(decide_p2 "$D")" = check ]'

### 2. a card of another size, and a second build over a Lume card
newcard 1000
run
check "1000 MiB: ROMS to the end" '[ "$(status)" = "ok $(( (1000 * 2048 - P2S) * 512 ))" ] && [ "$(p 2 size)" = $((1000 * 2048 - P2S)) ] && untouched'
SUM=$(sum "$D"); forget_status
run
check "built again over a Lume card: the same card" '[ "$(status | cut -d" " -f1)" = ok ] && [ "$(bytes "$D" 440 4)" = 324d554c ] && untouched'

### 3. refusals: nothing written anywhere
refused() {  # <name> <code>
	R=$(status) CODE=$2
	check "refused, $1: fail $2, card 2 and the system card untouched" '[ "$R" = "fail $CODE" ] && [ "$(sum "$D")" = "$SUM" ] && untouched && [ ! -s "$W/mount.log" ] && [ ! -e "$W/card2.pid" ]'
}
newcard 100; SUM=$(sum "$D"); run; refused "too small (100 MiB)" small
check "refused: the event says why" 'events | grep -q "card FAIL card2: refused: card 2 has 100 MiB, it needs 130 MiB$"'
newcard 300; SUM=$(sum "$D")
mounts "$W/dev/mmcblk1p2 /media/x exfat rw 0 0
"; run; refused "a mounted partition" mounted
mounts "$W/dev/mmcblk1p1 /storage vfat rw 0 0
"; run; refused "the disk of /storage" system
# the slots swapped: the system runs from mmcblk1, so mmcblk1 is never written
printf '%sp1 %s vfat ro 0 0\n%sp2 /storage exfat rw 0 0\n' "$D" "$B" "$D" > "$W/mounts"; run; refused "the slots swapped" system
printf '%sp1 %s vfat ro 0 0\n' "$SRC" "$B" > "$W/mounts"; run; refused "/storage not found" other
printf '%sp1 %s vfat rw,noatime 0 0\n%sp2 /storage exfat rw 0 0\n' "$SRC" "$B" "$SRC" > "$W/mounts"; run; refused "/boot read-write (a push)" source
printf '/dev/sda1 %s vfat ro 0 0\n' "$B" > "$W/mounts"; run; refused "/boot on another disk" source
mounts
echo MMC > "$W/sys/mmcblk1/device/type"; run; refused "not an SD card" notsd
rm "$W/sys/mmcblk1/device/type"; run; refused "a type that cannot be read" notsd
echo SD > "$W/sys/mmcblk1/device/type"
echo $CID0 > "$W/sys/mmcblk1/device/cid"; run; refused "the CID of the system card" samecid
echo 00000000000000000000000000000000 > "$W/sys/mmcblk1/device/cid"; run; refused "a CID of zeros" read
rm "$W/sys/mmcblk1/device/cid"; run; refused "no CID" read
echo $CID1 > "$W/sys/mmcblk1/device/cid"
rm "$W/sys/mmcblk0/device/cid"; run; refused "no CID on the system card" other
echo $CID0 > "$W/sys/mmcblk0/device/cid"
mounts "$W/dev/mmcblk1p2 /storage2 exfat rw 0 0
"; run; refused "card 2 still mounted as card 2" mounted
mounts
# another card than the one of the request, at the start and right before the first write
run CARD2_SEEN="$CID0 6"; refused "another card at the start" gone
printf '#!/bin/sh\necho 99 > "%s"\n' "$W/sys/mmcblk1/diskseq" > "$W/bin/reinsert"
printf '#!/bin/sh\necho %s > "%s"\n' 1b534d454231515430112233440148ff "$W/sys/mmcblk1/device/cid" > "$W/bin/swap"
printf '#!/bin/sh\necho %s > "%s"\n' $CID0 "$W/sys/mmcblk1/device/cid" > "$W/bin/same"
chmod +x "$W/bin/reinsert" "$W/bin/swap" "$W/bin/same"
run CARD2_BEFORE_WRITE="$W/bin/reinsert"; refused "taken out and put back before the first write" gone
echo 6 > "$W/sys/mmcblk1/diskseq"
run CARD2_BEFORE_WRITE="$W/bin/swap"; refused "another card before the first write" gone
echo $CID1 > "$W/sys/mmcblk1/device/cid"
run CARD2_BEFORE_WRITE="$W/bin/same"; refused "the system's CID before the first write" samecid
echo $CID1 > "$W/sys/mmcblk1/device/cid"
# check: the refusals only, with card 2 in use
forget_status; mounts "$W/dev/mmcblk1p2 /storage2 exfat rw 0 0
"
busybox sh "$C2" check; RC=$?
check "check: passes with card 2 in use, nothing written" '[ $RC = 0 ] && [ "$(status)" = running ] && [ "$(sum "$D")" = "$SUM" ] && untouched && [ ! -e "$W/card2.pid" ] && [ ! -e "$W/work" ]'
mounts; echo MMC > "$W/sys/mmcblk1/device/type"
busybox sh "$C2" check; RC=$?
check "check: a refusal ends with 1" '[ $RC = 1 ] && [ "$(status)" = "fail notsd" ]'
echo SD > "$W/sys/mmcblk1/device/type"
mv "$D" "$D.away"; forget_status; run; R=$(status); mv "$D.away" "$D"
check "refused, no card in slot 2: fail nocard" '[ "$R" = "fail nocard" ] && untouched'
forget_status
sleep 30 & SLEEPER=$!
echo "$SLEEPER" > "$W/card2.pid"; run
check "busy: a second run does nothing" '[ -z "$(status)" ] && [ "$(sum "$D")" = "$SUM" ] && events | grep -q "card FAIL card2: busy, request dropped$"'
kill "$SLEEPER"; rm -f "$W/card2.pid"

### 4. a failure in the middle: card 2 never carries the signature; the system card untouched
for n in 1 2 3; do
	newcard 300
	run CARD2_STOP_AFTER=$n
	check "stopped after step $n: fail write, signature 0, system untouched" '[ "$(status)" = "fail write" ] && [ "$(bytes "$D" 440 4)" = 00000000 ] && untouched && grep -qx "state=fail" "$W/progress/card2" && [ ! -e "$W/work" ] && [ ! -e "$W/card2.pid" ]'
done
check "stopped: the event" 'events | grep -q "card FAIL card2: test stop after step 2$"'
newcard 300; run FSCK_EXFAT="$W/bin/false"
check "the ROMS check fails: fail verify, signature 0" '[ "$(status)" = "fail verify" ] && [ "$(bytes "$D" 440 4)" = 00000000 ] && untouched'
newcard 300; run MKFS_EXFAT="$W/bin/false"
check "ROMS not formatted: fail write" '[ "$(status)" = "fail write" ] && [ "$(bytes "$D" 440 4)" = 00000000 ] && untouched'
newcard 300; run MOUNT_FAILS=1
check "BOOT cannot be mounted: fail write" '[ "$(status)" = "fail write" ] && [ "$(bytes "$D" 440 4)" = 00000000 ] && untouched'
# a BOOT file that differs between the copy and the check (a bad read of card 2)
newcard 300
run MOUNT_TAMPER=1
check "a BOOT file read back different: fail verify, signature 0" '[ "$(status)" = "fail verify" ] && [ "$(bytes "$D" 440 4)" = 00000000 ] && untouched && events | grep -q "card FAIL card2: BOOT files differ"'

### 4a. the boot image of the GA36 (second-card 2.17): made from the ga36/ of /boot, never copied from the
### system card. CARD2_GA36_SECTOR: a small boot area. zimage: a kernel that tells its size, as a real one
. "$REPO/aports/lume-saves/files/usr/libexec/lume/ga36img.sh"
AT=1024
zimage() { { zeros 40; le32_bytes 0; le32_bytes $((48 + ${#1})); printf '%s' "$1"; } > "$2"; }
at_sector() { dd if="$1" bs=512 skip=$AT count=$(( ($(wc -c < "$2") + 511) / 512 )) 2>/dev/null | cmp -s - "$2"; }
G1="$B/dtbs/a33/$GA36_PANEL1" G2="$B/dtbs/a33/sun8i-a33-ga36-mb-v1.2-panel2.dtb"
cp "$SRC" "$W/src.keep"; cp "$B/ga36/zImage" "$W/zImage.keep"
gbuild() { newcard 300; SRC_SUM=$(sum "$SRC"); run CARD2_GA36_SECTOR=$AT; }
zimage "the kernel of ga36/" "$B/ga36/zImage"; zimage "an older and longer kernel" "$W/old"
SRC_SUM=$(sum "$SRC"); newcard 300; SUM=$(sum "$D"); run CARD2_GA36_SECTOR=$AT; refused "no GA36 device tree on /boot" source
check "GA36: the refusal says why" 'events | grep -q "card FAIL card2: refused: no GA36 kernel or device tree on /boot"'
mkdir -p "$B/dtbs/a33"; echo "tree of panel 1" > "$G1"; echo "tree of the panel 2" > "$G2"; echo "a tree BOOT has no more" > "$W/gone.dtb"
mv "$B/ga36/zImage" "$W/z"; forget_status; run CARD2_GA36_SECTOR=$AT; refused "no GA36 kernel on /boot" source
forget_status; mounts "$W/dev/mmcblk1p2 /storage2 exfat rw 0 0
"; env CARD2_GA36_SECTOR=$AT busybox sh "$C2" check; RC=$?; mounts
check "GA36: the check before the question refuses too" '[ $RC = 1 ] && [ "$(status)" = "fail source" ] && [ "$(sum "$D")" = "$SUM" ]'
mv "$W/z" "$B/ga36/zImage"
ga36_make "$B/ga36/zImage" "$G1" "$W/want1"; ga36_make "$B/ga36/zImage" "$G2" "$W/want2"
gbuild
check "GA36: no image on the system card: the one of panel 1" '[ "$(status | cut -d" " -f1)" = ok ] && at_sector "$D" "$W/want1" && untouched'
for how in "$G1:want1:panel 1" "$G2:want2:panel 2 is kept" "$W/gone.dtb:want1:a tree BOOT has no more"; do
	ga36_make "$W/old" "${how%%:*}" "$W/oldimg"; want=${how#*:} want=${want%%:*}
	cp "$W/src.keep" "$SRC"; dd if="$W/oldimg" of="$SRC" bs=512 seek=$AT conv=notrunc 2>/dev/null
	gbuild
	check "GA36: an older kernel on the system card, ${how##*:}: the kernel of ga36/" '[ "$(status | cut -d" " -f1)" = ok ] && at_sector "$D" "$W/$want" && ! at_sector "$D" "$W/oldimg" && untouched'
done
N1=$(( $(wc -c < "$W/want1") / 512 ))
check "GA36: the rest of the boot area is the system card's" '[ "$(dd if="$D" bs=512 skip=1 count=$((AT - 1)) 2>/dev/null | sha256sum)" = "$(dd if="$SRC" bs=512 skip=1 count=$((AT - 1)) 2>/dev/null | sha256sum)" ] && [ "$(dd if="$D" bs=512 skip=$((AT + N1)) count=$((AREA - AT - N1)) 2>/dev/null | sha256sum)" = "$(dd if="$SRC" bs=512 skip=$((AT + N1)) count=$((AREA - AT - N1)) 2>/dev/null | sha256sum)" ]'
# the image does not fit before BOOT
{ zimage "big" "$B/ga36/zImage"; zeros 1600000 >> "$B/ga36/zImage"; }
SRC_SUM=$(sum "$SRC"); newcard 300; SUM=$(sum "$D"); run CARD2_GA36_SECTOR=$AT; refused "a GA36 image larger than the room" source
cp "$W/src.keep" "$SRC"; SRC_SUM=$(sum "$SRC"); cp "$W/zImage.keep" "$B/ga36/zImage"; rm -r "$B/dtbs/a33"

### 4b. the test switch (second-card 2.11, slot2.sh): with a real card in slot 2, Lume goes only to the
### loop device. The container has none: stat says the image of loop7 is one
cat > "$W/bin/stat" <<EOF
#!/bin/busybox sh
case "\$2 \$3" in *%t*" $W/dev/loop7") echo "block special file 7:7"; exit 0 ;; esac
exec busybox stat "\$@"
EOF
F=$W/fake L=$W/dev/loop7
for i in 1 2; do
	mkdir -p "$W/sys/loop7/loop7p$i"; ln -s "loop7/loop7p$i" "$W/sys/loop7p$i"; echo $i > "$W/sys/loop7p$i/partition"
done
mkdir "$W/sys/loop7/loop"
echo 7:7 > "$W/sys/loop7/dev"; echo 50 > "$W/sys/loop7/diskseq"; echo $((300 * 2048)) > "$W/sys/loop7/size"
echo "$F/img/card-0123456789abcdef.img" > "$W/sys/loop7/loop/backing_file"
switch_on() {
	mkdir -p "$F/img"; chmod 700 "$F" "$F/img"
	: > "$F/img/card-0123456789abcdef.img"; echo /dev/loop7 > "$F/switch"
	chmod 600 "$F/img/card-0123456789abcdef.img" "$F/switch"
}
printf '#!/bin/sh\nrm -r "%s"\n' "$F" > "$W/bin/switch-off"
printf '#!/bin/sh\nmkdir -m 700 "%s"\n' "$F" > "$W/bin/switch-on"
printf '#!/bin/sh\necho /dev/mmcblk1 > "%s/switch"\n' "$F" > "$W/bin/switch-real"
chmod +x "$W/bin/stat" "$W/bin/switch-off" "$W/bin/switch-on" "$W/bin/switch-real"
newcard 300; SUM=$(sum "$D"); truncate -s 300M "$L"; LSUM=$(sum "$L")
real_untouched() { [ "$(sum "$D")" = "$SUM" ] && untouched; }
fake_run() { forget_status; run SLOT2_FAKE="$F" SLOT2_STAT="$W/bin/stat" "$@"; }
for how in switch-off switch-real; do
	switch_on; fake_run CARD2_BEFORE_WRITE="$W/bin/$how"
	check "test switch, $how right before the first write: nothing written to either card" '[ "$(status)" = "fail nocard" ] && real_untouched && [ "$(sum "$L")" = "$LSUM" ]'
done
rm -rf "$F"; fake_run CARD2_BEFORE_WRITE="$W/bin/switch-on"
check "test switch, put on right before the first write to a real card: nothing written to it" '[ "$(status)" = "fail nocard" ] && real_untouched'
fake_run
check "test switch without a card: refused, the real card untouched" '[ "$(status)" = "fail nocard" ] && real_untouched'
switch_on; fake_run CARD2_STOP_AFTER=1
check "test switch, stopped in the middle: only the loop device was written" '[ "$(status)" = "fail write" ] && real_untouched && [ "$(sum "$L")" != "$LSUM" ]'
fake_run
check "test switch: Lume built on the loop device, the real card untouched" '[ "$(status | cut -d" " -f1)" = ok ] && [ "$(bytes "$L" 440 4)" = 324d554c ] && real_untouched'
rm -rf "$F" "$L" "$W/sys"/loop7*

### 4c. "Format card 2" (second-card 2.10, D16): one partition for games, nothing of the system. The folders
### and .lume-card come from slot2 when it mounts the card (test_slot2.sh)
fkey() { sed -n 's/^format-card2 //p' "$W/card/state" 2>/dev/null; }
forget() { rm -rf "$W/parts" "$W/card/state"; }
fmt() { forget; env "$@" busybox sh "$C2" format > "$W/out" 2>&1; RC=$?; }
FAT=32768
part1() { dd if="$D" of="$W/fp1" bs=512 skip=$FAT 2>/dev/null; }
formatted() {   # <sectors of the card>
	part1
	[ $RC = 0 ] && [ "$(p 1 start)" = $FAT ] && [ "$(p 1 size)" = $(($1 - FAT)) ] && [ "$(p 1 type)" = 7 ] && [ -z "$(p 2 start)$(p 3 start)$(p 4 start)" ] &&
		[ "$(dd if="$D" bs=512 skip=1 count=$((FAT - 1)) 2>/dev/null | tr -d '\000' | wc -c)" = 0 ] &&
		fsck.exfat -n "$W/fp1" > /dev/null 2>&1 && exfatlabel "$W/fp1" 2>/dev/null | grep -q "ROMS SD2"
}
signed() { case $(bytes "$D" 440 4) in 00000000 | 324d554c | 464d5432) return 1 ;; esac; }
newcard 300; fmt SLOT2_FAKE=/none
check "format: a used card: one clean exFAT from 16 MiB to the end, nothing before it, the system card untouched" 'formatted $((300 * 2048)) && untouched'
check "format: a signature of its own, not Lume's" signed
check "format: the result stays running: slot2 gives it once the card is mounted; no word of the install" '[ "$(fkey)" = running ] && [ -z "$(status)" ] && grep -qx "slot2 formatting 2 3" "$W/card/state"'
check "format: the long task goes on, for slot2 to end" 'grep -qx "state=run" "$W/progress/format2" && grep -qx "step=2" "$W/progress/format2" && grep -qx "total=3" "$W/progress/format2" && grep -qx "title=ld_tformat2" "$W/progress/format2"'
check "format: nothing left behind, never mounted" '[ ! -e "$W/work" ] && [ ! -e "$W/card2.pid" ] && [ ! -s "$W/mount.log" ]'
check "format: the initramfs does not take it for a Lume card" '[ "$(bytes "$D" 440 4)" != "$(bytes "$SRC" 440 4)" ]'
SIG1=$(bytes "$D" 440 4); fmt SLOT2_FAKE=/none
check "format again: another signature" 'formatted $((300 * 2048)) && signed && [ "$(bytes "$D" 440 4)" != "$SIG1" ]'
newcard 300; run; fmt SLOT2_FAKE=/none
check "format over a Lume card: no boot chain is left" 'formatted $((300 * 2048)) && signed && untouched'
rm -f "$D"; truncate -s 200M "$D"; mkfs.exfat -L WHOLE "$D" > /dev/null 2>&1; fmt SLOT2_FAKE=/none
check "format a card without a table (exFAT in the whole disk)" 'formatted $((200 * 2048)) && signed'
rm -f "$D"; truncate -s 200M "$D"; tr '\000' '\377' < /dev/zero | dd of="$D" bs=1M count=40 conv=notrunc iflag=fullblock 2>/dev/null; fmt SLOT2_FAKE=/none
check "format a card of garbage" 'formatted $((200 * 2048)) && signed'
rm -f "$D"; truncate -s 200M "$D"; fmt SLOT2_FAKE=/none
check "format an empty card" 'formatted $((200 * 2048)) && signed'

# refused: not one byte
frefused() {  # <name> <code>
	R=$(fkey) CODE=$2
	check "format refused, $1: fail $2, both cards untouched" '[ $RC = 1 ] && [ "$R" = "fail $CODE" ] && [ -z "$(status)" ] && [ "$(sum "$D")" = "$SUM" ] && untouched && [ ! -e "$W/card2.pid" ] && [ ! -e "$W/work" ]'
}
newcard 60; SUM=$(sum "$D"); fmt A=; frefused "too small" small
newcard 300; SUM=$(sum "$D")
mounts "$W/dev/mmcblk1p2 /media/x exfat rw 0 0
"; fmt A=; frefused "a mounted partition" mounted
mounts "$W/dev/mmcblk1p1 /storage2 exfat rw 0 0
"; fmt A=; frefused "still mounted as card 2" mounted
mounts "$W/dev/mmcblk1p1 /storage vfat rw 0 0
"; fmt A=; frefused "the disk of /storage" system
printf '%sp1 %s vfat ro 0 0\n%sp2 /storage exfat rw 0 0\n' "$D" "$B" "$SRC" > "$W/mounts"; fmt A=; frefused "the disk of /boot" system
printf '%sp1 %s vfat ro 0 0\n%sp2 /storage exfat rw 0 0\n' "$D" "$B" "$D" > "$W/mounts"; fmt A=; frefused "the slots swapped" system
printf '%sp1 %s vfat ro 0 0\n' "$SRC" "$B" > "$W/mounts"; fmt A=; frefused "/storage not found" other
printf '%sp2 /storage exfat rw 0 0\n' "$SRC" > "$W/mounts"; fmt A=; frefused "/boot not found" other
mounts
echo MMC > "$W/sys/mmcblk1/device/type"; fmt A=; frefused "not an SD card" notsd; echo SD > "$W/sys/mmcblk1/device/type"
echo $CID0 > "$W/sys/mmcblk1/device/cid"; fmt A=; frefused "the CID of the system card" samecid
rm "$W/sys/mmcblk1/device/cid"; fmt A=; frefused "no CID" read; echo $CID1 > "$W/sys/mmcblk1/device/cid"
rm "$W/sys/mmcblk0/device/cid"; fmt A=; frefused "no CID on the system card" other; echo $CID0 > "$W/sys/mmcblk0/device/cid"
echo 1 > "$W/sys/mmcblk1/ro"; fmt A=; frefused "a card that only reads" readonly
forget; run; check "install refused, a card that only reads: readonly" '[ "$(status)" = "fail readonly" ] && [ "$(sum "$D")" = "$SUM" ] && untouched'
rm "$W/sys/mmcblk1/ro"
fmt CARD2_SEEN="$CID0 6"; frefused "another card than the one of the question" gone
fmt CARD2_BEFORE_WRITE="$W/bin/reinsert"; frefused "taken out and put back before the first write" gone; echo 6 > "$W/sys/mmcblk1/diskseq"
fmt CARD2_BEFORE_WRITE="$W/bin/swap"; frefused "another card before the first write" gone; echo $CID1 > "$W/sys/mmcblk1/device/cid"
fmt CARD2_BEFORE_WRITE="$W/bin/same"; frefused "the system's CID before the first write" samecid; echo $CID1 > "$W/sys/mmcblk1/device/cid"
mv "$D" "$D.away"; fmt A=; mv "$D.away" "$D"; frefused "no card" nocard
forget; mounts "$W/dev/mmcblk1p1 /storage2 exfat rw 0 0
"; busybox sh "$C2" format-check; RC=$?; mounts
check "format-check: passes with card 2 in use, nothing written" '[ $RC = 0 ] && [ "$(fkey)" = running ] && [ "$(sum "$D")" = "$SUM" ] && [ ! -e "$W/card2.pid" ] && [ ! -e "$W/work" ]'
# the running /boot is not asked for anything: a push that runs does not refuse a format
printf '%sp1 %s vfat rw 0 0\n%sp2 /storage exfat rw 0 0\n' "$SRC" "$B" "$SRC" > "$W/mounts"; fmt A=; mounts
check "format while a push runs: done" 'formatted $((300 * 2048)) && untouched'

# a cut at each step: no games of before, no signature of a finished card
for n in 1 2 3 4; do
	newcard 300; fmt A=; newtable=$(bytes "$D" 440 4)   # over a card of the same shape: the old file system must not come back
	fmt CARD2_STOP_AFTER=$n
	part1
	check "format cut after step $n: fail write, a card that is not used" '[ $RC = 2 ] && [ "$(fkey)" = "fail write" ] && ! signed && untouched && grep -qx "state=fail" "$W/progress/format2" && [ ! -e "$W/work" ] && [ ! -e "$W/card2.pid" ] && { [ $n -gt 2 ] || [ "$(bytes "$W/fp1" 3 5)" = 0000000000 ]; }'
	check "format cut after step $n: the one before had a signature" '[ "$newtable" != 464d5432 ]'
	fmt A=
	check "format again after the cut at step $n: done" 'formatted $((300 * 2048)) && signed'
done
newcard 300; fmt MKFS_EXFAT="$W/bin/false"
check "format: mkfs fails: fail write" '[ $RC = 2 ] && [ "$(fkey)" = "fail write" ] && ! signed && untouched'
newcard 300; fmt FSCK_EXFAT="$W/bin/false"
check "format: the check fails: fail verify" '[ $RC = 2 ] && [ "$(fkey)" = "fail verify" ] && ! signed && untouched && events | grep -q "card FAIL card2: format: the check of the file system failed$"'
rm -f "$D"; newcard 300; forget

### 5. the request of the launcher through card-event
newcard 300
# slot2, which releases the card and mounts the new ROMS around card2, has its own suite
cat > "$W/bin/slot2" <<EOF
#!/bin/sh
[ "\$1" = build-card2 ] && exec busybox sh "$C2"
EOF
chmod +x "$W/bin/slot2"
export SLOT2_BIN=$W/bin/slot2
forget_status
$EV request build-card2
check "request: running at once, or already done" '[ "$(status)" = running ] || [ "$(status | cut -d" " -f1)" = ok ]'
n=0; while [ "$(status)" = running ] && [ $n -lt 1200 ]; do sleep 0.1; n=$((n + 1)); done
check "request: the worker built the card" '[ "$(status | cut -d" " -f1)" = ok ] && [ "$(bytes "$D" 440 4)" = 324d554c ] && untouched'
check "request: the state says so, in the contract's format" '[ "$(sed -n 1p "$W/card/state")" = "version 1" ] && [ "$(sed -n "\$p" "$W/card/state")" = "pid 1" ]'
sleep 30 & SLEEPER=$!
echo "$SLEEPER" > "$W/card2.pid"; $EV request build-card2
check "request while one runs: dropped" '[ "$(events | grep -c "card2: busy, request dropped")" = 2 ]'
kill "$SLEEPER"; rm -f "$W/card2.pid"
check "service: a stale state and its parts go at the start" 'grep -q "rm -rf \"\$CARD_PARTS\"" aports/lume-saves/files/usr/libexec/lume/card && grep -q "\"\$CARD_DIR\"/state" aports/lume-saves/files/usr/libexec/lume/card'
check "package: the worker is executable in git" '[ -x aports/lume-saves/files/usr/libexec/lume/card2 ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
