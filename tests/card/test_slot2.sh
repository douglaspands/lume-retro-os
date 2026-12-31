#!/bin/busybox sh
# second-card 2.2: card 2 in use for games (slot2, the worker of lume-card, with the service and
# card-event at the end). Runs in the builder container: busybox sh tests/card/test_slot2.sh
#
# Real here: the shell code, the state, the locks (flock), the processes, the file systems of the
# image files (mkfs, fsck.exfat, the dirty flag in the raw sector), sync -f, fsync.
# Replaced: sysfs and /proc/mounts (files), mount and umount (the container cannot mount): the
# files of a partition are the folder <image>.d, linked at the mount point; an umount is refused
# while a process has a file or its working directory there, as the kernel does. blockdev only
# notes its calls. So the kernel's side (real umounts, surprise removal, errors=remount-ro, udev)
# is proved on a console only.
set -u
cd "$(dirname "$0")/../.."
REPO=$PWD
LIBEXEC="$REPO/aports/lume-saves/files/usr/libexec/lume"
W=$(mktemp -d)
chmod 755 "$W"
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }
sum() { sha256sum < "$1" | cut -d' ' -f1; }

mkdir -p "$W/bin" "$W/dev" "$W/sys" "$W/ctl" "$W/logs" "$W/run/card/use" "$W/boot" "$W/storage" "$W/storage2" "$W/img" "$W/tmp"
export TMPDIR=$W/tmp
echo 200 > "$W/logs/boot-n"
for u in game copy pc; do : > "$W/run/card/use/$u"; done
S=$W/run/card/state
MNT=$W/storage2
WORK=$W/run/card-slot2

