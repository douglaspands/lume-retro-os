#!/bin/busybox sh
# second-card 2.11 (D22): the test switch of slot2.sh, and the console's side of the fake card 2
# (tests/device/card2_fake.sh). Runs in the builder container: busybox sh tests/card/test_card2_fake.sh
#
# Real here: the shell code, the state, the locks, the owners and modes of the files, the file systems
# (mkfs, fsck.exfat). Replaced, since a container has no loop device and cannot mount: losetup (it makes
# the sysfs of the device from the image; the nodes are the image and copies of its partitions), mount
# and umount (as in test_slot2.sh), the kind of a node in stat. So what the kernel does with a loop whose
# file was cut, and with the RAM file system, is proved on a console only.
set -u
cd "$(dirname "$0")/../.."
REPO=$PWD
ONLY=${1:-}   # `tool`: without the refusals of the switch, which take minutes
LIBEXEC="$REPO/aports/lume-saves/files/usr/libexec/lume"
W=$(mktemp -d)
FAILS=0
check() {
	if eval "$2"; then echo "PASS $1"; return; fi
	echo "FAIL $1"; FAILS=$((FAILS + 1))
	[ ! -s "$W/said" ] || sed 's/^/     the tool said: /' "$W/said"
}

mkdir -p "$W/bin" "$W/dev" "$W/sys" "$W/ctl" "$W/logs" "$W/run/card/use" "$W/boot" "$W/storage/roms/nes" \
	"$W/storage/saves/nes" "$W/storage2" "$W/img" "$W/tmp" "$W/lib"
export W TMPDIR=$W/tmp
echo 200 > "$W/logs/boot-n"
for u in game copy pc; do : > "$W/run/card/use/$u"; done
S=$W/run/card/state MNT=$W/storage2 WORK=$W/run/card-slot2 FAKE=$W/run/card2-fake

### the commands that are replaced
cat > "$W/bin/stat" <<'EOF'
#!/bin/busybox sh
case "$2 $3" in
*%t*" $W/dev/loop"*) [ -f "$3" ] && [ ! -L "$3" ] && [ ! -e "$W/ctl/no-node" ] && n=${3##*/loop} && printf 'block special file 7:%x\n' "$n" && exit 0 ;;
*%h*" "*/img/card-*)   # the node of the loop device is a second name of the image here (see losetup)
	for n in "$W"/dev/loop?; do
		[ ! "$n" -ef "$3" ] || [ -L "$3" ] || exec busybox stat -c "$(echo "$2" | sed "s/%h/$(($(busybox stat -c %h "$3") - 1))/")" "$3"
	done
	;;
esac
exec busybox stat "$@"
EOF
cat > "$W/bin/dd" <<'EOF'
#!/bin/busybox sh
echo "dd $*" >> "$W/io"
exec busybox dd "$@"
EOF
cat > "$W/bin/losetup" <<'EOF'
#!/bin/busybox sh
echo "losetup $*" >> "$W/calls"
le32() { set -- $(busybox dd if="$1" bs=1 skip="$2" count=4 2>/dev/null | hexdump -v -e '/1 "%u "'); echo $(($1 + $2 * 256 + $3 * 65536 + $4 * 16777216)); }
clear_loop() {  # the kernel lets it go: what was written to the partitions is in the image
	d=$W/sys/$1 back=$(cat "$W/sys/$1/loop/backing_file")
	for p in "$d/$1"p*; do
		[ -e "$p/start" ] && [ -s "$back" ] || continue
		busybox dd if="$W/dev/${p##*/}" of="$back" bs=512 seek="$(cat "$p/start")" conv=notrunc 2>/dev/null
	done
	rm -rf "$d" "$W/sys/$1"p* "$W/dev/$1" "$W/dev/$1"p?
}
case $1 in
-f)
	n=0; while [ -e "$W/sys/loop$n/loop" ]; do n=$((n + 1)); done
	echo "/dev/loop$n"; exit 0 ;;