### the commands that are replaced
cat > "$W/bin/mount" <<'EOF'
#!/bin/busybox sh
# mount -t <fs> -o <opts> <dev> <dir>  |  mount -o remount,<rw|ro> <dir>
echo "mount $*" >> "$W/calls"
flag() { printf "\\$(printf %03o "$2")" | dd of="$1" bs=1 seek=106 conv=notrunc 2>/dev/null; }
if [ "$1" = -o ]; then
	mode=${2#remount,} dir=$3
	[ ! -e "$W/ctl/no-$mode" ] || exit 32
	read -r dev d fs opts rest < "$W/m2" || exit 32
	[ "$fs $mode" != "exfat rw" ] || flag "$dev" $(($(dd if="$dev" bs=1 skip=106 count=1 2>/dev/null | hexdump -v -e '/1 "%u"') | 2))
	echo "$dev $d $fs $mode,${opts#*,} 0 0" > "$W/m2"
else
	fs=$2 opts=$4 dev=$5 dir=$6
	[ ! -e "$W/ctl/no-mount" ] || exit 32
	[ ! -s "$W/m2" ] && [ -z "$(ls -A "$dir")" ] || exit 32
	mkdir -p "$dev.d"
	dd if="$dev" bs=1 skip=106 count=1 2>/dev/null > "$W/flag-before"
	rmdir "$dir" && ln -s "$dev.d" "$dir"
	echo "$dev $dir $fs $opts 0 0" > "$W/m2"
fi
cat "$W/m1" "$W/m2" > "$W/mounts.new" && mv "$W/mounts.new" "$W/mounts"
EOF
cat > "$W/bin/umount" <<'EOF'
#!/bin/busybox sh
# umount [-l] <dir>
echo "umount $*" >> "$W/calls"
echo "state $(sed -n 's/^slot2 //p' "$W/run/card/state")" >> "$W/calls"
lazy=
[ "$1" != -l ] || { lazy=1; shift; }
read -r dev d fs opts rest < "$W/m2" || exit 1
ctl=$(cat "$W/ctl/umount" 2>/dev/null)
[ -n "$lazy" ] || case $ctl in
busy) exit 1 ;;
stuck) while [ -e "$W/ctl/umount" ]; do sleep 0.1; done; exit 1 ;;
esac
[ "$ctl" != never ] || exit 1
if [ -z "$lazy" ]; then
	for l in /proc/[0-9]*/cwd /proc/[0-9]*/fd/*; do
		case $(readlink "$l") in "$dev.d" | "$dev.d"/*) exit 1 ;; esac
	done
fi
rm "$d" && mkdir "$d"
: > "$W/m2"
cp "$W/m1" "$W/mounts.new" && mv "$W/mounts.new" "$W/mounts"
# as the kernel: out of the table first, then what is pending goes to the card
[ "$ctl" != hang ] || while [ -e "$W/ctl/umount" ]; do sleep 0.1; done
[ "$fs" != exfat ] || [ "$ctl" = dirty ] || [ ! -e "$dev" ] || dd if="$W/flag-before" of="$dev" bs=1 seek=106 conv=notrunc 2>/dev/null
exit 0
EOF
cat > "$W/bin/blockdev" <<'EOF'
#!/bin/busybox sh
echo "blockdev $*" >> "$W/calls"
[ ! -e "$W/ctl/flush-fails" ] || exit 1
[ "$1" != --rereadpt ] || [ ! -e "$W/ctl/held" ] || exit 1
while [ -e "$W/ctl/flush-hangs" ]; do sleep 0.1; done
EOF
cat > "$W/bin/sync" <<'EOF'
#!/bin/busybox sh
echo "sync $*" >> "$W/calls"
while [ -e "$W/ctl/sync-hangs" ]; do sleep 0.1; done
exec busybox sync "$@"
EOF
# lume-cardid --sync, for card 2: as the kernel, a write that was lost (ctl/lost: the error) is told once
cat > "$W/bin/sync2" <<'EOF'
#!/bin/busybox sh
echo "sync $*" >> "$W/calls"
while [ -e "$W/ctl/sync-hangs" ]; do sleep 0.1; done
[ ! -e "$W/ctl/lost" ] || { echo "lume-cardid: sync of $1: $(cat "$W/ctl/lost")" >&2; rm "$W/ctl/lost"; exit 1; }
exec busybox sync -f "$@"
EOF
# ctl/dev-lost: the device lost a write, told once, at the <n>th fsync of it
cat > "$W/bin/fsync" <<'EOF'
#!/bin/busybox sh
case "$1" in "$W/dev/"*)
	if [ -e "$W/ctl/dev-lost" ]; then
		read -r n < "$W/ctl/dev-lost"
		if [ "$n" -gt 1 ]; then echo $((n - 1)) > "$W/ctl/dev-lost"; else rm "$W/ctl/dev-lost"; echo "fsync: $1: I/O error" >&2; exit 1; fi
	fi ;;
esac
exec busybox fsync "$@"
EOF
cat > "$W/bin/fsck" <<'EOF'
#!/bin/busybox sh
# the real one; ctl/fsck is a script run with the repair (-p), its exit code the answer
echo "fsck $1" >> "$W/calls"
[ "$1" != -n ] || [ ! -e "$W/ctl/bad" ] || { echo "ERROR: a test error"; exit 4; }
if [ "$1" = -p ] && [ -e "$W/ctl/fsck" ]; then
	fsck.exfat "$@" > /dev/null 2>&1
	. "$W/ctl/fsck"
fi
exec fsck.exfat "$@"
EOF
chmod +x "$W"/bin/*
export W

export CARD_LIBDIR="$REPO/aports/lume-core/files/usr/libexec/lume" LUME_RUN="$W/run" CARD_DIR="$W/run/card" \
	CARD_PARTS="$W/run/card-work" CARD_PID=1 LOGS_RAM="$W/logs" CARD_DEV="$W/dev" CARD2_SYS="$W/sys" \
	CARD2_BOOT="$W/boot" CARD_MOUNTS="$W/mounts" CARD_STORAGE="$W/storage" CARD_STORAGE2="$MNT" \
	CARD2_MOUNT="$W/bin/mount" CARD2_UMOUNT="$W/bin/umount" BLOCKDEV="$W/bin/blockdev" SYNC="$W/bin/sync" SYNC2="$W/bin/sync2" \
	FSCK_EXFAT="$W/bin/fsck" FSYNC="$W/bin/fsync" SETTLE=0.02 T_SYNC=2 T_UMOUNT=2 T_FLUSH=2 T_GAME=1 \
	CARD2_BIN="$W/bin/card2" SLOT2_BIN="$W/bin/slot2" CARD2_PID="$W/run/card2.pid" \
	INDEX_CARD2="$W/bin/index"   # made in part 12 only: before it, an image without it
printf '#!/bin/busybox sh\nexec busybox sh "%s" "$@"\n' "$LIBEXEC/slot2" > "$W/bin/slot2"
chmod +x "$W/bin/slot2"
slot2() { "$W/bin/slot2" "$@"; }
key() { sed -n "s/^$1 //p" "$S" 2>/dev/null; }
events() { cat "$W/logs/events.pending" 2>/dev/null; }
event_is() { events | grep -q " 200 card $1 card2: $2"; }
calls() { cat "$W/calls"; }
wait_for() { local n=0; while ! eval "$1" && [ $n -lt 100 ]; do sleep 0.1; n=$((n + 1)); done; eval "$1"; }

hold() { ( exec 4< "$W/run/card/use/$1"; flock -s 4; exec sleep 60 ) & HOLDER=$!; sleep 0.2; }   # a program with the lock

### the images
CID0=035344534331364780aabbccdd013a11 CIDA=1b534d454231515430112233440148c3 CIDB=1b534d454231515430112233440148ff
mk() {  # <name> <MiB> <exfat|vfat> [<label>]
	truncate -s "$2M" "$W/img/$1"
	if [ "$3" = exfat ]; then mkfs.exfat -L "${4:-GAMES}" "$W/img/$1"; else busybox mkfs.vfat -n "${4:-GAMES}" "$W/img/$1"; fi > /dev/null 2>&1
}
mk exfat 16 exfat; mk boot 64 vfat BOOT; mk fat 64 vfat
truncate -s 16M "$W/img/other"; echo "another format" | dd of="$W/img/other" conv=notrunc 2>/dev/null
cp "$W/img/exfat" "$W/img/dirty"; printf '\002' | dd of="$W/img/dirty" bs=1 seek=106 conv=notrunc 2>/dev/null
truncate -s 1M "$W/img/mbr"
cp "$W/img/mbr" "$W/img/lume"; printf 'LUM2' | dd of="$W/img/lume" bs=1 seek=440 conv=notrunc 2>/dev/null
printf '2MUL' | dd of="$W/img/lume" bs=1 seek=440 conv=notrunc 2>/dev/null
cp "$W/img/mbr" "$W/img/unfinished"; printf 'FMT2' | dd of="$W/img/unfinished" bs=1 seek=440 conv=notrunc 2>/dev/null

disk() {  # <n> <cid> <disk image> [<partition image>...]: the disk mmcblk<n> appears
	local n=$1 d="$W/sys/mmcblk$1" cid=$2 i=1
	SEQ=$((SEQ + 1))
	rm -rf "$d" "$d"p* "$W/dev/mmcblk$n" "$W/dev/mmcblk$n"p*
	mkdir -p "$d/device"
	cp "$W/img/$3" "$W/dev/mmcblk$n"
	shift 3
	echo SD > "$d/device/type"; echo "$cid" > "$d/device/cid"; echo $SEQ > "$d/diskseq"; echo 0 > "$d/ro"
	while [ $# -gt 0 ]; do
		mkdir "$d/mmcblk${n}p$i"; echo $i > "$d/mmcblk${n}p$i/partition"; echo "179:$((n * 96 + i))" > "$d/mmcblk${n}p$i/dev"
		ln -s "mmcblk$n/mmcblk${n}p$i" "$W/sys/mmcblk${n}p$i"
		[ "$1" = - ] || cp "$W/img/$1" "$W/dev/mmcblk${n}p$i"
		if [ "$1" = - ]; then echo 2048; else echo $(($(wc -c < "$W/img/$1") / 512)); fi > "$d/mmcblk${n}p$i/size"
		i=$((i + 1)); shift
	done
	echo 64000 > "$d/size"
}
SEQ=0
disk 0 $CID0 lume boot exfat
system_on() { printf '%s %s vfat ro 0 0\n%s %s exfat rw 0 0\n%s' "$W/dev/mmcblk$1p1" "$W/boot" "$W/dev/mmcblk$1p2" "$W/storage" "${2:-}" > "$W/m1"; cp "$W/m1" "$W/mounts"; }
pull() { rm -rf "$W"/sys/mmcblk1* "$W"/dev/mmcblk1 "$W"/dev/mmcblk1p?; }   # the card leaves (what was mounted stays)
fresh() {  # a console that starts with the slot empty
	rm -rf "$W"/ctl/* "$W/run/card-work" "$WORK" "$S" "$W"/dev/*.d "$MNT"; mkdir "$MNT"
	pull; : > "$W/m2"; system_on 0; : > "$W/calls"; : > "$W/logs/events.pending"
}
card_a() { disk 1 $CIDA mbr exfat; }
card_b() { disk 1 $CIDB mbr exfat; rm -rf "$W/dev/mmcblk1p1.d"; }
card_a_later() { SEQ=$((SEQ + 50)); card_a; }   # from a subshell: its SEQ is not kept
sums() { (cd "$W/dev" && find . -type f | sort | while read -r f; do sha256sum "$f"; done); }
ready() { [ "$(key slot2)" = ready ]; }
mounts_n() { grep -c '^mount -t' "$W/calls"; }

### 1. what is used as card 2, and what is done to it
fresh; slot2 look
check "no card: absent, nothing mounted" '[ "$(cat "$S")" = "$(printf "version 1\nslot2 absent\npid 1")" ] && [ ! -s "$W/calls" ]'
card_a; slot2 look
check "exFAT: ready, with its format, size and identity" 'ready && [ "$(key slot2-fs)" = exfat ] && [ "$(key slot2-size)" = $((64000 * 512)) ] && key slot2-id | grep -qE "^[0-9a-f]{16} 1$"'
check "exFAT: read-only first, then for writing" '[ "$(grep ^mount "$W/calls" | cut -d" " -f1-5 | tr "\n" "|")" = "mount -t exfat -o ro,uid=1000,gid=1000,fmask=0022,dmask=0022,noatime,errors=remount-ro|mount -o remount,rw $MNT|" ]'
check "exFAT: the four folders, and only them" '[ "$(ls -A "$MNT" | tr "\n" " ")" = ".lume-card bios roms saves states " ]'
ID=$(key slot2-id)
check ".lume-card: the pair of the state" '[ "$(cat "$MNT/.lume-card")" = "$(printf "version 1\nid %s\ncount 1" "${ID% *}")" ]'
echo data > "$MNT/saves/a"
: > "$W/calls"; slot2 look
check "a look with nothing new does nothing" 'ready && [ ! -s "$W/calls" ] && [ "$(key slot2-id)" = "$ID" ]'
slot2 eject-card2
check "removal: safe and ok" '[ "$(key slot2)" = safe ] && [ "$(key eject-card2)" = ok ] && [ -z "$(key slot2-id)" ] && [ ! -s "$W/m2" ]'
check "removal: sync, umount while ejecting, then the device flushed" '[ "$(grep -v "^blockdev.*p1$" "$W/calls" | tr "\n" "|")" = "sync $MNT|umount $MNT|state ejecting|blockdev --flushbufs $W/dev/mmcblk1|" ]'
check "removal: never a lazy umount" '! grep -q "umount -l" "$W/calls"'
slot2 look
check "ejected: not mounted again by itself" '[ "$(key slot2)" = safe ]'
slot2 eject-card2
check "removal of a safe card: ok" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ]'
slot2 mount-card2
check "used again: ready, the same id and one more" 'ready && [ "$(key mount-card2)" = ok ] && [ "$(key slot2-id)" = "${ID% *} 2" ] && [ "$(cat "$MNT/saves/a")" = data ]'
slot2 eject-card2; pull; slot2 look
check "taken out when safe: absent" '[ "$(key slot2)" = absent ] && [ -z "$(key slot2-fs)$(key slot2-size)" ]'
slot2 eject-card2; slot2 mount-card2
check "requests without a card: nocard" '[ "$(key eject-card2)" = "fail nocard" ] && [ "$(key mount-card2)" = "fail nocard" ]'
card_a; slot2 look
check "put back: ready, the old results gone" 'ready && [ -z "$(key eject-card2)$(key mount-card2)" ]'
check "the state of a card in use is the frozen format" '[ "$(cut -d" " -f1 "$S" | tr "\n" " ")" = "version slot2 slot2-fs slot2-id slot2-size pid " ]'

fresh; disk 1 $CIDA lume boot exfat; slot2 look
check "Lume card: partition 2" 'ready && grep -q "^$W/dev/mmcblk1p2 " "$W/m2"'
fresh; disk 1 $CIDA lume boot other; slot2 look
check "Lume card without a ROMS: badfs, BOOT never used" '[ "$(key slot2)" = "refused badfs" ] && [ ! -s "$W/calls" ] || ! grep -q ^mount "$W/calls"'
fresh; disk 1 $CIDA mbr boot fat; slot2 look
check "FAT32: ready, BOOT skipped, UTF-8 names" 'ready && [ "$(key slot2-fs)" = vfat ] && grep -q "^$W/dev/mmcblk1p2 .*errors=remount-ro,utf8 " "$W/m2"'
fresh; disk 1 $CIDA exfat; slot2 look
check "without a partition table: the whole disk" 'ready && grep -q "^$W/dev/mmcblk1 " "$W/m2"'
fresh; disk 1 $CIDA other; B=$(sums); slot2 look
check "another format: badfs, nothing written" '[ "$(key slot2)" = "refused badfs" ] && [ -n "$(key slot2-size)" ] && [ "$(sums)" = "$B" ]'
slot2 eject-card2
check "removal of a refused card: fail, as it was" '[ "$(key eject-card2)" = "fail other" ] && [ "$(key slot2)" = "refused badfs" ]'

fresh; disk 1 $CIDA unfinished exfat; B=$(sums); slot2 look
check "a format that was cut: badfs also with a file system there, never mounted, nothing written" '[ "$(key slot2)" = "refused badfs" ] && [ "$(sums)" = "$B" ] && ! grep -q ^mount "$W/calls" && event_is FAIL "refused (badfs): a format that did not end"'

### .lume-card
mark_case() { fresh; card_a; mkdir -p "$W/dev/mmcblk1p1.d"; printf "$1" > "$W/dev/mmcblk1p1.d/.lume-card"; slot2 look; }
I=3f9c0a17be52d846
mark_case "version 1\nid $I\ncount 41\nmore\n"
check ".lume-card: one more" '[ "$(key slot2-id)" = "$I 42" ]'
for bad in "version 2\nid $I\ncount 41\n" "version 1\nid $I\n" "version 1\nid $I\ncount 041\n" "version 1\nid ${I}0\ncount 4\n" "version 1\nid $I\ncount 999999999\n" "version 1\nid $I\ncount 4\n$(printf '%0600d' 0)"; do
	mark_case "$bad"
	check ".lume-card: another id for $(printf "$bad" | tr '\n' ' ' | cut -c1-48)" 'ready && key slot2-id | grep -qE "^[0-9a-f]{16} 1$" && [ "$(key slot2-id)" != "$I 1" ]'
done

### 2. refused, with nothing written (D20): the images and the mount table as before
refuse_case() {  # <name> <reason>
	B=$(sums) M=$(cat "$W/mounts") R=$2
	slot2 look
	check "refused, $1: $2, nothing written" '[ "$(key slot2)" = "refused $R" ] && [ "$(sums)" = "$B" ] && [ "$(cat "$W/mounts")" = "$M" ] && [ -z "$(ls -A "$MNT")" ] && [ -z "$(find "$W"/dev/*.d -type f 2>/dev/null)" ] && event_is FAIL "refused ($R)"'
}
fresh; disk 1 $CID0 mbr exfat; refuse_case "the CID of the system card" samecid
fresh; disk 1 "" mbr exfat; refuse_case "an empty CID" read
fresh; disk 1 00000000000000000000000000000000 mbr exfat; refuse_case "a CID of zeros" read
fresh; card_a; rm "$W/sys/mmcblk1/device/cid"; refuse_case "no CID" read
fresh; card_a; mv "$W/sys/mmcblk0/device/cid" "$W/cid0"; refuse_case "no CID on the system card" other; mv "$W/cid0" "$W/sys/mmcblk0/device/cid"
fresh; disk 1 $CIDA lume boot exfat; system_on 1; refuse_case "the slots swapped (the system on mmcblk1)" system
fresh; card_a; system_on 0 "$W/dev/mmcblk1p1 /media/x exfat rw 0 0
"; refuse_case "mounted somewhere else" mounted
fresh; card_a; sed -i 2d "$W/m1"; cp "$W/m1" "$W/mounts"; refuse_case "/storage not found" other
fresh; card_a; sed -i 1d "$W/m1"; cp "$W/m1" "$W/mounts"; refuse_case "/boot not found" other
fresh; card_a; sed -i 's|/dev/mmcblk0p2|/dev/dm-0|' "$W/m1"; cp "$W/m1" "$W/mounts"; refuse_case "/storage on an unknown disk" other
fresh; card_a; echo MMC > "$W/sys/mmcblk1/device/type"; refuse_case "an eMMC" notsd
fresh; card_a; rm "$W/sys/mmcblk1/device/type"; refuse_case "no type" notsd
fresh; card_a; echo 1 > "$W/sys/mmcblk1/ro"; refuse_case "the read-only switch" readonly
fresh; card_a; touch "$W/ctl/no-rw"; refuse_case "no mount for writing" readonly
fresh; card_a; touch "$W/ctl/no-mount"; refuse_case "no mount" damaged
fresh; disk 1 $CIDA mbr -; refuse_case "a partition that cannot be read" read
# larger than the card. In every other case here the file system is exactly as large as its partition
shrink() { echo $(($(cat "$W/sys/mmcblk1/$1/size") - 1)) > "$W/sys/mmcblk1/$1/size"; }   # what the kernel leaves of it
table() {  # <image> <type in octal> <sectors>: a table with partition 1 at sector 2048
	cp "$W/img/mbr" "$W/img/$1"
	{ printf "\\000\\376\\377\\377\\$2\\376\\377\\377\\000\\010\\000\\000"
		printf "\\$(printf %03o $(($3 & 255)))\\$(printf %03o $(($3 >> 8 & 255)))\\$(printf %03o $(($3 >> 16 & 255)))\\000"
	} | dd of="$W/img/$1" bs=1 seek=446 conv=notrunc 2>/dev/null
}
fresh; card_a; shrink mmcblk1p1; refuse_case "exFAT one sector larger than its place" size
fresh; disk 1 $CIDA mbr boot fat; shrink mmcblk1p2; refuse_case "FAT32 one sector larger than its place" size
fresh; disk 1 $CIDA exfat; echo 32767 > "$W/sys/mmcblk1/size"; refuse_case "no table, exFAT larger than the card" size
fresh; card_a; rm "$W/sys/mmcblk1/mmcblk1p1/size"; refuse_case "a partition of no known size" read
fresh; card_a; printf '\001' | dd of="$W/dev/mmcblk1p1" bs=1 seek=79 conv=notrunc 2>/dev/null; refuse_case "exFAT of 2^56 sectors" size
table past 007 61953; table exact 007 61952; table gpt 356 16777215
fresh; disk 1 $CIDA past exfat; refuse_case "the table ends one sector past the card" size
fresh; disk 1 $CIDA exact exfat; slot2 look
check "the table ends with the card: ready" ready
fresh; disk 1 $CIDA gpt exfat; slot2 look
check "a GPT: its line in the MBR is not taken for the partition" ready
fresh; disk 1 $CIDA exfat; echo 32768 > "$W/sys/mmcblk1/size"; slot2 look
check "no table, exFAT as large as the card: ready" ready
fresh; card_a; mkdir -p "$W/dev/mmcblk1p1.d"; printf "version 1\nid $I\ncount 41\n" > "$W/dev/mmcblk1p1.d/.lume-card"; shrink mmcblk1p1; slot2 look
check "a card used before, larger than it is: refused too, its mark as it was" '[ "$(key slot2)" = "refused size" ] && [ -z "$(key slot2-id)" ] && grep -qx "count 41" "$W/dev/mmcblk1p1.d/.lume-card" && [ ! -s "$W/m2" ]'
slot2 mount-card2
check "asked for again: refused again" '[ "$(key mount-card2)" = "fail size" ] && [ "$(key slot2)" = "refused size" ]'
fresh; card_a; touch "$MNT/x"; slot2 look
check "refused: something in /storage2" '[ "$(key slot2)" = "refused other" ] && [ ! -s "$W/m2" ]'
fresh; card_a; touch "$W/ctl/no-rw"; slot2 look; rm "$W/ctl/no-rw"; slot2 look
check "a refused card is not tried again by itself" '[ "$(key slot2)" = "refused readonly" ]'
slot2 mount-card2
check "a refused card is tried again when asked" 'ready && [ "$(key mount-card2)" = ok ]'
fresh; disk 1 $CID0 mbr exfat; B=$(sums); slot2 look; slot2 mount-card2
check "asked again, the same CID: samecid" '[ "$(key mount-card2)" = "fail samecid" ] && [ "$(key slot2)" = "refused samecid" ] && [ "$(sums)" = "$B" ]'
# the identity cannot be written: a full card
fresh; card_a; mkdir -p "$W/dev/mmcblk1p1.d/.lume-card/x"; slot2 look
check "the identity cannot be written: refused write, unmounted" '[ "$(key slot2)" = "refused write" ] && [ ! -s "$W/m2" ]'

### 3. exFAT not unmounted the last time (D21)
fresh; disk 1 $CIDA mbr dirty; mkdir -p "$W/dev/mmcblk1p1.d/saves/x"; echo save > "$W/dev/mmcblk1p1.d/saves/x/secret-name"; slot2 look
check "dirty: checked, repaired, ready" 'ready && [ "$(grep -E "^(fsck|mount -t|umount)" "$W/calls" | cut -d" " -f1,2 | tr "\n" "|")" = "fsck -n|mount -t|umount $MNT|fsck -p|mount -t|" ]'
check "dirty: the events" 'event_is OK "dirty (flags 0x0002): 0 problem(s) to repair$" && event_is OK "dirty: checked: " && ! event_is FAIL "repair" && [ -z "$(key slot2-repair)" ]'
slot2 eject-card2
check "dirty: the flag is gone from the card after the removal" '[ "$(key slot2)" = safe ] && [ "$(dd if="$W/dev/mmcblk1p1" bs=1 skip=106 count=1 2>/dev/null | hexdump -v -e "/1 \"%u\"")" = 0 ]'
fresh; disk 1 $CIDA mbr dirty; D=$W/dev/mmcblk1p1.d; mkdir -p "$D/saves/x" "$D/states"
for n in 1 2 3; do echo "save $n" > "$D/saves/x/secret-$n"; echo "state $n" > "$D/states/secret-$n"; done
echo 'rm "$W/dev/mmcblk1p1.d/saves/x/secret-1"; : > "$W/dev/mmcblk1p1.d/states/secret-2"; echo longer >> "$W/dev/mmcblk1p1.d/states/secret-3"; exit 1' > "$W/ctl/fsck"
slot2 look
check "a repair that lost data: ready, never silent" 'ready && event_is OK "dirty: checked: errors corrected$" && event_is FAIL "repair: saves: 1 file(s) gone, 0 with another size$" && event_is FAIL "repair: states: 0 file(s) gone, 2 with another size$"'
check "a repair that lost data: the launcher is told" '[ "$(key slot2-repair)" = "1 2" ]'
slot2 eject-card2; check "a repair: told only while the card is in use" '[ -z "$(key slot2-repair)" ]'
check "a repair: no file name in the log, no list left" '! events | grep -q secret && [ ! -e "$WORK/before" ] && [ ! -e "$WORK/after" ]'
fresh; disk 1 $CIDA mbr dirty; echo 'exit 4' > "$W/ctl/fsck"; slot2 look
check "not repairable: damaged, never for writing" '[ "$(key slot2)" = "refused damaged" ] && [ ! -s "$W/m2" ] && ! grep -q "remount,rw" "$W/calls"'
fresh; disk 1 $CIDA mbr dirty; touch "$W/ctl/no-mount"; echo 'rm "$W/ctl/no-mount"; exit 1' > "$W/ctl/fsck"; slot2 look
check "dirty, not readable before the repair: said in the log" 'ready && event_is FAIL "repair: saves and states not compared" && [ "$(key slot2-repair)" = unknown ]'

### a copy on card 1 before a repair (task 2.14)
cat > "$W/bin/df" <<'EOF'
#!/bin/busybox sh
printf 'Filesystem 1024-blocks Used Available Capacity Mounted\nx 1 1 %s 1%% /\n' "$(cat "$W/ctl/free" 2>/dev/null || echo 99999999)"
EOF
cat > "$W/bin/cp" <<'EOF'
#!/bin/busybox sh
busybox cp "$@"
[ ! -e "$W/ctl/cp-fails" ] || exit 1
[ ! -e "$W/ctl/cp-hangs" ] || exec sleep 60
EOF
chmod +x "$W/bin/df" "$W/bin/cp"; export DF="$W/bin/df" CP="$W/bin/cp" T_COPY=3
REC=$W/storage/recovery
# broken <repair script>: a card with errors, three saves and three states, seen by the service
broken() {
	fresh; rm -rf "$REC"; disk 1 $CIDA mbr dirty; D=$W/dev/mmcblk1p1.d
	echo 1 > "$W/ctl/bad"; echo "$1" > "$W/ctl/fsck"
	mkdir -p "$D/saves/x" "$D/states" "$W/storage/saves"; printf 'version 1\nid %s\ncount 4\n' $I > "$D/.lume-card"
	for n in 1 2 3; do echo "save $n" > "$D/saves/x/secret $n"; echo "state $n" > "$D/states/secret $n"; done
	echo "card 1" > "$W/storage/saves/own"; OWN=$(cat "$W/storage/saves/own" | sum /dev/stdin)
}
copies() { ls "$REC" 2>/dev/null | wc -l; }
own_kept() { [ "$(sum "$W/storage/saves/own")" = "$OWN" ] && [ "$(ls -A "$W/storage/saves")" = own ]; }
fresh; rm -rf "$REC"; disk 1 $CIDA mbr dirty; mkdir -p "$W/dev/mmcblk1p1.d/saves"; echo a > "$W/dev/mmcblk1p1.d/saves/a"; slot2 look
check "copy: only marked dirty, no error: none is made" 'ready && [ ! -e "$REC" ]'
broken 'exit 1'; slot2 look
check "copy: nothing lost: removed again" 'ready && event_is OK "repair: saves and states copied first to recovery/card2-$I-" && [ "$(copies)" = 0 ] && [ -z "$(key slot2-repair)" ] && own_kept'
broken 'printf "SAVE 2\n" > "$W/dev/mmcblk1p1.d/saves/x/secret 2"; exit 1'; slot2 look
N=$(ls "$REC")
check "copy: a save corrupted with the same size is seen" 'ready && [ "$(key slot2-repair)" = "0 1 $N" ] && event_is FAIL "repair: saves: 0 file(s) gone, 1 changed$"'
check "copy: it stays, whole, as before the repair" '[ "$(cat "$REC/$N/saves/x/secret 2")" = "save 2" ] && [ "$(find "$REC/$N" -type f | wc -l)" = 6 ] && own_kept'
check "copy: compared before the card takes a write" '[ "$(grep -nE "remount,rw" "$W/calls" | wc -l)" = 1 ] && [ "$(cat "$D/saves/x/secret 2")" = "SAVE 2" ]'
check "copy: no file name in the log" '! events | grep -q secret'
broken 'rm "$W/dev/mmcblk1p1.d/saves/x/secret 1" "$W/dev/mmcblk1p1.d/states/secret 3"; exit 1'
mkdir -p "$REC/card2-old"; echo old > "$REC/card2-old/a"; slot2 look
N=$(ls "$REC" | grep -v old)
check "copy: files gone: said, with the folder" '[ "$(key slot2-repair)" = "2 0 $N" ] && [ -f "$REC/$N/saves/x/secret 1" ] && [ -f "$REC/$N/states/secret 3" ]'
broken 'exit 1'; mkdir -p "$REC/card2-old"; echo old > "$REC/card2-old/a"; slot2 look
check "copy: only the folder of this run is removed" '[ "$(ls "$REC")" = card2-old ] && [ "$(cat "$REC/card2-old/a")" = old ]'
broken 'rm "$W/dev/mmcblk1p1.d/saves/x/secret 1"; exit 1'; echo 262144 > "$W/ctl/free"; slot2 look
check "copy: no room on card 1: repaired, and told there is none" 'ready && [ ! -e "$REC" ] && [ "$(key slot2-repair)" = "1 0" ] && event_is FAIL "repair: no copy .*: card 1 has no room"'
broken 'rm "$W/dev/mmcblk1p1.d/saves/x/secret 1"; exit 1'; touch "$W/ctl/cp-fails"; slot2 look
check "copy: a file that cannot be read: no copy at all, repaired" 'ready && [ "$(copies)" = 0 ] && [ "$(key slot2-repair)" = "1 0" ] && event_is FAIL "repair: no copy .*: not all could be read"'
broken 'rm "$W/dev/mmcblk1p1.d/saves/x/secret 1"; exit 1'; touch "$W/ctl/cp-hangs"; slot2 look
check "copy: a read that hangs: given up in time, repaired" 'ready && [ "$(copies)" = 0 ] && [ "$(key slot2-repair)" = "1 0" ]'
broken 'exit 1'; T_COMPARE=0 slot2 look
check "copy: not all compared in time: unknown, the copy kept and said" 'ready && [ "$(copies)" = 1 ] && [ "$(key slot2-repair)" = "unknown $(ls "$REC")" ]'
broken 'exit 4'; slot2 look
check "copy: not repairable: the card refused, the copy kept and said" '[ "$(key slot2)" = "refused damaged" ] && [ "$(key slot2-repair)" = "unknown $(ls "$REC")" ] && [ "$(copies)" = 1 ]'
N=$(ls "$REC"); mkdir "$REC/card2-old"; echo old > "$REC/card2-old/a"
# again: the card out and back in, still with no repair
again() { pull; slot2 look; mv "$D" "$W/keep"; disk 1 $CIDA mbr dirty; mv "$W/keep" "$D"; slot2 look; }
again; again
check "copy: no repair, tried again: the first copy is the only one, and said" '[ "$(key slot2)" = "refused damaged" ] && [ "$(ls "$REC" | grep -vc old)" = 1 ] && [ -d "$REC/$N" ] && [ "$(key slot2-repair)" = "unknown $N" ]'
check "copy: the first copy whole, another folder untouched" '[ "$(find "$REC/$N" -type f | wc -l)" = 6 ] && [ "$(cat "$REC/card2-old/a")" = old ]'
echo "SAVE 1" > "$D/saves/x/secret 1"; again
check "copy: tried again with another content: a second copy" '[ "$(ls "$REC" | grep -vc old)" = 2 ] && [ "$(cat "$REC/$N/saves/x/secret 1")" = "save 1" ] && [ "$(key slot2-repair)" != "unknown $N" ]'
echo more > "$D/states/new"; again
check "copy: one file more: a third copy" '[ "$(ls "$REC" | grep -vc old)" = 3 ]'
again
check "copy: equal to the last, not to the first: still three" '[ "$(ls "$REC" | grep -vc old)" = 3 ]'
broken 'exit 4'; slot2 look
pull; slot2 look
check "copy: the card taken out: no word of it any more, the copy stays" '[ -z "$(key slot2-repair)" ] && [ "$(copies)" = 1 ]'
rm -rf "$REC" "$W/storage/saves"

### 4. contact, and cards that change
fresh
( n=0; while [ $n -lt 6 ]; do card_a; sleep 0.03; pull; sleep 0.02; n=$((n + 1)); done; card_a ) & BOUNCE=$!
for n in 1 2 3 4 5 6; do "$W/bin/slot2" look & sleep 0.05; done
wait $BOUNCE; slot2 look; wait_for ready
check "contact bounce: one mount" '[ "$(mounts_n)" = 1 ] && [ "$(key slot2-id | cut -d" " -f2)" = 1 ]'
fresh; card_a
( while [ ! -e "$W/stop" ]; do SEQ=$((SEQ + 1)); echo $SEQ > "$W/sys/mmcblk1/diskseq"; sleep 0.01; done ) & LOOSE=$!
slot2 look; touch "$W/stop"; wait $LOOSE; rm "$W/stop"
check "a contact that is never firm: refused read, nothing mounted" '[ "$(key slot2)" = "refused read" ] && [ "$(mounts_n)" = 0 ]'
fresh; card_a; slot2 look
pull; disk 1 $CIDB mbr exfat; slot2 look
check "another card in its place: the old one let go first, then a look at the new" 'grep -q "^umount -l" "$W/calls" && event_is FAIL "it left while in use"'
slot2 look
check "another card: ready, with an identity of its own" 'ready && [ "$(mounts_n)" = 2 ]'
fresh; card_a; slot2 look; slot2 eject-card2; pull; card_a; slot2 look
check "the same card put back: used again" ready

### 5. taken out while in use
fresh; card_a; slot2 look; : > "$W/calls"; pull; slot2 look
check "taken out, idle: gone, lazily unmounted" '[ "$(cat "$S")" = "$(printf "version 1\nslot2 gone\npid 1")" ] && [ ! -s "$W/m2" ] && [ -z "$(ls -A "$MNT")" ]'
check "taken out: gone before the umount" '[ "$(tr "\n" "|" < "$W/calls")" = "umount -l $MNT|state gone|" ]'
fresh; card_a; slot2 look
hold game; pull; T_GAME=5 "$W/bin/slot2" look & LOOK=$!
wait_for '[ "$(key slot2)" = gone ]'
check "taken out in a game: gone at once, still mounted while the game ends" '[ -s "$W/m2" ]'
kill $HOLDER; wait $HOLDER 2>/dev/null; wait $LOOK
check "taken out in a game: unmounted after it" '[ ! -s "$W/m2" ]'
fresh; card_a; slot2 look; echo never > "$W/ctl/umount"; pull; slot2 look; disk 1 $CIDB mbr exfat; slot2 look
check "the old mount does not go: the new card waits" '[ "$(key slot2)" = gone ] && [ "$(mounts_n)" = 1 ] && event_is FAIL "$MNT is still mounted"'
rm "$W/ctl/umount"; slot2 look
check "the old mount is gone: the new card is used" 'ready && [ "$(mounts_n)" = 2 ]'
fresh; card_a; slot2 look; sed -i 's/ rw,/ ro,/' "$W/m2" "$W/mounts"; slot2 look
check "read-only by an error of the card: refused read, unmounted" '[ "$(key slot2)" = "refused read" ] && [ ! -s "$W/m2" ] && event_is FAIL "errors while in use"'
slot2 look
check "a card that failed is not used again by itself" '[ "$(key slot2)" = "refused read" ]'

### 6. safe removal: always an answer, never a false `safe` (D11)
in_use() { fresh; card_a; slot2 look; ID=$(key slot2-id); : > "$W/calls"; }
kept() { ready && [ -s "$W/m2" ] && [ "$(key slot2-id)" = "$ID" ]; }   # as it was
free_locks() { for l in "$W"/run/card/use/* "$WORK/lock" "$WORK/waiting"; do flock -xn "$l" true || return 1; done; }
for u in game copy pc; do
	in_use
	hold $u; slot2 eject-card2
	check "the lock $u held: fail $u, not even an umount tried" '[ "$(key eject-card2)" = "fail $u" ] && kept && [ ! -s "$W/calls" ]'
	kill -9 $HOLDER; wait $HOLDER 2>/dev/null
	slot2 eject-card2
	check "the holder of $u killed: safe" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ] && free_locks'
done
in_use; rm "$W/run/card/use/pc"; slot2 eject-card2; : > "$W/run/card/use/pc"
check "a lock file missing: refused, not taken as free" '[ "$(key eject-card2)" = "fail other" ] && kept'
in_use; echo x > "$MNT/roms/file"
sleep 60 < "$MNT/roms/file" & LEFT=$!
sleep 0.1; slot2 eject-card2
check "a process without a lock with a file open: fail busy, ready" '[ "$(key eject-card2)" = "fail busy" ] && kept && ! grep -q "umount -l" "$W/calls"'
kill $LEFT; wait $LEFT 2>/dev/null; slot2 eject-card2
check "that process gone: safe" '[ "$(key slot2)" = safe ]'
in_use; ( cd "$MNT/roms" && exec sleep 60 ) & LEFT=$!
sleep 0.1; slot2 eject-card2
check "a process with its working directory there: fail busy, ready" '[ "$(key eject-card2)" = "fail busy" ] && kept && free_locks'
kill $LEFT; wait $LEFT 2>/dev/null
# a port with a mount namespace of its own keeps the card although the umount here works
in_use; mkdir -p "$W/proc/self/ns" "$W/proc/77/ns"; ln -s 'mnt:[1]' "$W/proc/self/ns/mnt"; ln -s 'mnt:[2]' "$W/proc/77/ns/mnt"
echo "40 30 179:97 / $MNT rw - exfat x rw" > "$W/proc/77/mountinfo"
SLOT2_PROC=$W/proc "$W/bin/slot2" eject-card2
check "held in another mount namespace: fail busy, ready" '[ "$(key eject-card2)" = "fail busy" ] && kept'
echo "40 30 179:2 / /x rw - exfat x rw" > "$W/proc/77/mountinfo"
SLOT2_PROC=$W/proc "$W/bin/slot2" eject-card2
check "a namespace without the card does not matter" '[ "$(key slot2)" = safe ]'
in_use; touch "$W/ctl/flush-fails"; slot2 eject-card2
check "the flush fails: fail write, never safe, in use again" '[ "$(key eject-card2)" = "fail write" ] && ready'
in_use; echo dirty > "$W/ctl/umount"; slot2 eject-card2
check "still marked as in use after the umount: fail write, never safe" '[ "$(key eject-card2)" = "fail write" ] && [ "$(key slot2)" != safe ]'

### the steps that hang on a bad card: an answer in a bounded time, and no lock left behind
bounded() {  # <verb>: the job, with the seconds it took in TOOK
	local a b
	a=$(date +%s); slot2 "$1"; b=$(date +%s); TOOK=$((b - a))
}
in_use; touch "$W/ctl/sync-hangs"; bounded eject-card2
check "sync hangs: fail write in time, ready" '[ $TOOK -lt 8 ] && [ "$(key eject-card2)" = "fail write" ] && kept'
check "sync hangs: the child that is left holds no lock" 'pgrep -f "$W/bin/sync" > /dev/null && free_locks'
slot2 eject-card2
check "sync hangs: another request answers busy" '[ "$(key eject-card2)" = "fail busy" ] && kept'
rm "$W/ctl/sync-hangs"; sleep 0.4; slot2 eject-card2
check "the sync came back: safe" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ]'
in_use; echo stuck > "$W/ctl/umount"; bounded eject-card2
check "umount hangs, still mounted: fail write in time, ready" '[ $TOOK -lt 8 ] && [ "$(key eject-card2)" = "fail write" ] && kept && free_locks'
rm "$W/ctl/umount"
in_use; echo hang > "$W/ctl/umount"; bounded eject-card2
check "umount hangs with the mount gone: fail write in time, ejecting, never safe" '[ $TOOK -lt 8 ] && [ "$(key eject-card2)" = "fail write" ] && [ "$(key slot2)" = ejecting ] && free_locks'
slot2 look; slot2 mount-card2
check "while it hangs: nothing is mounted" '[ "$(key slot2)" = ejecting ] && [ "$(mounts_n)" = 0 ]'
rm "$W/ctl/umount"; sleep 0.4; slot2 look
check "the umount came back: in use again" 'ready && [ "$(mounts_n)" = 1 ]'
in_use; touch "$W/ctl/flush-hangs"; bounded eject-card2
check "the flush hangs: fail write in time, never safe" '[ $TOOK -lt 12 ] && [ "$(key eject-card2)" = "fail write" ] && [ "$(key slot2)" != safe ] && free_locks'
rm "$W/ctl/flush-hangs"; sleep 0.4

# one that comes back late is not taken for the one that runs after it (the review of 6.6)
cat > "$W/late.sh" <<'EOF'
. "$CARD_LIBDIR/lib.sh"; . "$1/slot2.sh"
s2_limited 1 sleep 2; echo "first $?"
second() { sleep 3; echo x > "$W/second"; return 7; }
s2_limited 10 second; echo "second $? $(cat "$W/second")"
s2_limited 1 sleep 3; echo "third $?"
s2_limited 1 true; echo "fourth $?"
! s2_late || echo "the third is still known"
sleep 2.5
s2_late || echo "none left: $(ls "$S2_WORK" | grep -cE "^(late|rc)")"
EOF
check "a late command: never taken for another, never forgotten" '[ "$(busybox sh "$W/late.sh" "$LIBEXEC" | tr "\n" "|")" = "first 124|second 7 x|third 124|fourth 0|the third is still known|none left: 0|" ]'

### 7. one job at a time
in_use; echo stuck > "$W/ctl/umount"; "$W/bin/slot2" eject-card2 & JOB=$!
wait_for 'grep -q ^umount "$W/calls"'
slot2 mount-card2
check "another request during a job: fail busy" '[ "$(key mount-card2)" = "fail busy" ]'
slot2 eject-card2
check "the same request during a job: dropped" 'event_is FAIL "busy, request dropped" && [ "$(key eject-card2)" = running ]'
wait $JOB; rm "$W/ctl/umount"; sleep 0.3

### 8. "Install on card 2" (D14), with card2 replaced (test_card2.sh has the real one)
cat > "$W/bin/card2" <<'EOF'
#!/bin/busybox sh
if [ "$1" = check ]; then echo "check $CARD2_SEEN" >> "$W/calls"; [ ! -e "$W/ctl/check-refuses" ] || { put "fail small"; exit 1; }; exit 0; fi
. "$CARD_LIBDIR/state.sh"
put() { state_part "$CARD_PARTS" card2 "$1"; state_publish "$CARD_DIR/state" 1 "$CARD_PARTS" 1; }
echo "build $CARD2_SEEN" >> "$W/calls"
{ echo "slot2=$(sed -n 's/^slot2 //p' "$CARD_DIR/state") mounted=$(wc -l < "$W/m2")"
for u in game copy pc; do flock -sn "$CARD_DIR/use/$u" true && echo "$u free"; done; } > "$W/during"
rc=$(cat "$W/ctl/build" 2>/dev/null || echo 0)
[ ! -e "$W/ctl/build-pulls" ] || rm -rf "$W"/sys/mmcblk1*
[ "$rc" != 0 ] || { rm -rf "$W/dev/mmcblk1p1.d"; put "ok 1000"; }
[ "$rc" != 1 ] || put "fail gone"
[ "$rc" != 2 ] || put "fail verify"
exit "$rc"
EOF
sed -i 's/^if \[ "$1" = check/. "$CARD_LIBDIR\/state.sh"\nput() { state_part "$CARD_PARTS" card2 "$1"; state_publish "$CARD_DIR\/state" 1 "$CARD_PARTS" 1; }\n&/' "$W/bin/card2"
chmod +x "$W/bin/card2"
in_use; echo old > "$MNT/roms/old"; SEEN="$CIDA $SEQ"; slot2 build-card2
check "install: the card released, its users locked out, installing" '[ "$(cat "$W/during")" = "slot2=installing mounted=0" ]'
check "install: refusals before the umount; the card of the request goes along" '[ "$(grep -E "^(check|build|umount)" "$W/calls" | tr "\n" "|")" = "check $SEEN|umount $MNT|build $SEEN|" ]'
check "install: the new ROMS in use as card 2" 'ready && [ "$(key card2)" = "ok 1000" ] && [ ! -e "$MNT/roms/old" ] && [ -d "$MNT/roms" ] && free_locks'
in_use; hold game; slot2 build-card2; kill $HOLDER; wait $HOLDER 2>/dev/null
check "install with a game open: fail game, nothing done" '[ "$(key card2)" = "fail game" ] && kept && [ ! -s "$W/calls" ]'
in_use; touch "$W/ctl/check-refuses"; slot2 build-card2
check "install refused: still in use, never unmounted" '[ "$(key card2)" = "fail small" ] && kept && ! grep -q umount "$W/calls"'
in_use; echo busy > "$W/ctl/umount"; slot2 build-card2
check "install, the umount fails: fail busy, card2 never runs" '[ "$(key card2)" = "fail busy" ] && kept && ! grep -q ^build "$W/calls"'
in_use; echo 1 > "$W/ctl/build"; slot2 build-card2
check "install refused right before the write: in use again" '[ "$(key card2)" = "fail gone" ] && ready'
in_use; echo 2 > "$W/ctl/build"; slot2 build-card2; slot2 look
check "install failed in the middle: failed, not mounted" '[ "$(key card2)" = "fail verify" ] && [ "$(key slot2)" = "failed verify" ] && [ ! -s "$W/m2" ] && [ -z "$(key slot2-fs)" ]'
in_use; echo 2 > "$W/ctl/build"; touch "$W/ctl/build-pulls"; slot2 build-card2
check "taken out during the install: fail gone, absent" '[ "$(key card2)" = "fail gone" ] && [ "$(key slot2)" = absent ]'
fresh; disk 1 $CIDA other; slot2 look; slot2 build-card2
check "install on a card that was refused: allowed" 'grep -q ^build "$W/calls" && [ "$(key card2)" = "ok 1000" ]'

### 8b. "Format card 2" (D16, task 2.10): the same around card2 format
mkdir -p "$W/progress"; export PROGRESS_DIR="$W/progress"
mv "$W/bin/card2" "$W/bin/card2-install"
cat > "$W/bin/card2" <<'EOF'
#!/bin/busybox sh
case $1 in format*) ;; *) exec "$W/bin/card2-install" "$@" ;; esac
. "$CARD_LIBDIR/state.sh"
put() { state_part "$CARD_PARTS" format-card2 "$1"; state_publish "$CARD_DIR/state" 1 "$CARD_PARTS" 1; }
echo "$1 $CARD2_SEEN" >> "$W/calls"
if [ "$1" = format-check ]; then [ ! -e "$W/ctl/check-refuses" ] || { put "fail small"; exit 1; }; exit 0; fi
{ echo "slot2=$(sed -n 's/^slot2 //p' "$CARD_DIR/state") key=$(sed -n 's/^format-card2 //p' "$CARD_DIR/state") mounted=$(wc -l < "$W/m2")"
for u in game copy pc; do flock -sn "$CARD_DIR/use/$u" true && echo "$u free"; done; } > "$W/during"
rc=$(cat "$W/ctl/build" 2>/dev/null || echo 0)
[ ! -e "$W/ctl/build-pulls" ] || rm -rf "$W"/sys/mmcblk1*
[ "$rc" != 0 ] || { rm -rf "$W/dev/mmcblk1p1.d"; cp "$W/img/exfat" "$W/dev/mmcblk1p1"; cp "$W/img/mbr" "$W/dev/mmcblk1"; }
[ "$rc" != 1 ] || put "fail gone"
[ "$rc" != 2 ] || put "fail verify"
exit "$rc"
EOF
chmod +x "$W/bin/card2"
fkey() { key format-card2; }
in_use; echo old > "$MNT/roms/old"; OLDID=$(key slot2-id); SEEN="$CIDA $SEQ"; slot2 format-card2
check "format: the card released, its users locked out" '[ "$(cat "$W/during")" = "slot2=formatting 1 3 key=running mounted=0" ]'
check "format: refusals before the umount; the card of the request goes along" '[ "$(grep -E "^(format|umount)" "$W/calls" | tr "\n" "|")" = "format-check $SEEN|umount $MNT|format $SEEN|" ]'
check "format: empty, in use, with the folders and a new identity" 'ready && [ "$(fkey)" = "ok $((64000 * 512))" ] && [ ! -e "$MNT/roms/old" ] && [ "$(ls -A "$MNT" | tr "\n" " ")" = ".lume-card bios roms saves states " ] && [ "$(key slot2-id | cut -d" " -f1)" != "${OLDID% *}" ] && free_locks'
check "format: the last step of the long task is of slot2, and it ends" 'grep -qx state=done "$W/progress/format2" && grep -qx step=3 "$W/progress/format2" && grep -qx text=ld_f3 "$W/progress/format2"'
check "format: no word of an install" '[ -z "$(key card2)" ]'
for u in game copy pc; do
	in_use; B=$(sums); hold $u; slot2 format-card2; kill $HOLDER; wait $HOLDER 2>/dev/null
	check "format with card 2 in use by $u: fail $u, nothing done" '[ "$(fkey)" = "fail $u" ] && kept && [ ! -s "$W/calls" ] && [ "$(sums)" = "$B" ]'
done
in_use; touch "$W/ctl/check-refuses"; slot2 format-card2
check "format refused: still in use, never unmounted" '[ "$(fkey)" = "fail small" ] && kept && ! grep -q umount "$W/calls"'
in_use; echo busy > "$W/ctl/umount"; slot2 format-card2
check "format, the umount fails: fail busy, never formatted" '[ "$(fkey)" = "fail busy" ] && kept && ! grep -q "^format " "$W/calls"'
in_use; echo 1 > "$W/ctl/build"; slot2 format-card2
check "format refused right before the write: in use again" '[ "$(fkey)" = "fail gone" ] && ready'
in_use; echo 2 > "$W/ctl/build"; slot2 format-card2; slot2 look
check "format failed in the middle: failed, not mounted" '[ "$(fkey)" = "fail verify" ] && [ "$(key slot2)" = "failed verify" ] && [ ! -s "$W/m2" ]'
rm "$W/ctl/build"; slot2 format-card2
check "format again after a failure: ready" 'ready && [ "$(fkey | cut -d" " -f1)" = ok ]'
in_use; echo 2 > "$W/ctl/build"; touch "$W/ctl/build-pulls"; slot2 format-card2
check "taken out during the format: fail gone, absent" '[ "$(fkey)" = "fail gone" ] && [ "$(key slot2)" = absent ]'
in_use; touch "$W/ctl/no-rw"; slot2 format-card2
check "format done and the card does not take the mount: said, and the long task ends" '[ "$(fkey)" = "fail readonly" ] && [ "$(key slot2)" = "refused readonly" ] && grep -qx state=fail "$W/progress/format2"'
for img in other unfinished; do
	fresh; disk 1 $CIDA $img exfat; [ $img = unfinished ] || disk 1 $CIDA other other; slot2 look; W1=$(key slot2); slot2 format-card2
	check "format a card that was not read ($img): ready" '[ "$W1" = "refused badfs" ] && ready && [ "$(fkey | cut -d" " -f1)" = ok ]'
done
in_use; slot2 eject-card2; slot2 format-card2
check "format a card that was released: ready, no more safe" 'ready && [ ! -e "$WORK/safe" ]'
in_use; slot2 build-card2; W1=$(key card2); slot2 format-card2
check "format after an install: the result of the install goes" '[ "$W1" = "ok 1000" ] && [ "$(fkey | cut -d" " -f1)" = ok ] && [ -z "$(key card2)" ]'
slot2 build-card2
check "install after a format: the result of the format goes" '[ "$(key card2)" = "ok 1000" ] && [ -z "$(fkey)" ]'
in_use; slot2 build-card2; hold game; slot2 format-card2; kill $HOLDER; wait $HOLDER 2>/dev/null
check "format refused after an install: the card did not change, its result stays" '[ "$(fkey)" = "fail game" ] && [ "$(key card2)" = "ok 1000" ]'
fresh; slot2 look; echo "exit 1" > "$W/ctl/x"; touch "$W/ctl/check-refuses"; slot2 format-card2
check "format without a card: the slot stays absent" '[ "$(key slot2)" = absent ]'

### 9. the console ends
in_use; slot2 stop
check "stop: unmounted and flushed, safe" '[ "$(key slot2)" = safe ] && [ ! -s "$W/m2" ] && ! grep -q "umount -l" "$W/calls"'
in_use; echo busy > "$W/ctl/umount"; slot2 stop
check "stop, the umount fails: left read-only" 'grep -q " ro," "$W/m2" && [ "$(key slot2)" = "refused busy" ] && event_is OK "left read-only at the end"'
in_use; echo hang > "$W/ctl/umount"; slot2 stop; RC=$?
check "stop, the umount hangs: 124, for an end with no sync of everything" '[ $RC = 124 ]'
rm "$W/ctl/umount"; sleep 0.4; slot2 stop; RC=$?
check "stop once it came back: 0" '[ $RC = 0 ]'
# a job whose command is within its time is no card that hangs
in_use; touch "$W/ctl/sync-hangs"; T_SYNC=60 "$W/bin/slot2" eject-card2 & JOB=$!
wait_for 'grep -q ^sync "$W/calls"'; slot2 stop; RC=$?
check "stop during an eject that only takes long: 75, never 124" '[ $RC = 75 ]'
rm "$W/ctl/sync-hangs"; wait $JOB
# the console ends with much to write on a slow card: past the limit, but the disk moves
moving() { local n=0; while [ $n -lt "$1" ]; do n=$((n + 1)); echo "1 0 8 0 $n 0 $((n * 8)) 0 1 5 5" > "$W/sys/mmcblk1/stat"; sleep 0.2; done; }
in_use; touch "$W/ctl/sync-hangs"; ( moving 25; rm "$W/ctl/sync-hangs" ) & MOVER=$!
T0=$(date +%s); T_END=1 T_STILL=1 slot2 stop; RC=$?
check "stop, a slow card that still writes: waited for, unmounted, no 124" '[ $RC = 0 ] && [ $(($(date +%s) - T0)) -ge 4 ] && [ "$(key slot2)" = safe ]'
wait $MOVER
in_use; touch "$W/ctl/sync-hangs"; ( moving 10 ) & MOVER=$!
T0=$(date +%s); T_END=1 T_STILL=1 slot2 stop; RC=$?
check "stop, a card that stops writing: 124 soon after" '[ $RC = 124 ] && [ $(($(date +%s) - T0)) -le 6 ]'
rm "$W/ctl/sync-hangs"; wait $MOVER
# lume-sleep asks while the stop of the session still runs
in_use; touch "$W/ctl/sync-hangs"; ( T_END=3 slot2 stop ) & JOB=$!
wait_for 'grep -q ^sync "$W/calls"'; T0=$(date +%s); slot2 stop; RC=$?
check "a second stop waits for the first and says that the card hangs" '[ $RC = 124 ] && [ $(($(date +%s) - T0)) -ge 1 ]'
rm "$W/ctl/sync-hangs"; wait $JOB
# the service started again while a job runs: its pid is the one published
in_use; echo stuck > "$W/ctl/umount"; "$W/bin/slot2" eject-card2 & JOB=$!
wait_for 'grep -q ^umount "$W/calls"'
sed "s/^pid .*/pid $$/" "$S" > "$S.new"; mv "$S.new" "$S"
wait $JOB; rm "$W/ctl/umount"; sleep 0.3
check "a job that outlives its service publishes the pid of the new one" '[ "$(key eject-card2)" = "fail write" ] && [ "$(key pid)" = $$ ]'
fresh; slot2 stop
check "stop without a card 2: nothing" '[ ! -s "$W/calls" ] && [ ! -e "$S" ]'

### 9b. the check of a card in use: one that fails tells nobody by itself (step 12 of task 6.8)
cat > "$W/bin/dd" <<'EOF'
#!/bin/busybox sh
# ctl/dd: what the card does to the check; `once` is a failure of a moment
echo "dd $*" >> "$W/calls"
how=$(cat "$W/ctl/dd" 2>/dev/null)
case "$how $*" in
once*) rm "$W/ctl/dd"; echo "dd: I/O error" >&2; exit 1 ;;
wonce*conv=fsync*) rm "$W/ctl/dd"; echo "dd: I/O error" >&2; exit 1 ;;
read*iflag=direct*) echo "dd: I/O error" >&2; exit 1 ;;
write*conv=fsync*) echo "dd: I/O error" >&2; exit 1 ;;
full*conv=fsync*) echo "dd: error writing: No space left on device" >&2; exit 1 ;;
hang*) while [ -e "$W/ctl/dd" ]; do sleep 0.05; done ;;
other*conv=fsync*) busybox dd "$@"; exec busybox dd if=/dev/zero of="${2#of=}" bs=4096 count=1 ;;
esac
exec busybox dd "$@"
EOF
chmod +x "$W/bin/dd"; export DD="$W/bin/dd" T_CHECK=2 T_AGAIN=1
PROBE=$MNT/system/lume/card-check.tmp
dds() { grep -c '^dd ' "$W/calls"; }
let_go() { [ "$(key slot2)" = "refused read" ] && [ ! -s "$W/m2" ] && [ -z "$(key check-card2)" ] && free_locks; }
in_use; echo save > "$MNT/saves/a"; I0=$(stat -c %i "$S"); slot2 check-card2
check "check: a good card: written and read back past the caches, nothing left" 'kept && [ "$(dds)" = 3 ] && grep -q "^dd .*conv=fsync" "$W/calls" && [ ! -e "$PROBE" ] && [ "$(cat "$MNT/saves/a")" = save ]'
check "check: a good card: the state is not written, so nobody takes it for an answer" '[ "$(stat -c %i "$S")" = "$I0" ]'
for how in read write other; do
	in_use; echo $how > "$W/ctl/dd"; slot2 check-card2
	check "check: the card fails ($how) twice: refused read, let go" 'let_go && event_is FAIL "check: .*, twice$"'