-c) l=${2##*/}; echo $(($(wc -c < "$(cat "$W/sys/$l/loop/backing_file")") / 512)) > "$W/sys/$l/size"; exit 0 ;;
-d)
	l=${2##*/}
	[ -e "$W/sys/$l/loop" ] || exit 1
	if grep -q "^$W/dev/$l" "$W/m2" || [ -e "$W/ctl/loop-held" ]; then : > "$W/sys/$l/autoclear"; else clear_loop "$l"; fi
	exit 0 ;;
esac
[ ! -e "$W/ctl/no-loop" ] || exit 1
ro=0; [ "$1" != -r ] || { ro=1; shift; }
[ "$1" = -P ] || exit 1
l=${2##*/} f=$3 d=$W/sys/${2##*/}
[ ! -e "$d/loop" ] || exit 1
seq=$(($(cat "$W/seq") + 1)); echo $seq > "$W/seq"
mkdir -p "$d/loop"; echo "$f" > "$d/loop/backing_file"; echo "7:${l#loop}" > "$d/dev"; echo $ro > "$d/ro"; echo $seq > "$d/diskseq"
echo $(($(wc -c < "$f") / 512)) > "$d/size"
rm -f "$W/dev/$l"; ln "$f" "$W/dev/$l"
[ "$(busybox dd if="$f" bs=1 skip=510 count=2 2>/dev/null | hexdump -v -e '/1 "%02x"')" = 55aa ] || exit 0
for i in 1 2; do
	s=$(le32 "$f" $((454 + (i - 1) * 16))) n=$(le32 "$f" $((458 + (i - 1) * 16)))
	[ "$n" != 0 ] || continue
	mkdir "$d/${l}p$i"; echo $i > "$d/${l}p$i/partition"; echo "$s" > "$d/${l}p$i/start"; echo "$n" > "$d/${l}p$i/size"; echo "259:$i" > "$d/${l}p$i/dev"
	ln -s "$l/${l}p$i" "$W/sys/${l}p$i"
	busybox dd if="$f" of="$W/dev/${l}p$i" bs=512 skip="$s" count="$n" 2>/dev/null
done
EOF
cat > "$W/bin/mount" <<'EOF'
#!/bin/busybox sh
echo "mount $*" >> "$W/calls"
table() { cat "$W/m1" "$W/m2" "$W/m3" > "$W/mounts.new" && mv "$W/mounts.new" "$W/mounts"; }
case "$*" in
"-t tmpfs "*) [ ! -e "$W/ctl/no-tmpfs" ] || exit 1; echo "card2-fake $6 tmpfs rw 0 0" > "$W/m3"; table; exit 0 ;;
"-o remount,size="*) exit 0 ;;
esac
if [ "$1" = -o ]; then
	mode=${2#remount,}
	read -r dev d fs opts rest < "$W/m2" || exit 32
	echo "$dev $d $fs $mode,${opts#*,} 0 0" > "$W/m2"
else
	fs=$2 opts=$4 dev=$5 dir=$6
	[ ! -s "$W/m2" ] && [ -z "$(ls -A "$dir")" ] && [ -s "$dev" ] || exit 32
	mkdir -p "$dev.d"
	rmdir "$dir" && ln -s "$dev.d" "$dir"
	echo "$dev $dir $fs $opts 0 0" > "$W/m2"
fi
table
EOF
cat > "$W/bin/umount" <<'EOF'
#!/bin/busybox sh
echo "umount $*" >> "$W/calls"
table() { cat "$W/m1" "$W/m2" "$W/m3" > "$W/mounts.new" && mv "$W/mounts.new" "$W/mounts"; }
case $1 in */img) : > "$W/m3"; table; exit 0 ;; esac
lazy=; [ "$1" != -l ] || { lazy=1; shift; }
read -r dev d rest < "$W/m2" || exit 1
[ -n "$lazy" ] || [ ! -e "$W/ctl/busy" ] || exit 1
rm "$d" && mkdir "$d"
: > "$W/m2"; table
l=${dev##*/}; l=${l%p?}
[ ! -e "$W/sys/$l/autoclear" ] || "$W/bin/losetup" -d "/dev/$l"
exit 0
EOF
cat > "$W/bin/fsck" <<'EOF'
#!/bin/busybox sh
echo "fsck $*" >> "$W/calls"
[ ! -e "$W/ctl/spoil" ] || . "$W/ctl/spoil"
exec fsck.exfat "$@"
EOF
printf '#!/bin/busybox sh\necho "blockdev $*" >> "$W/calls"\n' > "$W/bin/blockdev"
printf '#!/bin/busybox sh\necho "index $1" >> "$W/calls"\n' > "$W/lib/index-card2"
printf '#!/bin/busybox sh\nexec busybox sh "%s" "$@"\n' "$LIBEXEC/slot2" > "$W/bin/slot2"
printf '#!/bin/busybox sh\nexec busybox sh "%s" "$@"\n' "$LIBEXEC/card2" > "$W/bin/card2"
cp "$LIBEXEC/slot2.sh" "$W/lib/"
chmod +x "$W"/bin/* "$W/lib/index-card2"
export PATH="$W/bin:$PATH"

export CARD_LIBDIR="$REPO/aports/lume-core/files/usr/libexec/lume" LUME_RUN="$W/run" CARD_DIR="$W/run/card" \
	CARD_PARTS="$W/run/card-work" CARD_PID=1 LOGS_RAM="$W/logs" CARD_DEV="$W/dev" CARD2_SYS="$W/sys" \
	CARD2_BOOT="$W/boot" CARD_MOUNTS="$W/mounts" CARD_STORAGE="$W/storage" CARD_STORAGE2="$MNT" \
	CARD2_MOUNT="$W/bin/mount" CARD2_UMOUNT="$W/bin/umount" BLOCKDEV="$W/bin/blockdev" SYNC="busybox sync" SYNC2="busybox sync -f" \
	FSCK_EXFAT="$W/bin/fsck" FSYNC="busybox fsync" SETTLE=0.02 T_SYNC=5 T_UMOUNT=5 T_FLUSH=5 T_GAME=1 \
	CARD2_BIN="$W/bin/card2" SLOT2_BIN="$W/bin/slot2" CARD2_PID="$W/run/card2.pid" INDEX_CARD2="$W/none" \
	PROGRESS_DIR="$W/none"
key() { sed -n "s/^$1 //p" "$S" 2>/dev/null; }
events() { cat "$W/logs/events.pending" 2>/dev/null; }
wait_for() { local n=0; while ! eval "$1" && [ $n -lt 150 ]; do sleep 0.1; n=$((n + 1)); done; eval "$1"; }

### the console: the system on mmcblk0, and a good exFAT card in slot 2
echo 100 > "$W/seq"
truncate -s 1M "$W/img/disk"; printf '2MUL' | busybox dd of="$W/img/disk" bs=1 seek=440 conv=notrunc 2>/dev/null
truncate -s 16M "$W/img/exfat"; mkfs.exfat -L GAMES "$W/img/exfat" > /dev/null 2>&1
CID0=035344534331364780aabbccdd013a11 CIDA=1b534d454231515430112233440148c3
disk() {  # <n> <cid>
	local d="$W/sys/mmcblk$1" i
	mkdir -p "$d/device"
	echo SD > "$d/device/type"; echo "$2" > "$d/device/cid"; echo $((90 + $1)) > "$d/diskseq"; echo 0 > "$d/ro"; echo 64000 > "$d/size"
	cp "$W/img/disk" "$W/dev/mmcblk$1"
	for i in 1 2; do
		mkdir "$d/mmcblk$1p$i"; echo $i > "$d/mmcblk$1p$i/partition"; echo 32768 > "$d/mmcblk$1p$i/size"; echo "179:$(($1 * 96 + i))" > "$d/mmcblk$1p$i/dev"
		ln -s "mmcblk$1/mmcblk$1p$i" "$W/sys/mmcblk$1p$i"; cp "$W/img/exfat" "$W/dev/mmcblk$1p$i"
	done
}
real_in() { disk 1 $CIDA; }
real_out() { rm -rf "$W"/sys/mmcblk1* "$W"/dev/mmcblk1*; }
printf '%s %s vfat ro 0 0\n%s %s exfat rw 0 0\n' "$W/dev/mmcblk0p1" "$W/boot" "$W/dev/mmcblk0p2" "$W/storage" > "$W/m1"
disk 0 $CID0
echo save > "$W/storage/saves/nes/kept.srm"; echo one > "$W/storage/roms/nes/a.nes"; echo two > "$W/storage/roms/nes/b.nes"
echo '<gameList/>' > "$W/storage/roms/nes/gamelist.xml"
fresh() {  # the console just started, slot 2 empty
	rm -rf "$W"/ctl/* "$W/run/card-work" "$WORK" "$S" "$FAKE" "$W"/dev/loop* "$W"/sys/loop* "$W"/dev/*.d "$MNT"; mkdir "$MNT"
	real_out; : > "$W/m2"; : > "$W/m3"; cp "$W/m1" "$W/mounts"; : > "$W/calls"; : > "$W/io"; : > "$W/logs/events.pending"
}
slot2() { "$W/bin/slot2" "$@" > /dev/null 2>&1; }
sums() { (cd "$W/dev" && sha256sum mmcblk*); }

### 1. without the switch
fresh; real_in
SLOT2_STAT=/nonexistent slot2 look
check "no switch: the card of slot 2 is used, the switch's checks never run" '[ "$(key slot2)" = ready ] && grep -q "^$W/dev/mmcblk1p2 " "$W/m2" && ! events | grep -q "test switch"'
rm -rf "$W/dev/mmcblk1p2.d"

### 2. the switch: a real card is in slot 2 in every one of these, and nothing of it is touched
ID=0123456789abcdef
place() {  # the switch as the tool makes it, on loop5
	mkdir -p "$FAKE/img"; chmod 700 "$FAKE" "$FAKE/img"
	IMAGE=$FAKE/img/card-$ID.img
	cp "$W/img/exfat" "$IMAGE"; chmod 600 "$IMAGE"
	"$W/bin/losetup" -P /dev/loop5 "$IMAGE"
	echo /dev/loop5 > "$FAKE/switch"; chmod 600 "$FAKE/switch"
}
alone() {  # nothing read, written or mounted of the real card
	[ "$(sums)" = "$B" ] && ! grep -q "mmcblk1" "$W/io" "$W/calls" "$W/m2" && [ -z "$(ls -d "$W"/dev/mmcblk1*.d 2>/dev/null)" ]
}
refused() {  # <name> <command that spoils a good switch>
	[ "$ONLY" != tool ] || return 0
	fresh; real_in; place; B=$(sums); : > "$W/calls"
	eval "$2"
	slot2 look; R1=$(key slot2)
	for v in mount-card2 eject-card2 build-card2; do slot2 $v; done
	R="$R1 $(key mount-card2) $(key eject-card2) $(key card2)"
	check "refused, $1: no card 2 at all" '[ "$R" = "absent fail nocard fail nocard fail nocard" ] && alone && [ ! -s "$W/m2" ] && events | grep -q "card FAIL card2: test switch: no card"'
}
fresh; real_in; place; B=$(sums); slot2 look
check "a good switch: the loop device is card 2" '[ "$(key slot2)" = ready ] && grep -q "^$W/dev/loop5 " "$W/m2" && [ "$(cat "$WORK/seen")" = "4c554d4546414b45$ID 101" ]'
check "a good switch: the real card is not even read" alone
check "a good switch: the log says it is a test" 'events | grep -q "card FAIL card2: test switch: loop5$"'
slot2 eject-card2; slot2 mount-card2
check "a good switch: removed safely and used again" '[ "$(key eject-card2)" = ok ] && [ "$(key slot2)" = ready ] && [ "$(key slot2-id | cut -d" " -f2)" = 2 ] && alone'
check "a good switch: said once in the log" '[ "$(events | grep -c "test switch")" = 1 ]'

refused "the folder alone (no card in the test)" 'rm "$FAKE/switch"'
refused "an empty folder of the switch" 'rm -r "$FAKE"; mkdir -m 700 "$FAKE"'
refused "the folder is a file" 'rm -r "$FAKE"; : > "$FAKE"'
refused "the folder is a link to a good one" 'mv "$FAKE" "$W/run/moved"; ln -s moved "$FAKE"'
rm -rf "$W/run/moved"
refused "the folder is a broken link" 'rm -r "$FAKE"; ln -s nothing "$FAKE"'
refused "the folder of another user" 'chown 1000 "$FAKE"'
refused "the folder of another group" 'chown 0:1000 "$FAKE"'
refused "a folder others may read" 'chmod 755 "$FAKE"'
refused "the file of another user" 'chown 1000 "$FAKE/switch"'
refused "the file open to its group" 'chmod 660 "$FAKE/switch"'
refused "the file is a link" 'mv "$FAKE/switch" "$FAKE/x"; ln -s x "$FAKE/switch"'
refused "the file has a second name" 'ln "$FAKE/switch" "$FAKE/x"'
refused "an empty file" ': > "$FAKE/switch"'
for text in /dev/mmcblk1 /dev/mmcblk0 /dev/mmcblk1p2 /dev/loop5p1 /dev/loop05 /dev/loop /dev/loop-5 /dev/loop5x loop5 5 "/dev/loop5 " " /dev/loop5" \
	/dev/../dev/loop5 //dev/loop5 /dev/loop5/../mmcblk1 /dev/loop/5 /dev/LOOP5 /dev/loop99999999 '/dev/loop*' '$S2_REAL' "/dev/loop5
/dev/mmcblk1" "
/dev/loop5"; do
	refused "the text '$(echo "$text" | tr '\n' '|')'" 'printf "%s\n" "$text" > "$FAKE/switch"'
done
refused "no end of line" 'printf /dev/loop5 > "$FAKE/switch"'
refused "a NUL in the text" 'printf "/dev/loop5\000\n" > "$FAKE/switch"'
refused "a carriage return" 'printf "/dev/loop5\r\n" > "$FAKE/switch"'
refused "a loop device that is not there" 'echo /dev/loop6 > "$FAKE/switch"'
refused "the loop device was let go" '"$W/bin/losetup" -d /dev/loop5'
refused "the node is a link" 'mv "$W/dev/loop5" "$W/dev/x"; ln -s mmcblk1 "$W/dev/loop5"'
rm -f "$W/dev/x"
refused "the node is no block device" 'touch "$W/ctl/no-node"'
refused "the number of the device is another" 'echo 179:96 > "$W/sys/loop5/dev"'
backing() { echo "$1" > "$W/sys/loop5/loop/backing_file"; }
refused "backed by the disk of slot 2" 'backing "$W/dev/mmcblk1"'
refused "backed by a file of card 1" 'backing "$W/storage/roms/nes/a.nes"'
refused "backed by a file of the system" 'backing "$W/boot/base.squashfs"'
refused "backed by another name of img/" 'cp "$IMAGE" "$FAKE/img/other.img"; backing "$FAKE/img/other.img"'
refused "backed by a name with a path in it" 'backing "$FAKE/img/card-../../../../x/$ID.img"'
refused "backed by a deleted file" 'backing "$IMAGE (deleted)"'
refused "an id with capitals" 'mv "$IMAGE" "$FAKE/img/card-0123456789ABCDEF.img"; backing "$FAKE/img/card-0123456789ABCDEF.img"'
refused "the file of the card is a link" 'mv "$IMAGE" "$FAKE/img/x"; ln -s x "$IMAGE"'
refused "the file of the card is a device or a pipe" 'rm "$IMAGE"; mkfifo -m 600 "$IMAGE"'
refused "the file of the card has a second name" 'ln "$IMAGE" "$W/storage/x"'
rm -f "$W/storage/x"
refused "the file of the card is open to others" 'chmod 644 "$IMAGE"'
refused "the file of the card is of another user" 'chown 1000 "$IMAGE"'
refused "img/ is a link" 'mv "$FAKE/img" "$FAKE/y"; ln -s y "$FAKE/img"'
refused "img/ is open to others" 'chmod 777 "$FAKE/img"'

### 3. the switch changes in the middle of a job: never the other card, and nothing more is written
dirty_on() { printf '\002' | busybox dd of="$1" bs=1 seek=106 conv=notrunc 2>/dev/null; }
fresh; real_in; place; dirty_on "$IMAGE"; B=$(sums); : > "$W/calls"
echo 'rm -r "$W/run/card2-fake"' > "$W/ctl/spoil"
slot2 look
check "the switch goes away before the repair: nothing repaired, nothing mounted, the real card untouched" '! grep -q "fsck -p" "$W/calls" && [ ! -s "$W/m2" ] && [ "$(key slot2)" = absent ] && alone'
fresh; real_in; dirty_on "$W/dev/mmcblk1p2"; B=$(sums); : > "$W/calls"
echo 'mkdir -m 700 "$W/run/card2-fake"' > "$W/ctl/spoil"
slot2 look
check "the switch comes before the repair of a real card: it is not repaired nor used" '! grep -q "fsck -p" "$W/calls" && [ ! -s "$W/m2" ] && [ "$(key slot2)" = absent ] && [ "$(sums)" = "$B" ]'

### 4. card2_fake.sh, with the service running as on the console
export F="$FAKE" SYS="$W/sys" DEV="$W/dev" MOUNTS="$W/mounts" STORAGE="$W/storage" STORAGE2="$MNT" CARD="$W/run/card" \
	SLEEP_STATE="$W/sleep-state" SUSPENDS="$W/suspends" MEMINFO="$W/meminfo" UPTIME="$W/uptime" GUARD_STEP=0.2 TRIES=60
ram() { echo "MemAvailable: $(($1 * 1024)) kB" > "$W/meminfo"; }
tool() { LIBEXEC="$W/lib" busybox sh -s -- "$@" < "$REPO/tests/device/card2_fake.sh" > "$W/said" 2>&1; RC=$?; }
tree() { (cd "$W/storage" && find . | sort | while read -r x; do stat -c '%n %a %Y' "$x"; [ ! -f "$x" ] || sha256sum "$x"; done); }
# (the replaced umount takes the loop device away in steps, in the background: the end of it is waited for)
nothing_left() {
	wait_for _nothing_left && return
	echo "     left: $(ls -Ad "$FAKE" "$FAKE"/* "$W"/sys/loop* "$W"/run/* "$W"/run/.??* 2>/dev/null | tr '\n' ' ') mounts: $(cat "$W/m2" "$W/m3")"
	return 1
}
_nothing_left() {
	[ ! -e "$FAKE" ] && [ ! -L "$FAKE" ] && [ ! -s "$W/m2" ] && [ ! -s "$W/m3" ] && ! ls -d "$W"/sys/loop* > /dev/null 2>&1 &&
		[ "$(ls -A "$W/run" | grep -v '^savesync\.card2-' | tr '\n' ' ')" = "card card-slot2 card-work " ] && [ "$(tree)" = "$CARD1" ]
}
service() {
	CARD_GROUP=root CARD_HANDLER="$W/bin/card-event" TICK=1 busybox sh "$LIBEXEC/card" > /dev/null 2>&1 & SVC=$!
	wait_for '[ "$(key slot2)" = absent ]'
}
printf '#!/bin/busybox sh\nexec busybox sh "%s" "$@"\n' "$LIBEXEC/card-event" > "$W/bin/card-event"; chmod +x "$W/bin/card-event"
is_slot() { wait_for "[ \"\$(key slot2)\" = '$1' ]"; }
is_out() { wait_for 'case $(key slot2) in absent | gone) true ;; *) false ;; esac'; }
play() { ( exec 5< "$W/run/card/use/game"; flock -s 5; exec sleep 300 ) & GAME=$!; sleep 0.3; }   # one process holds the lock
N=0
card() { N=$((N + 1)); ID=$(printf '%016x' $((N + 10))); tool card "$1" "${2:-40}" "${3:-40}" "$ID"; }
begin() { fresh; service; ram 900; echo 1000.00 5 > "$W/uptime"; echo 3 > "$W/suspends"; printf 'version 1\nphase awake\n' > "$W/sleep-state"; tool open 100; }
over() { tool clean; is_slot absent; kill $SVC 2>/dev/null; wait $SVC 2>/dev/null; }
CARD1=$(tree)

begin
check "open: the folder is root's alone, with no card in it" '[ $RC = 0 ] && [ "$(stat -c "%u:%g %a" "$FAKE" "$FAKE/img" | sort -u)" = "0:0 700" ] && [ ! -e "$FAKE/switch" ] && wait_for "events | grep -q \"test switch: no card\""'
tool open 100
check "open twice: refused" '[ $RC = 3 ]'
for pair in "exfat:ready" "fat32:ready" "dirty:ready" "other:refused badfs" "unreadable:refused read" "readonly:refused readonly" "lume:ready"; do
	k=${pair%%:*} want=${pair#*:} mib=40
	[ $k != lume ] || mib=110
	card $k $mib $mib
	check "card $k: $want" '[ $RC = 0 ] && is_slot "$want" && [ "$(stat -c "%u:%g %a %h" "$FAKE/switch")" = "0:0 600 1" ]'
	[ $k != dirty ] || check "card dirty: it was checked and repaired" 'events | grep -q "card2: dirty (flags 0x0002)"'
	[ $k != lume ] || check "card lume: the games are on partition 2" 'grep -q "^$W/dev/loop0p2 " "$W/m2"'
	tool pull
	check "card $k: pulled" '[ $RC = 0 ] && is_out && wait_for "[ ! -e $W/sys/loop0 ]" && [ ! -s "$W/m2" ]'
done
check "one card at a time in the RAM" '[ "$(ls "$FAKE/img" | wc -l)" = 2 ]'
over
check "clean: nothing is left, card 1 as it was" '[ $RC = 0 ] && nothing_left && events | grep -q "card FAIL card2: test switch: off$"'
tool clean
check "clean again: nothing to do" '[ $RC = 0 ] && grep -q "nothing to do" "$W/said"'

### a pull in use, and the card put back
begin; card exfat; is_slot ready
ID2=$(key slot2-id); echo progress > "$MNT/saves/a"
play
tool pull keep
check "pulled in a game: cut before the size went to 0, then let go" '[ $RC = 0 ] && [ "$(grep -E "^(mount -o remount,size=4k|losetup -[cd])" "$W/calls" | tail -n 3 | cut -d" " -f1,2 | tr "\n" "|")" = "mount -o|losetup -c|losetup -d|" ]'
check "pulled in a game: gone" 'is_slot gone && wait_for "events | grep -q \"it left while in use\""'
kill $GAME; wait $GAME 2>/dev/null
wait_for '[ ! -e "$W/sys/loop0" ]'
tool back
check "back: used again" '[ $RC = 0 ] && is_slot ready && [ "$(key slot2-id)" != "$ID2" ]'
tool pull; is_slot gone; wait_for '[ ! -e "$W/sys/loop0" ]'; tool back
check "back without a copy: refused" '[ $RC = 3 ]'
card exfat
check "another card after one that was pulled" '[ $RC = 0 ] && is_slot ready'
tool ask eject-card2
check "ask: released" '[ $RC = 0 ] && is_slot safe && [ ! -s "$W/m2" ]'
tool pull
check "pulled when safe: what is on it stays" '[ $RC = 0 ] && is_slot absent && grep -q "(whole)" "$W/said"'
tool back
check "taken out when safe, and back: what was on it is there" '[ $RC = 0 ] && is_slot ready && [ "$(key slot2-id | cut -d" " -f1)" = "$(sed -n "s/^id //p" "$MNT/.lume-card")" ]'
tool nowrite
check "nowrite: no room for a new page, the file of the card is whole" '[ $RC = 0 ] && [ -s "$FAKE/img/card-$ID.img" ] && [ -e "$FAKE/room" ] && grep -q "^mount -o remount,size=[0-9]*k" "$W/calls"'
tool nowrite; check "nowrite twice: refused" '[ $RC = 3 ]'
ALL=$(cat "$FAKE/room"); echo "io x" > "$WORK/unsaved"
check "nowrite: the room is back when the system noted a lost write" 'wait_for "[ ! -e $FAKE/room ]" && [ "$(grep "^mount -o remount" "$W/calls" | tail -n 1 | cut -d" " -f3)" = "remount,size=${ALL}k" ]'
rm -f "$WORK/unsaved"
tool nowrite
tool fail
check "fail after nowrite: the room does not come back" '[ ! -e "$FAKE/room" ] && echo "io x" > "$WORK/unsaved" && sleep 0.5 && grep "^mount -o remount" "$W/calls" | tail -n 1 | grep -q "size=4k "'
rm -f "$WORK/unsaved"
check "fail: the card stays in the slot, nothing of it can be read" '[ $RC = 0 ] && [ ! -s "$FAKE/img/card-$ID.img" ] && [ "$(cat "$W/sys/loop0/size")" != 0 ]'
over

### pulled while the console sleeps
begin; card exfat; is_slot ready; tool arm
check "arm: nothing happens while the console is awake" '[ $RC = 0 ] && sleep 0.3 && ready=$(key slot2) && [ "$ready" = ready ] && [ -e "$FAKE/armed" ]'
printf 'version 1\nphase suspended\nseq 1\n' > "$W/sleep-state"; wait_for '[ -e "$FAKE/pulled" ]'
check "arm: pulled when lume-sleep says suspended, the service is not told yet" 'grep -q "right before the sleep" "$FAKE/pulled" && [ "$(cat "$W/sys/loop0/size")" = 0 ] && sleep 0.5 && [ "$(key slot2)" = ready ]'
echo 4 > "$W/suspends"; printf 'version 1\nphase resuming\n' > "$W/sleep-state"
check "arm: told after the wake" 'is_slot gone'
over; check "arm: nothing is left" nothing_left

### games on the card
begin; card exfat; is_slot ready
tool dup nes 2
check "dup: game 2 of card 1 is on both" '[ $RC = 0 ] && [ "$(cat "$MNT/roms/nes/b.nes")" = two ] && [ ! -e "$MNT/roms/nes/a.nes" ] && grep -q "^index scan" "$W/calls"'
check "dup: no name is said" '! grep -q "b.nes" "$W/said"'
tool dup nes 2; check "dup again: refused, nothing overwritten" '[ $RC = 3 ]'
tool dup nes 9; check "dup, no such game: refused" '[ $RC = 3 ]'
echo sent > "$FAKE/upload"; tool put snes "a b.sfc"
check "put: on the card" '[ $RC = 0 ] && [ "$(cat "$MNT/roms/snes/a b.sfc")" = sent ] && [ ! -e "$FAKE/upload" ]'
echo sent > "$FAKE/upload"; tool put snes ../x; check "put, a path: refused" '[ $RC = 3 ]'
tool put ../saves x; check "put, a system with a path: refused" '[ $RC = 3 ]'
tool ask trim; check "ask: only the requests of card 2" '[ $RC = 3 ]'
tool state; check "state: what the tests read" 'grep -qx "slot2 ready" "$W/said" && grep -q "^files roms 2 saves 0 states 0$" "$W/said" && grep -q "^mounted $W/dev/loop0p1 exfat rw$" "$W/said"'
over; check "games: card 1 as it was" nothing_left

### refused at the start, with nothing done
no_open() { check "open refused: $1" '[ $RC = 3 ] && [ ! -e "$FAKE" ] && [ ! -s "$W/m3" ]'; }
fresh; service; ram 900; echo 1000.00 5 > "$W/uptime"
real_in; tool open 100; no_open "a card in slot 2"; real_out
ram 200; tool open 100; no_open "not enough RAM"; ram 900
tool open 0; no_open "a bad lease"
cp "$W/lib/slot2.sh" "$W/lib/x"; echo > "$W/lib/slot2.sh"; tool open 100; no_open "an image without the switch"; mv "$W/lib/x" "$W/lib/slot2.sh"
kill $SVC; wait $SVC 2>/dev/null; rm -f "$W/run/card/cmd"; tool open 100; no_open "no service"
tool card exfat 40 40 0000000000000001; check "a card before open: refused" '[ $RC = 3 ] && [ ! -e "$FAKE" ]'
begin
tool card exfat 40 40 ../../../storage/x; check "a card with another id: refused" '[ $RC = 3 ]'
tool card ext4 40 40 0000000000000001; check "a card of another kind: refused" '[ $RC = 3 ]'
tool card lume 40 40 0000000000000001; check "a card too small: refused" '[ $RC = 3 ]'
ram 280; tool card exfat 40 40 0000000000000001; check "a card with too little RAM: refused" '[ $RC = 3 ]'; ram 900
echo mine > "$FAKE/img/card-0000000000000001.img"; tool card exfat 40 40 0000000000000001
check "a file that is there: refused, never overwritten" '[ $RC = 3 ] && [ "$(cat "$FAKE/img/card-0000000000000001.img")" = mine ]'
tool clean
check "clean: a file it did not make stays, and it says so" '[ $RC = 1 ] && [ "$(cat "$FAKE/img/card-0000000000000001.img")" = mine ]'
rm "$FAKE/img/card-0000000000000001.img"; tool clean; check "clean: goes on from there" '[ $RC = 0 ] && nothing_left'
mkdir -m 700 "$FAKE"; : > "$FAKE/theirs"; tool clean
check "clean: a folder it did not make is not touched" '[ $RC = 1 ] && [ -e "$FAKE/theirs" ]'
over; rm -rf "$FAKE"

### cut at every point: the next clean leaves nothing
begin; touch "$W/ctl/no-loop"; card exfat
check "the loop device fails: said" '[ $RC = 1 ]'
rm "$W/ctl/no-loop"; over; check "the loop device fails: cleaned" nothing_left
fresh; service; ram 900; touch "$W/ctl/no-tmpfs"; tool open 100; check "no RAM file system: said" '[ $RC = 1 ]'
over; check "no RAM file system: cleaned" nothing_left
begin; card exfat; is_slot ready; rm -f "$FAKE/switch"; over; check "cut without the switch, still mounted: cleaned" nothing_left
begin; card exfat; is_slot ready; touch "$W/ctl/busy"; play
tool clean; check "clean with a game open: the card comes out, and it ends" '[ $RC = 0 ] && nothing_left'
kill $GAME; wait $GAME 2>/dev/null; over
begin; card exfat; is_slot ready; kill $SVC; wait $SVC 2>/dev/null; rm -f "$W/run/card/cmd" "$S"; tool clean
check "clean without the service: unmounted, cleaned" '[ $RC = 0 ] && nothing_left'
begin; card exfat; is_slot ready; touch "$W/ctl/loop-held"; tool clean
check "a program that does not let go: said, and the switch stays on" '[ $RC = 1 ] && [ -e "$FAKE/session" ]'
rm "$W/ctl/loop-held"; over; check "it let go: cleaned" nothing_left
begin; kill -9 $SVC; wait $SVC 2>/dev/null; rm -rf "$FAKE"; mkdir -m 700 "$FAKE"; tool clean; check "cut right after the mkdir: cleaned" '[ $RC = 0 ] && [ ! -e "$FAKE" ]'; : > "$W/m3"
begin; card exfat; is_slot ready
tool lease 50; echo 1049.00 5 > "$W/uptime"; sleep 1
check "lease: nothing is done before its end" '[ -e "$FAKE/session" ] && [ "$(key slot2)" = ready ]'
echo 1050.00 5 > "$W/uptime"
check "lease: no command came: the console cleans up by itself" nothing_left
over
check "the tool names no save folder of card 1" '! grep -v "^#" tests/device/card2_fake.sh | grep -E "STORAGE/(saves|states)|/storage/(saves|states)"'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