done
fresh; slot2 look; slot2 check-card2
check "check: an empty slot: nothing" '[ "$(key slot2)" = absent ] && [ ! -s "$W/calls" ]'
fresh; disk 1 $CIDA other; slot2 look; B=$(sums); : > "$W/calls"; slot2 check-card2
check "check: a refused card is not touched" '[ "$(sums)" = "$B" ] && [ ! -s "$W/calls" ]'
# with a game open
in_use; hold game; echo once > "$W/ctl/dd"; slot2 check-card2
check "check: a failure of a moment with a game open: the card stays, the game too" 'kept && [ -z "$(key check-card2)" ] && event_is OK "check: the card answers again"'
echo read > "$W/ctl/dd"; "$W/bin/slot2" check-card2 & JOB=$!
wait_for '[ "$(key check-card2)" = "fail read" ]'
check "check: after the first failure: still ready, and the panel is told" ready
wait $JOB; kill $HOLDER; wait $HOLDER 2>/dev/null
check "check: the second failure lets it go" let_go
# a sync of savesync failed (its word in `unsaved`)
lose() { echo "$1 $(cat "$WORK/id")" > "$WORK/unsaved"; }
unsaved() { key slot2-unsaved | grep -qE "^[0-9]+ $1$" && [ ! -e "$WORK/unsaved" ]; }
in_use; hold game; lose io; slot2 check-card2; U=$(key slot2-unsaved)
check "check: a save was lost on a card that answers: told, and the game stays" 'kept && unsaved io && event_is FAIL "a save or a state did not reach the card .io., and the card answers$"'
slot2 check-card2
check "check: told once: the next check says nothing new" 'kept && [ "$(key slot2-unsaved)" = "$U" ]'
sleep 0.1; lose full; echo once > "$W/ctl/dd"; slot2 check-card2
check "check: another failure, and a check that passes the second time: told again" 'kept && unsaved full && [ "$(key slot2-unsaved)" != "$U" ]'
kill $HOLDER; wait $HOLDER 2>/dev/null
lose io; echo read > "$W/ctl/dd"; slot2 check-card2
check "check: a save was lost and the card fails: the card is what is told" 'let_go && [ -z "$(key slot2-unsaved)" ]'
in_use
check "check: nothing of it is left for the next card" '[ -z "$(key slot2-unsaved)" ] && [ ! -e "$WORK/unsaved" ]'
echo "io 0123456789abcdef 7" > "$WORK/unsaved"; slot2 check-card2
check "check: a save of another card, told too late: nothing" 'kept && [ -z "$(key slot2-unsaved)" ]'
slot2 eject-card2
check "removal: a save of another card does not hold this one" '[ "$(key slot2)" = safe ]'
in_use; echo wonce > "$W/ctl/dd"; slot2 check-card2
check "check: a write that fails once may have been one of a save: told" 'kept && unsaved io && event_is OK "check: the card answers again"'
# never `safe` with a lost write the player does not know of
in_use; echo "I/O error" > "$W/ctl/lost"; slot2 eject-card2
check "removal: the last write is lost: fail write, in use, told to save again" '[ "$(key eject-card2)" = "fail write" ] && kept && unsaved io && ! grep -q "^umount" "$W/calls"'
slot2 eject-card2
check "removal: asked again, once told: safe" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ]'
in_use; lose full; slot2 eject-card2
check "removal: a loss that savesync found and nobody told: fail write, told" '[ "$(key eject-card2)" = "fail write" ] && kept && unsaved full'
in_use; echo "I/O error" > "$W/ctl/lost"; echo read > "$W/ctl/dd"; slot2 eject-card2
check "removal: a write is lost and the card fails: refused read, never safe" '[ "$(key eject-card2)" = "fail write" ] && let_go'
in_use; exec 6> "$W/run/savesync.card2-$(tr " " - < "$WORK/id")"; flock -xn 6; "$W/bin/slot2" eject-card2 6>&- & JOB=$!
wait_for 'grep -q ^sync "$W/calls"'; sleep 0.3; lose io; exec 6>&-; wait $JOB
check "removal: savesync has the answer and keeps it a moment later: waited for" '[ "$(key eject-card2)" = "fail write" ] && kept && unsaved io'
in_use; echo "I/O error" > "$W/ctl/lost"; touch "$W/ctl/sync-hangs"; slot2 eject-card2
rm "$W/ctl/sync-hangs"; wait_for '[ -e "$WORK/unsaved" ]'; sleep 0.3
check "removal: the sync fails after its time: the answer is kept" '[ "$(key eject-card2)" = "fail write" ] && kept && [ "$(cat "$WORK/unsaved")" = "io $(cat "$WORK/id")" ]'
slot2 eject-card2
check "removal: asked again before anybody was told: fail write, told" '[ "$(key eject-card2)" = "fail write" ] && kept && unsaved io'
slot2 eject-card2
check "removal: and then safe" '[ "$(key slot2)" = safe ]'
in_use; lose io; slot2 look
check "a look with a loss that nobody told: told" 'kept && unsaved io'
in_use; echo 1 > "$W/ctl/dev-lost"; slot2 eject-card2
check "removal: the device lost a write: fail write, told" '[ "$(key eject-card2)" = "fail write" ] && kept && unsaved io && ! grep -q "^umount" "$W/calls"'
slot2 eject-card2
check "removal: the device tells it once: safe the second time" '[ "$(key slot2)" = safe ]'
in_use; ID=$(key slot2-id); echo 2 > "$W/ctl/dev-lost"; slot2 eject-card2
check "removal: the umount loses a write: fail write, mounted again, told" '[ "$(key eject-card2)" = "fail write" ] && ready && [ "$(key slot2-id)" = "${ID% *} $((${ID#* } + 1))" ] && unsaved io'
slot2 eject-card2
check "removal: once told: safe" '[ "$(key slot2)" = safe ]'
in_use; lose io; echo "I/O error" > "$W/ctl/lost"; echo 1 > "$W/ctl/dev-lost"; slot2 check-card2; U=$(key slot2-unsaved)
check "check: one loss that the kernel tells in three places: told once" 'kept && unsaved io'
slot2 eject-card2
check "removal: and nothing of it is left to refuse it" '[ "$(key slot2)" = safe ]'
in_use; echo 2 > "$W/ctl/dev-lost"; slot2 stop; RC=$?
check "stop: the umount loses a write: said, and no failure to unmount" '[ $RC = 0 ] && [ "$(key slot2)" = safe ] && event_is FAIL "a save or a state did not reach the card (io)$" && ! event_is FAIL "not unmounted"'
in_use; echo "I/O error" > "$W/ctl/lost"; slot2 build-card2
check "install: a write was lost: fail write, nothing installed, told" '[ "$(key card2)" = "fail write" ] && kept && unsaved io && ! grep -q "^build" "$W/calls"'
in_use; echo "I/O error" > "$W/ctl/lost"; slot2 stop; RC=$?
check "stop: a write was lost: said, and unmounted all the same" '[ $RC = 0 ] && [ "$(key slot2)" = safe ] && event_is FAIL "a save or a state did not reach the card (io)$" && [ ! -e "$WORK/unsaved" ]'
# full, or with something of somebody else in the way: no failure
in_use; echo full > "$W/ctl/dd"; slot2 check-card2
check "check: a card that fills up meanwhile is not a bad one" 'kept && [ ! -e "$PROBE" ]'
in_use; echo 100 > "$W/ctl/free"; slot2 check-card2
check "check: a full card is only read" 'kept && [ "$(dds)" = 1 ] && [ ! -e "$MNT/system" ]'
in_use; echo 100 > "$W/ctl/free"; echo read > "$W/ctl/dd"; slot2 check-card2
check "check: a full card that cannot be read is a bad one" let_go
in_use; mkdir -p "${PROBE%/*}"; echo "of the player" > "$PROBE"; slot2 check-card2
check "check: a file that is not ours is never written over nor removed" 'kept && [ "$(cat "$PROBE")" = "of the player" ]'
in_use; mkdir -p "$PROBE/x"; slot2 check-card2
check "check: nor a folder" 'kept && [ -d "$PROBE/x" ]'
in_use; echo x > "$MNT/system"; slot2 check-card2
check "check: a file in the place of the folder is no failure" 'kept && [ "$(cat "$MNT/system")" = x ]'
for cut in 'printf "lume card check 1 2\n" | busybox dd bs=4096 conv=sync' 'busybox dd if=/dev/zero bs=4096 count=1' ':'; do
	in_use; mkdir -p "${PROBE%/*}"; eval "$cut" > "$PROBE" 2>/dev/null; slot2 check-card2
	check "check: what a cut one left is removed ($(echo "$cut" | cut -c1-24))" 'kept && [ "$(dds)" -ge 3 ] && [ ! -e "$PROBE" ]'
done
# a card that hangs
in_use; echo hang > "$W/ctl/dd"; bounded check-card2
check "check: a card that hangs: let go in its time" '[ $TOOK -le 14 ] && let_go'
N=$(dds); slot2 check-card2
check "check: never a second one while one hangs" '[ "$(dds)" = "$N" ]'
bounded eject-card2
check "check: a removal does not wait for one that hangs" '[ $TOOK -le 2 ] && [ -n "$(key eject-card2)" ] && [ "$(key eject-card2)" != running ]'
( exec 9>> "$WORK/lock"; flock -x 9; exec "$W/bin/slot2" sleep ); RC=$?
check "check: one that hangs: the sleep is told not to sync everything" '[ $RC = 1 ]'
bounded stop; slot2 stop; RC=$?
check "check: the end of the console does not wait for one that hangs" '[ $TOOK -le 2 ] && [ $RC = 124 ]'
rm "$W/ctl/dd"; sleep 0.4
# a big copy: slow, and no failure
in_use; echo hang > "$W/ctl/dd"; ( moving 20; rm "$W/ctl/dd" ) & MOVER=$!
slot2 check-card2; wait $MOVER
check "check: slow while the card moves data: not a failure" 'kept && ! event_is FAIL "check"'
# at the same time as something else
in_use; echo hang > "$W/ctl/dd"; "$W/bin/slot2" check-card2 & JOB=$!
wait_for '[ "$(dds)" = 1 ]'
check "check: a game may open meanwhile" 'ready && flock -sn "$W/run/card/use/game" true'
check "check: the console waits for it before it sleeps" '! flock -n "$WORK/lock" true'
"$W/bin/slot2" eject-card2 & EJ=$!
sleep 0.5; rm "$W/ctl/dd"; wait $JOB; wait $EJ
check "check: a removal asked meanwhile is done after it" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ]'
in_use; echo hang > "$W/ctl/dd"; "$W/bin/slot2" check-card2 & JOB=$!
wait_for '[ "$(dds)" = 1 ]'; pull; rm "$W/ctl/dd"; wait $JOB
check "check: taken out meanwhile: gone, not a card that failed" '[ "$(key slot2)" = gone ] && [ ! -s "$W/m2" ] && event_is FAIL "it left while in use"'

### 10. the service, with the real handler
fresh
cat > "$W/bin/card-event" <<EOF
#!/bin/busybox sh
echo "handler \$*" >> "$W/handler"
exec busybox sh "$LIBEXEC/card-event" "\$@"
EOF
chmod +x "$W/bin/card-event"
EV="busybox sh $LIBEXEC/card-event"
rm -rf "$W/run/card"; : > "$W/handler"
$EV wake
check "an event of udev before the service: nothing" '[ ! -e "$W/run/card" ]'
CARD_GROUP=root CARD_HANDLER="$W/bin/card-event" TICK=1 busybox sh "$LIBEXEC/card" > /dev/null 2>&1 & SVC=$!
wait_for '[ "$(key slot2)" = absent ]'
check "service: one look at the start" '[ "$(key pid)" = $SVC ] && [ "$(key slot2)" = absent ]'
check "service: the lock files, for the group game only" '[ "$(stat -c "%a %s" "$W/run/card/use/game" "$W/run/card/use/copy" "$W/run/card/use/pc" | sort -u)" = "660 0" ] && [ "$(stat -c %a "$W/run/card/use")" = 750 ]'
sleep 0.5; N=$(wc -l < "$W/handler"); sleep 2.5
check "one card in the console: the service only waits, no timer" '[ "$(wc -l < "$W/handler")" = "$N" ] && [ "$(sed -n "s/^State:[[:space:]]*\(.\).*/\1/p" /proc/$SVC/status)" = S ] && [ ! -s "$W/calls" ]'
card_a
for n in 1 2 3 4 5 6 7 8; do $EV wake; done
wait_for ready
check "service: many events, one mount" 'ready && sleep 0.5 && [ "$(mounts_n)" = 1 ]'
sleep 0.5; N=$(wc -l < "$W/handler"); sleep 2.5
check "service: a healthy card in use starts no process" '[ "$(wc -l < "$W/handler")" = "$N" ]'
sed -i 's/ rw,/ ro,/' "$W/m2" "$W/mounts"
wait_for '[ "$(key slot2)" = "refused read" ]'
check "service: read-only by an error, seen without an event" '[ "$(key slot2)" = "refused read" ]'
echo mount-card2 > "$W/run/card/cmd"; wait_for '[ "$(key mount-card2)" = ok ]'
check "service: mount-card2 by the FIFO" ready
echo read > "$W/ctl/dd"; echo check-card2 > "$W/run/card/cmd"; wait_for '[ "$(key slot2)" = "refused read" ]'
check "service: check-card2 by the FIFO: a card that fails leaves ready" '[ "$(key slot2)" = "refused read" ]'
rm "$W/ctl/dd"; echo mount-card2 > "$W/run/card/cmd"; wait_for ready
echo hang > "$W/ctl/umount"; echo eject-card2 > "$W/run/card/cmd"; wait_for '[ "$(key eject-card2)" = "fail write" ]'
check "service: the state while an umount hangs" '[ "$(key slot2)" = ejecting ]'
rm "$W/ctl/umount"; wait_for ready
check "service: it goes on by itself when the umount comes back" ready
echo eject-card2 > "$W/run/card/cmd"; wait_for '[ "$(key slot2)" = safe ]'
check "service: eject-card2 by the FIFO" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ]'
echo format-card2 > "$W/run/card/cmd"; wait_for '[ "$(key format-card2 | cut -d" " -f1)" = ok ]'
check "service: format-card2 by the FIFO" 'ready && [ "$(key format-card2)" = "ok $((64000 * 512))" ]'; slot2 eject-card2
kill $SVC; wait $SVC 2>/dev/null

# the service starts again with the card still mounted, a game holding it
slot2 mount-card2; ( cd "$MNT" && exec sleep 60 ) & LEFT=$!
rm -rf "$W/run/card-work" "$S" "$WORK/id"; slot2 look
check "a start with an unknown card held from before: refused busy" '[ "$(key slot2)" = "refused busy" ] && [ -s "$W/m2" ]'
kill $LEFT; wait $LEFT 2>/dev/null; slot2 look
check "and used again when it is free" ready
# the same card, known: adopted, the game goes on
ID=$(key slot2-id); : > "$W/calls"; hold game
rm -rf "$W/run/card-work" "$S"; slot2 look
check "a start with the card in use: adopted, the same slot2-id, never unmounted" 'ready && [ "$(key slot2-id)" = "$ID" ] && [ "$(key slot2-fs)" = exfat ] && [ "$(key slot2-size)" = $((64000 * 512)) ] && [ ! -s "$W/calls" ] && grep -qx "count ${ID#* }" "$MNT/.lume-card"'
slot2 stop
check "stop with a game that does not end: slot2 stays ready, nothing unmounted, written" '[ "$(cat "$W/calls")" = "sync $MNT" ] && ready && event_is FAIL "not unmounted at the end: a game"'
check "stop with a game and nothing lost: no word of a lost save" '! event_is FAIL "a save or a state" && [ ! -e "$WORK/unsaved" ]'
kill $HOLDER; wait $HOLDER 2>/dev/null
sed -i 's/ rw,/ ro,/' "$W/m2" "$W/mounts"; rm -rf "$W/run/card-work" "$S"; slot2 look
check "a start with the card read-only: not adopted, mounted anew" 'ready && [ "$(key slot2-id)" != "$ID" ]'

### the service restarts with a game of card 2 open (lume-run ends it at any slot2 but `ready`, and
### at another slot2-id): every slot2 that is published goes to $W/published
mkdir "$W/lib2"; ln -s "$CARD_LIBDIR/lib.sh" "$CARD_LIBDIR/logs.sh" "$W/lib2/"
{ sed 's/^state_publish()/real_publish()/' "$CARD_LIBDIR/state.sh"
echo 'state_publish() { real_publish "$@" || return; sed -n "s/^slot2 //p;s/^slot2-id /id /p" "$1" >> "$W/published"; }'; } > "$W/lib2/state.sh"
sed "s|/usr/libexec/lume/slot2|$W/bin/slot2|; s|/run/lume|$W/run|g" aports/lume-saves/files/etc/init.d/lume-card > "$W/init"
yesno() { [ "$1" = YES ]; }
stop_service() { kill $SVC; wait $SVC 2>/dev/null; ( RC_GOINGDOWN=${1:-}; . "$W/init"; stop_post ); }
start_service() { CARD_LIBDIR=$W/lib2 CARD_GROUP=root CARD_HANDLER="$W/bin/card-event" TICK=1 busybox sh "$LIBEXEC/card" > /dev/null 2>&1 & SVC=$!; }
inodes() { stat -c %i "$W/run/card/use/game" "$W/run/card/use/copy" "$W/run/card/use/pc" | tr "\n" " "; }
fresh; card_a; start_service; wait_for ready; sleep 0.5
ID=$(key slot2-id); INODES=$(inodes); hold game; : > "$W/calls"; : > "$W/published"
stop_service
check "the service stops alone: card 2 stays mounted, no slot2 written" '[ ! -s "$W/calls" ] && [ -s "$W/m2" ] && [ ! -s "$W/published" ] && [ ! -e "$S" ]'
start_service; wait_for ready; sleep 1.5
check "restart: adopted, ready is the only slot2 ever published" 'ready && [ ! -s "$W/calls" ] && [ "$(grep -v "^id " "$W/published" | sort -u)" = ready ]'
check "restart: the slot2-id of the card, not one more" '[ "$(sed -n "s/^id //p" "$W/published" | sort -u)" = "$ID" ] && grep -qx "count ${ID#* }" "$MNT/.lume-card"'
check "restart: the same lock files" '[ "$(inodes)" = "$INODES" ]'
slot2 eject-card2
check "restart: the lock of the game still counts" '[ "$(key eject-card2)" = "fail game" ] && ready'
stop_service; pull; start_service; wait_for '[ "$(key slot2)" = gone ]'
check "restart: the card left meanwhile: gone, unmounted" '[ "$(key slot2)" = gone ] && wait_for "[ ! -s $W/m2 ]"'
kill $HOLDER; wait $HOLDER 2>/dev/null
card_a; $EV wake; wait_for ready; sleep 0.5
stop_service; echo "version 1" > "$MNT/.lume-card"; start_service; wait_for ready
check "restart: another identity on the card: not adopted, mounted anew" 'ready && [ "$(mounts_n)" -ge 2 ] && [ "$(key slot2-id | cut -d" " -f2)" = 1 ]'
sleep 0.5; : > "$W/calls"; stop_service YES
check "the console ends: the service unmounts card 2" 'grep -q "^umount $MNT$" "$W/calls" && [ ! -s "$W/m2" ]'

### a card the player was told to take out is not mounted again by a service that starts
fresh; card_a; start_service; wait_for ready; sleep 0.5; ID=$(key slot2-id)
echo eject-card2 > "$W/run/card/cmd"; wait_for '[ "$(key slot2)" = safe ]'; sleep 0.5
stop_service; : > "$W/calls"; : > "$W/published"; B=$(sums)
start_service; wait_for '[ "$(key slot2)" = safe ]'; sleep 1.5
check "restart after a removal: still safe, the only slot2 ever published" '[ "$(sort -u "$W/published")" = safe ]'
check "restart after a removal: never mounted, nothing written" '[ ! -s "$W/calls" ] && [ ! -s "$W/m2" ] && [ "$(sums)" = "$B" ]'
check "restart after a removal: its format and size" '[ "$(key slot2-fs)" = exfat ] && [ "$(key slot2-size)" = $((64000 * 512)) ]'
$EV wake; sleep 1
check "restart after a removal: an event of udev does not mount it" '[ "$(key slot2)" = safe ] && [ ! -s "$W/calls" ]'
echo mount-card2 > "$W/run/card/cmd"; wait_for ready
check "restart after a removal: used again when asked" 'ready && [ "$(key slot2-id)" = "${ID% *} 2" ] && [ ! -e "$WORK/safe" ]'
sleep 0.5; stop_service; start_service; wait_for ready
check "used again, then a restart: in use" 'ready && [ "$(key slot2-id)" = "${ID% *} 2" ]'
sleep 0.5; slot2 eject-card2; stop_service; pull; card_a; start_service; wait_for ready
check "taken out and put back with the service stopped: another insertion, used" ready
sleep 0.5; slot2 eject-card2; pull; $EV wake; wait_for '[ "$(key slot2)" = absent ]'; sleep 0.3
check "taken out: the mark goes" '[ ! -e "$WORK/safe" ]'
stop_service
fresh; card_a; slot2 look; slot2 eject-card2; : > "$W/calls"
echo ejecting > "$W/run/card-work/slot2"; sed -i "s/^slot2 .*/slot2 ejecting/" "$S"; slot2 look
check "a removal cut between the mark and the answer: safe, not mounted" '[ "$(key slot2)" = safe ] && [ ! -s "$W/calls" ] && [ ! -s "$W/m2" ]'

### 12. the index of card 2 (task 2.3) and savesync (2.4)
cat > "$W/bin/index" <<'EOF'
#!/bin/busybox sh
echo "index $1 $(sed -n 's/^slot2 //p' "$W/run/card/state")" >> "$W/calls"
[ "$1" != scan ] || { sleep 20 & echo $! >> "$W/scans"; }
[ ! -e "$W/ctl/scan-stays" ]
EOF
chmod +x "$W/bin/index"; : > "$W/scans"
fresh; card_a; slot2 look
check "index: a scan once the card is ready" '[ "$(tail -n 1 "$W/calls")" = "index scan ready" ]'
check "index: the scan left running holds no lock" 'kill -0 $(tail -n 1 "$W/scans") && free_locks'
steps() { grep -E "^(index|sync|umount|build)" "$W/calls" | tr "\n" "|"; }
: > "$W/calls"; slot2 eject-card2
check "index: removal: ejecting, the scan stopped, sync, umount" '[ "$(steps)" = "index stop ejecting|sync $MNT|umount $MNT|" ] && [ "$(key slot2)" = safe ]'
in_use; pull; slot2 look
check "index: taken out: gone first, then the scan stopped" '[ "$(steps)" = "index stop gone|umount -l $MNT|" ]'
in_use; slot2 build-card2
check "index: install: stopped before the umount, a scan of the new ROMS" '[ "$(steps)" = "index stop installing|sync $MNT|umount $MNT|build $CIDA $SEQ|sync $MNT|index scan ready|" ]'
in_use; slot2 stop
check "index: the console ends: stopped before the umount" '[ "$(steps)" = "index stop ejecting|sync $MNT|umount $MNT|" ]'
in_use; touch "$W/ctl/scan-stays"; echo busy > "$W/ctl/umount"; slot2 eject-card2
check "index: a scan that stays: the umount decides, fail busy, ready, scanned again" '[ "$(key eject-card2)" = "fail busy" ] && kept && [ "$(tail -n 1 "$W/calls")" = "index scan ready" ]'
in_use; hold game; slot2 eject-card2
check "index: refused by a lock: slot2 never left ready, no stop" '[ "$(key eject-card2)" = "fail game" ] && [ ! -s "$W/calls" ] && kept'
kill $HOLDER; wait $HOLDER 2>/dev/null
# savesync: a folder of the card open until slot2 is no longer ready, and 0.25 s more
in_use; ( cd "$MNT/saves"; while ready; do sleep 0.05; done; sleep 0.25 ) & LEFT=$!
sleep 0.2; slot2 eject-card2; wait $LEFT
check "savesync lets go a moment later: safe" '[ "$(key slot2)" = safe ] && [ "$(key eject-card2)" = ok ]'
for n in $(cat "$W/scans"); do kill $n 2>/dev/null; done

### 13. the console sleeps (D12, task 2.5): lume-sleep has the lock on fd 9 around both jobs
cat > "$W/bin/cardid" <<'EOF'
#!/bin/busybox sh
# what is on the card, as lume-cardid tells it; none for a card that is not there
echo "cardid $*" >> "$W/calls"
[ "$1" != --shutdown ] || exit 0
while [ -e "$W/ctl/print-hangs" ]; do sleep 0.1; done
[ -e "$2" ] && [ ! -e "$W/ctl/print-fails" ] || exit 1
echo "fs=exfat tree=$(find "$2.d" -type f -exec sha256sum {} + | sort | sha256sum | cut -c1-16)"
EOF
chmod +x "$W/bin/cardid"
export CARDID="$W/bin/cardid" INDEX_CARD2_PID="$W/scan.pid" T_SLEEP=1 T_WAKE=3
lock_free() { flock -xn "$WORK/lock" true; }
down() { exec 9>> "$WORK/lock"; flock -xn 9; slot2 sleep; RC=$?; }
up() { slot2 wake "${1:-slept}"; exec 9>&-; }
nap() { STATE=$(stat -c %i "$S") ID=$(key slot2-id); : > "$W/calls"; down; }
untouched() { ready && [ "$(stat -c %i "$S")" = "$STATE" ] && [ "$(key slot2-id)" = "$ID" ] && lock_free; }
is_rw() { grep -q " rw," "$W/m2"; }
quiet_calls() { grep -vE "^(index|blockdev|state)" "$W/calls" | tr "\n" "|"; }

in_use; slot2 sleep 9>&-
check "sleep: refused without the lock" '[ $? != 0 ] && [ ! -s "$W/calls" ] && is_rw'
in_use; echo "I/O error" > "$W/ctl/lost"; mkfifo "$W/run/card/cmd"; exec 7<> "$W/run/card/cmd"; nap; up
ASKED=; read -r -t 2 ASKED <&7; exec 7>&-; rm "$W/run/card/cmd"
check "sleep: a write is lost as it goes to sleep: kept, and the check is asked for at the wake" '[ $RC = 0 ] && untouched && [ "$ASKED" = check-card2 ] && [ "$(cat "$WORK/unsaved")" = "io $ID" ]'
in_use; echo "I/O error" > "$W/ctl/lost"; touch "$W/ctl/sync-hangs"; nap; rm "$W/ctl/sync-hangs"; wait_for '[ -e "$WORK/unsaved" ]'; up
wait_for ready; wait_for lock_free
check "sleep: the sync fails after its time: told once the card is back" 'ready && unsaved io'
in_use; hold game; nap
check "sleep: written, read-only, fingerprint, in this order" '[ $RC = 0 ] && [ "$(quiet_calls)" = "sync $MNT|mount -o remount,ro $MNT|cardid --card2 $W/dev/mmcblk1p1|" ] && ! is_rw'
"$W/bin/slot2" look 9>&- & LOOK=$!   # not the function: this shell would keep a copy of fd 9
sleep 0.5
check "sleep: a look of the service waits for the wake" 'kill -0 $LOOK && ready && [ "$(stat -c %i "$S")" = "$STATE" ]'
up; wait $LOOK
check "same card: writable again, nothing published, the game goes on" 'untouched && is_rw && kill -0 $HOLDER && [ ! -e "$WORK/asleep" ] && ! grep -q umount "$W/calls"'
nap; up awake
check "the kernel refused: undone, nothing compared, nothing published" 'untouched && is_rw && [ "$(grep -c ^cardid "$W/calls")" = 1 ]'
slot2 eject-card2
check "same card: a game that holds it still refuses the removal" '[ "$(key eject-card2)" = "fail game" ] && ready'
kill $HOLDER; wait $HOLDER 2>/dev/null
nap; up; slot2 eject-card2
check "same card: safe removal right after the wake" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = safe ]'

in_use; sleep 60 & SCAN=$!; echo $SCAN > "$W/scan.pid"; nap; up
check "a scan that ran: stopped before the sleep, started again after the wake" 'untouched && [ "$(grep "^index" "$W/calls" | tr "\n" "|")" = "index stop ready|index scan ready|" ]'
kill $SCAN; wait $SCAN 2>/dev/null; rm "$W/scan.pid"

# the card written by another device: the kernel sees the same disk
in_use; hold game; nap; echo elsewhere > "$W/dev/mmcblk1p1.d/saves/new"; T0=$(date +%s); up
check "altered elsewhere: gone before the wake goes on, which does not wait for the game" '[ "$(key slot2)" = gone ] && [ -z "$(key slot2-id)" ] && [ $(($(date +%s) - T0)) -le 1 ]'
check "altered elsewhere: the lock is held until the end of it" '! lock_free'
kill $HOLDER; wait $HOLDER 2>/dev/null; wait_for ready; wait_for lock_free
check "altered elsewhere: shut down, unmounted, the disk read again, mounted anew" '[ "$(grep -E "^(cardid --s|umount|blockdev --r|mount -t)" "$W/calls" | cut -d" " -f1,2 | tr "\n" "|")" = "cardid --shutdown|umount -l|blockdev --rereadpt|mount -t|" ] && ready'
check "altered elsewhere: never writable between the wake and the umount" '! sed -n "1,/^umount/p" "$W/calls" | grep -q "remount,rw"'
check "altered elsewhere: another slot2-id, the event" '[ "$(key slot2-id)" != "$ID" ] && event_is FAIL "it was changed elsewhere" && [ ! -e "$WORK/stale" ]'
in_use; nap; echo elsewhere > "$W/dev/mmcblk1p1.d/saves/new"; touch "$W/ctl/held"; up; wait_for '[ "$(key slot2)" = "refused busy" ]'
check "altered, the old mount still held: never mounted from what the kernel remembers" '[ "$(key slot2)" = "refused busy" ] && ! grep -q "^mount -t" "$W/calls"'
wait_for lock_free; rm "$W/ctl/held"; slot2 mount-card2
check "and used when asked, once it is free" ready

# another card, or none
in_use; nap; card_b; up; check "swapped: gone, or already the new card" '[ "$(key slot2)" = gone ] || ready'
wait_for ready; wait_for lock_free
check "swapped: the new card is in use, never the old mount for writing" 'ready && [ "$(key slot2-id)" != "$ID" ] && ! sed -n "1,/^umount/p" "$W/calls" | grep -q "remount,rw" && event_is FAIL "another card took its place"'
in_use; nap; pull; up; wait_for lock_free
check "removed: gone, unmounted, no other state" '[ "$(key slot2)" = gone ] && [ ! -s "$W/m2" ] && event_is FAIL "it left while the console slept"'
card_a; slot2 look
check "removed, then put back: in use" ready
# the kernel takes the disk away only a moment after the wake
in_use; nap; touch "$W/ctl/print-fails"; ( sleep 1.8; pull ) & up; wait_for lock_free
check "removed, the disk goes away later: gone, and stays gone" '[ "$(key slot2)" = gone ] && [ ! -s "$W/m2" ] && ! grep -q "^mount -t" "$W/calls"'

# a slow card: no answer in the first 2 s, then the same one
in_use; hold game; nap; touch "$W/ctl/print-fails"; ( sleep 2; rm "$W/ctl/print-fails" ) & up
check "a slow card: waited for, the game goes on" 'untouched && is_rw && kill -0 $HOLDER'
kill $HOLDER; wait $HOLDER 2>/dev/null
in_use; nap; touch "$W/ctl/print-fails"; T0=$(date +%s); up; TOOK=$(($(date +%s) - T0)); wait_for lock_free
check "a card that never answers: gone, in its time" 'event_is FAIL "it cannot be read after the sleep" && [ $TOOK -ge 2 ] && [ $TOOK -le 5 ]'
in_use; nap; card_b; T0=$(date +%s); up; TOOK=$(($(date +%s) - T0)); wait_for lock_free
check "another card: known at once" '[ $TOOK -le 1 ]'
# the console slept without protecting it
in_use; : > "$WORK/unprotected"; : > "$W/calls"; ID=$(key slot2-id); slot2 look
check "not protected: as another card: ended, read again, mounted anew" 'ready && [ "$(key slot2-id)" != "$ID" ] && event_is FAIL "the console slept without protecting it" && [ ! -e "$WORK/unprotected" ] && [ "$(grep -E "^(cardid --s|umount|blockdev --r|mount -t)" "$W/calls" | cut -d" " -f1,2 | tr "\n" "|")" = "cardid --shutdown|umount -l|blockdev --rereadpt|mount -t|" ]'
# the console ends with a job that does not: the power (a low battery) does not wait for it
in_use; ( exec 9>> "$WORK/lock"; flock -xn 9; exec sleep 60 ) & JOBP=$!; sleep 0.2; T0=$(date +%s); slot2 stop
RC=$?
check "stop with a job that goes on: 12 s at most, and it is said to work" '[ $RC = 75 ] && [ $(($(date +%s) - T0)) -le 12 ]'
kill $JOBP; wait $JOBP 2>/dev/null

# failures: bounded, and never read-only with the same card
in_use; nap; touch "$W/ctl/no-rw"; up; wait_for lock_free
check "not writable again: refused read, unmounted" '[ "$(key slot2)" = "refused read" ] && [ ! -s "$W/m2" ]'
in_use; touch "$W/ctl/no-ro"; nap; rm "$W/ctl/no-ro"; up
check "a file open for writing: said, compared all the same, the game goes on" 'untouched && is_rw && event_is FAIL "sleep: not read-only" && [ "$(grep -c "^mount -o remount,ro" "$W/calls")" = 5 ]'
in_use; touch "$W/ctl/sync-hangs"; T0=$(date +%s); nap
check "a command that hangs: given up in its time, and said" '[ $RC != 0 ] && [ $(($(date +%s) - T0)) -le 3 ]'
up awake; check "it hangs, the kernel refused: the lock is let go" 'wait_for lock_free'
rm "$W/ctl/sync-hangs"
in_use; nap; touch "$W/ctl/print-hangs"; T0=$(date +%s); up
check "the fingerprint hangs at the wake: gone, in 5 s" '[ "$(key slot2)" = gone ] && [ $(($(date +%s) - T0)) -le 5 ]'
rm "$W/ctl/print-hangs"; wait_for lock_free
in_use; touch "$W/ctl/print-fails"; nap; rm "$W/ctl/print-fails"; up; wait_for ready; wait_for lock_free
check "no fingerprint before the sleep: it counts as changed" 'ready && [ "$(key slot2-id)" != "$ID" ] && event_is FAIL "it had no fingerprint"'
in_use; sed -i "s/ exfat / vfat /" "$W/m2" "$W/mounts"; touch "$W/ctl/no-ro"; nap; rm "$W/ctl/no-ro"; echo x > "$W/dev/mmcblk1p1.d/saves/new"; up; wait_for lock_free
check "FAT32 still for writing, altered: its old boot sector is forgotten before the umount" 'grep -B 1 "^umount -l" "$W/calls" | grep -q "^blockdev --flushbufs $W/dev/mmcblk1p1"'

# the service stopped: no state, and none is made
in_use; mv "$S" "$W/state.off"; exec 9>> "$WORK/lock"; flock -xn 9; slot2 sleep; echo x > "$W/dev/mmcblk1p1.d/saves/new"; up; wait_for lock_free
check "without the service, altered: unmounted, no state made" '[ ! -e "$S" ] && [ ! -s "$W/m2" ]'

# a card the player was told to take out
safe_nap() { in_use; slot2 eject-card2; : > "$W/calls"; down; }
safe_nap; up; slot2 look
check "safe, then a sleep: safe, never mounted" '[ "$(key slot2)" = safe ] && ! grep -q ^mount "$W/calls"'
safe_nap; card_a; up; slot2 look; slot2 look
check "safe, the kernel makes a new disk of it at the wake: still safe" '[ "$(key slot2)" = safe ] && ! grep -q ^mount "$W/calls"'
rm -rf "$W/run/card-work" "$S"; : > "$W/calls"; slot2 look
check "safe, a new disk of it at the wake, then a service that starts again: still safe" '[ "$(key slot2)" = safe ] && ! grep -q ^mount "$W/calls"'
safe_nap; pull; up; ( sleep 0.6; card_a_later ) & slot2 look
check "safe, the new disk comes a moment after the old one: still safe" '[ "$(key slot2)" = safe ] && ! grep -q ^mount "$W/calls"'
slot2 mount-card2
check "safe, then a sleep: used again when asked" ready
safe_nap; pull; up; slot2 look
check "safe, taken out asleep: absent" '[ "$(key slot2)" = absent ]'
safe_nap; card_b; up; slot2 look
check "safe, another card at the wake: used" ready
safe_nap; card_a; up awake; slot2 look
check "safe, put back without a sleep: another insertion, used" ready
safe_nap; up; echo 1 > "$WORK/woke"; card_a; slot2 look
check "safe, put back long after the wake: another insertion, used" ready
in_use; for n in $(cat "$W/scans"); do kill $n 2>/dev/null; done

### 11. /storage2 without a card, and what the image has
LINE=$(grep 'R/storage2$' src/lume_tool/rootfs.py)
R=$W/root; mkdir -p "$R/open"; chmod 777 "$R/open"; eval "$LINE"
as_user() { su -s /bin/sh nobody -c "$1" 2>/dev/null; }
check "/storage2 of the image: root's, empty, nobody else writes" '[ "$(stat -c "%u:%g %a" "$R/storage2")" = "0:0 555" ] && [ -z "$(ls -A "$R/storage2")" ] && as_user "touch $R/open/x" && ! as_user "touch $R/storage2/x" && ! as_user "mkdir $R/storage2/saves"'
U=aports/lume-saves/files/etc/udev/rules.d/91-lume-card2.rules
check "udev: only a wake-up of a service that runs" '[ "$(grep -vc "^#" $U)" = 1 ] && grep -q "TEST==\"/run/lume/card/cmd\", RUN+=\"/usr/libexec/lume/card-event wake\"$" $U'
check "package: slot2 is executable" '[ -x "$LIBEXEC/slot2" ]'
check "the name of the slot is the one of lume-core" 'grep -q "SLOT2_DISK: &str = \"$(sed -n "s/^S2_NAME=//p" "$LIBEXEC/slot2.sh")\"" lume/lume-core/src/cardreq.rs'
check "the device of card 2 is named in one place only" '! grep -v "^[[:space:]]*#" "$LIBEXEC/slot2" "$LIBEXEC/card2" "$LIBEXEC/card" "$LIBEXEC/card-event" | grep -q "mmcblk"'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
