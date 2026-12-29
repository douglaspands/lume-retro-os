# The console's side of card2_fake.py (openspec second-card D22, task 2.11): a card 2 made of a loop
# device whose file is in RAM. Sent by ssh for each command and run as `sh -s -- <verb> ...`; nothing of
# it stays on the console. docs/SERVICOS.md 9.6 has the switch that makes the system use this card.
#
#   open <lease s>                   the switch on, with no card yet
#   card <kind> <MiB> <RAM MiB> <id> a new card in the slot
#   pull [keep]                      the card comes out: every read and write fails, the size is 0, then
#                                    the device is let go. `keep`: a copy made right before, for `back`
#   back                             the card that came out goes in again
#   fail                             the card stays in the slot and every read and write fails
#   nowrite                          new data is lost and reads work, until the system notes a lost write
#   arm [keep]                       pull it in the next suspension
#   put <system> <name>              the file $F/upload to roms/<system>/ of the card
#   dup <system> <n>                 game n of card 1 (files in the order of their names) to the card
#   ask <request>                    one line to lume-card
#   state, log, lease <s>, clean
#
# What it writes: $F (all of it in RAM), the loop device it attached, and roms/ of the card it made. It
# never writes to /storage. Exit codes: 0; 3 refused with nothing done; 1 failed in the middle (the
# caller cleans up). When no command comes for the lease, the console cleans up by itself.
#
# Environment for the tests: F, SYS, DEV, MOUNTS, STORAGE, STORAGE2, CARD, WORK2, LIBEXEC, SLEEP_STATE,
# SUSPENDS, MEMINFO, UPTIME, CARD2_PID, STAT, LOSETUP, MOUNT, UMOUNT, BLOCKDEV, MKFS_VFAT, GUARD_STEP,
# TRIES.
set -u
umask 077
PATH=$PATH:/usr/sbin:/sbin
F=${F:-/run/lume/card2-fake}
SYS=${SYS:-/sys/class/block}
DEV=${DEV:-/dev}
MOUNTS=${MOUNTS:-/proc/mounts}
STORAGE=${STORAGE:-/storage}
STORAGE2=${STORAGE2:-/storage2}
CARD=${CARD:-/run/lume/card}
LIBEXEC=${LIBEXEC:-/usr/libexec/lume}
WORK2=${WORK2:-${CARD%/*}/card-slot2}
SLEEP_STATE=${SLEEP_STATE:-/run/lume/sleep/state}
SUSPENDS=${SUSPENDS:-/sys/power/suspend_stats/success}
MEMINFO=${MEMINFO:-/proc/meminfo}
UPTIME=${UPTIME:-/proc/uptime}
CARD2_PID=${CARD2_PID:-/run/lume/card2.pid}
STAT=${STAT:-stat}
LOSETUP=${LOSETUP:-losetup}
MOUNT=${MOUNT:-mount}
UMOUNT=${UMOUNT:-umount}
BLOCKDEV=${BLOCKDEV:-blockdev}
MKFS_VFAT=${MKFS_VFAT:-busybox mkfs.vfat}
GUARD_STEP=${GUARD_STEP:-5}
TRIES=${TRIES:-100}      # of 0.1 s, for the kernel and the service to answer
IMG=$F/img
RESERVE=256              # MiB of RAM that stay free

say() { echo "$*"; }
refuse() { echo "refused: $*" >&2; exit 3; }
die() { echo "failed: $*" >&2; exit 1; }
is() { [ "$($STAT -c "$1" "$2" 2>/dev/null)" = "$3" ]; }
get() { GOT=; { IFS= read -r GOT < "$1"; } 2>/dev/null; [ -n "$GOT" ]; }
wait_for() { local n=${2:-$TRIES}; while ! eval "$1"; do [ "$n" -gt 0 ] || return 1; n=$((n - 1)); sleep 0.1; done; }
up() { get "$UPTIME"; UP=${GOT%%.*}; }
key() { sed -n "s/^$1 //p" "$CARD/state" 2>/dev/null; }
wake() { [ ! -p "$CARD/cmd" ] || { echo >&4; } 4<> "$CARD/cmd"; }

# ours: the folder is there and this tool made it
ours() { is '%F %u:%g %a' "$F" "directory 0:0 700" && [ -f "$F/session" ] && [ ! -L "$F/session" ]; }
need() { ours || refuse "the test is not open"; }

# our_loop: the loop device backed by a file of $IMG, in LOOP, its file in BACK
our_loop() {
	local f
	LOOP= BACK=
	for f in "$SYS"/loop*/loop/backing_file; do
		get "$f" || continue
		case $GOT in
		"$IMG"/card-*.img | "$IMG"/card-*.img" (deleted)")
			LOOP=${f%/loop/backing_file} LOOP=${LOOP##*/} BACK=$GOT
			return 0
			;;
		esac
	done
	return 1
}
no_loop() { ! our_loop; }

# mounted: what is at $STORAGE2, its device in M_DEV
mounted() {
	local dev mnt rest
	M_DEV=
	while read -r dev mnt rest; do [ "$mnt" != "$STORAGE2" ] || M_DEV=$dev; done < "$MOUNTS"
	[ -n "$M_DEV" ]
}
free_mnt() { ! mounted; }
# ours_mounted: the card in use is the one of this tool
ours_mounted() {
	mounted && our_loop || return 1
	case ${M_DEV##*/} in "$LOOP" | "$LOOP"p[0-9]) return 0 ;; esac
	return 1
}
img_mounted() { grep -q "^[^ ]* $IMG tmpfs " "$MOUNTS"; }

real_card() { get "$SYS/mmcblk1/size" && [ "$GOT" != 0 ]; }

free_ram() {  # <MiB>: they fit, with the reserve
	local a
	a=$(sed -n 's/^MemAvailable: *\([0-9]*\) kB$/\1/p' "$MEMINFO")
	[ -n "$a" ] && [ $((a / 1024)) -ge $(($1 + RESERVE)) ]
}

good_lease() { case $1 in '' | *[!0-9]* | 0* | ??????*) refuse "a lease is 1 to 99999 seconds" ;; esac; }
set_lease() {
	good_lease "$1"
	up
	echo $((UP + $1)) > "$F/lease.new" && mv -f "$F/lease.new" "$F/lease"
}

### open
v_open() {
	good_lease "$1"
	[ ! -e "$F" ] && [ ! -L "$F" ] || refuse "$F is already there"
	grep -q '^S2_FAKE=' "$LIBEXEC/slot2.sh" 2>/dev/null || refuse "the image has no test switch"
	real_card && refuse "there is a card in slot 2: take it out first"
	mounted && refuse "$STORAGE2 is in use"
	[ -p "$CARD/cmd" ] || refuse "lume-card is not running"
	case $(key slot2) in absent | gone) ;; *) refuse "slot2 is '$(key slot2)', not absent" ;; esac
	free_ram 64 || refuse "not enough free RAM"
	# nothing of the test goes there, but the logs and the saves of the console need room meanwhile
	[ "$(df -Pk "$STORAGE" | awk 'END { print int($4 / 1024) }')" -ge 128 ] || refuse "card 1 has less than 128 MiB free"
	mkdir -m 0700 "$F" || refuse "$F cannot be made"
	SESSION=$(hexdump -n 8 -v -e '/1 "%02x"' /dev/urandom)
	echo "$SESSION" > "$F/session"
	set_lease "$1"
	mkdir -m 0700 "$IMG" && $MOUNT -t tmpfs -o size=4k,mode=0700,nosuid,nodev,noexec card2-fake "$IMG" && img_mounted ||
		die "no room in RAM for the card"
	# a page of the file system is always taken: with size=4k nothing else can be written
	head -c 4096 /dev/zero > "$IMG/page" || die "no page"
	( trap '' HUP; guard ) > /dev/null 2>&1 < /dev/null 9>&- &
	wake
	say "open: session $SESSION"
}

# guard: cleans up when no command came for the lease (the PC, or the cable, went away)
guard() {
	while sleep "$GUARD_STEP"; do
		get "$F/session" && [ "$GOT" = "$SESSION" ] || return 0
		get "$F/lease" || continue
		LEASE=$GOT
		up
		[ "$UP" -ge "$LEASE" ] || continue
		logger -t lume "card2-fake: no command for too long: cleaning up" 2>/dev/null
		( exec 9>> "$F/lock"; flock -xn 9 && v_clean )
	done
}

### the card
le32() { printf "\\$(printf %03o $(($1 & 255)))\\$(printf %03o $(($1 >> 8 & 255)))\\$(printf %03o $(($1 >> 16 & 255)))\\$(printf %03o $(($1 >> 24 & 255)))"; }
at() { dd of="$IMAGE" bs=1 seek="$1" conv=notrunc 2>/dev/null; }
part() {  # <n> <type in octal> <first sector> <sectors>
	{ printf "\\000\\376\\377\\377\\$2\\376\\377\\377"; le32 "$3"; le32 "$4"; } | at $((446 + ($1 - 1) * 16))
}

# room <MiB>: how much the cards in RAM may take; 0: nothing more
room() {
	if [ "$1" = 0 ]; then set -- 4k; else set -- $(($1 * 1024 + 4))k; fi
	$MOUNT -o "remount,size=$1" "$IMG"
}

# attach [-r]: always with -P: the partitions, and the `blockdev --rereadpt` of slot2 after a sleep and
# of card2, which a loop device without it refuses
attach() {
	local n
	LOOP=$($LOSETUP -f) && LOOP=${LOOP##*/} || die "no free loop device"
	case ${LOOP#loop} in '' | *[!0-9]*) die "'$LOOP' is no loop device" ;; esac
	$LOSETUP ${1:-} -P "$DEV/$LOOP" "$IMAGE" || die "the loop device cannot be attached"
	n=$LOOP
	our_loop && [ "$LOOP $BACK" = "$n $IMAGE" ] || die "$n is not the loop device of the card"
	is '%F %t:%T' "$DEV/$LOOP" "block special file 7:$(printf %x "${LOOP#loop}")" || die "$DEV/$LOOP is no loop device"
}

detach() {
	our_loop || return 0
	$LOSETUP -d "$DEV/$LOOP" 2>/dev/null
	wait_for no_loop
}

name_it() {  # the switch: the card is in the slot from here on
	echo "/dev/$LOOP" > "$F/switch.new" && chmod 0600 "$F/switch.new" && mv -f "$F/switch.new" "$F/switch" ||
		die "the switch cannot be written"
	wake
}

# drop_cards: the files of the cards this tool made, by the names it wrote down
drop_cards() {
	local id
	[ -f "$F/made" ] || return 0
	while read -r id; do
		case $id in *[!0-9a-f]*) continue ;; esac
		[ ${#id} = 16 ] && rm -f "$IMG/card-$id.img" "$F/kept-$id.img"
	done < "$F/made"
	rm -f "$F/made" "$F/card"
}

slot_free() {
	mounted && refuse "$STORAGE2 is in use: pull the card first"
	our_loop && refuse "there is a card in the slot: pull it first"
	# the service is done with the one before
	wait_for 'case $(key slot2) in absent | gone) true ;; *) false ;; esac' || refuse "slot2 is '$(key slot2)', not absent"
}

v_card() {
	local kind=$1 mib=$2 ram=$3 id=$4 sec min=34 p
	case $mib$ram in *[!0-9]*) refuse "sizes are in MiB" ;; esac
	[ "$kind" != lume ] || min=100
	[ "$mib" -ge "$min" ] && [ "$mib" -le 65536 ] || refuse "a card of this kind has $min to 65536 MiB"
	[ "$ram" -ge 1 ] && [ "$ram" -le "$mib" ] || refuse "the RAM of the card is 1 MiB to its size"
	[ ${#id} = 16 ] || refuse "the id has 16 digits"
	case $id in *[!0-9a-f]*) refuse "the id has 16 digits" ;; esac
	case $kind in exfat | fat32 | lume | dirty | other | unreadable | readonly) ;; *) refuse "no kind '$kind'" ;; esac
	slot_free
	rm -f "$F/switch"
	drop_cards
	free_ram "$ram" || refuse "not enough free RAM for $ram MiB"
	IMAGE=$IMG/card-$id.img
	[ ! -e "$IMAGE" ] && [ ! -L "$IMAGE" ] || refuse "$IMAGE is already there"
	room "$ram" || die "no room in RAM"
	echo "$id" > "$F/made"
	( set -C; : > "$IMAGE" ) 2>/dev/null || die "$IMAGE cannot be made"
	truncate -s "${mib}M" "$IMAGE" || die "$IMAGE cannot be made"
	sec=$((mib * 2048 - 2048))
	case $kind in
	other) printf 'another format' | at 0 ;;
	lume)
		printf '2MUL' | at 440
		part 1 014 2048 81920
		part 2 007 83968 $((mib * 2048 - 83968))
		;;
	fat32) printf 'FAKE' | at 440; part 1 014 2048 $sec ;;
	*) printf 'FAKE' | at 440; part 1 007 2048 $sec ;;
	esac
	if [ "$kind" != other ]; then
		printf '\125\252' | at 510
		attach
		p=$DEV/${LOOP}p1
		[ "$kind" != lume ] || p=$DEV/${LOOP}p2
		wait_for "[ -e '$p' ]" || die "the partitions did not appear"
		case $kind in
		fat32) $MKFS_VFAT -n GAMES "$p" ;;
		lume) $MKFS_VFAT -n BOOT "$DEV/${LOOP}p1" && mkfs.exfat -L ROMS "$p" ;;
		*) mkfs.exfat -L GAMES "$p" ;;
		esac > /dev/null 2>&1 || die "the card cannot be formatted"
		sync
		$BLOCKDEV --flushbufs "$DEV/$LOOP" 2>/dev/null
		detach || die "the loop device stays in use"
	fi
	# VolumeFlags of the exFAT, as a console that lost its power leaves it
	[ "$kind" != dirty ] || printf '\002' | at $((1048576 + 106))
	if [ "$kind" = readonly ]; then attach -r; else attach; fi
	[ "$kind" != unreadable ] || cut_off
	echo "$id $kind" > "$F/card"
	name_it
	say "card: $kind, $mib MiB, $LOOP"
}

# cut_off: from here on every read and write of the card fails: its file is empty, and the RAM file
# system it is in takes nothing more. A write of the loop device on its way may make the file grow
# between the two, so it is tried until both hold
cut_off() {
	local n=0
	rm -f "$F/room"   # `nowrite` gives no room back from here on
	while :; do
		truncate -s 0 "$IMAGE" && room 0 2>/dev/null && [ ! -s "$IMAGE" ] && return 0
		n=$((n + 1))
		[ $n -lt 200 ] || die "the card still answers"
	done
}

the_card() {  # the card in the slot: LOOP, IMAGE, ID
	our_loop || refuse "there is no card in the slot"
	IMAGE=$BACK ID=${BACK##*/card-} ID=${ID%.img}
	is '%F' "$IMAGE" "regular file" || is '%F' "$IMAGE" "regular empty file" || die "the file of the card is gone"
}

# take_out [keep]: as a card pulled out. Without the wake of the service, which udev does for a real one
take_out() {
	local was=cut
	the_card
	if ours_mounted; then
		if [ "${1:-}" = keep ]; then
			free_ram $(($(wc -c < "$IMAGE") / 1048576)) || refuse "not enough free RAM to keep a copy"
			[ ! -e "$F/kept-$ID.img" ] || refuse "there is already a copy of this card"
			cp "$IMAGE" "$F/kept-$ID.img" || die "no copy of the card"
			was=kept
		fi
		cut_off
		$LOSETUP -c "$DEV/$LOOP" || die "the size of the card did not change"
		get "$SYS/$LOOP/size" && [ "$GOT" = 0 ] || die "the card still has a size"
	elif [ -s "$IMAGE" ]; then
		was=whole   # nobody uses it: only the device goes, what is on it stays
	fi
	echo "$was" > "$F/out"
	# in use: the kernel lets it go when the last user does
	$LOSETUP -d "$DEV/$LOOP" 2>/dev/null
	return 0
}

v_pull() {
	take_out "${1:-}"
	wake
	say "pulled ($(cat "$F/out"))"
}

v_fail() {
	ours_mounted || refuse "the card is not in use"
	the_card
	cut_off
	say "the card fails: every read and write of it"
}

# nowrite: the RAM file system takes no page more, so what goes to a place of the card never written
# before is lost, and the rest works. The card is good again when the system noted the loss
v_nowrite() {
	local all used rest n=0
	ours_mounted || refuse "the card is not in use"
	the_card
	[ ! -f "$F/room" ] || refuse "it already loses what is written"
	[ ! -e "$WORK2/unsaved" ] || refuse "a lost write is already noted"
	SESSION=$(cat "$F/session")
	read -r all used rest <<-EOF
		$(df -Pk "$IMG" | awk 'END { print $2, $3 }')
	EOF
	echo "$all" > "$F/room"
	# a write on its way takes a page between the two
	until $MOUNT -o "remount,size=${used}k" "$IMG" 2>/dev/null; do
		n=$((n + 1))
		[ $n -lt 50 ] || die "the room of the card cannot be cut"
		used=$(df -Pk "$IMG" | awk 'END { print $3 }')
	done
	( trap '' HUP; recover ) > /dev/null 2>&1 < /dev/null 9>&- &
	say "the card loses what is written, until the system notes it"
}
recover() {
	while [ -f "$F/room" ] && get "$F/session" && [ "$GOT" = "$SESSION" ]; do
		if [ ! -e "$WORK2/unsaved" ]; then sleep 0.1; continue; fi
		exec 9>> "$F/lock"
		flock -x 9
		get "$F/room" && $MOUNT -o "remount,size=${GOT}k" "$IMG" && rm -f "$F/room"
		return
	done
}

v_back() {
	local mib
	slot_free
	get "$F/card" || refuse "no card was made"
	ID=${GOT%% *} IMAGE=$IMG/card-${GOT%% *}.img
	get "$F/out" || refuse "the card did not come out"
	case $GOT in
	kept)
		mib=$((($(wc -c < "$F/kept-$ID.img") + 1048575) / 1048576))
		free_ram "$mib" || refuse "not enough free RAM"
		rm -f "$IMAGE"
		room "$mib" || die "no room in RAM"
		( set -C; cat "$F/kept-$ID.img" > "$IMAGE" ) || die "the copy cannot be put back"
		rm -f "$F/kept-$ID.img"
		;;
	whole) ;;
	*) refuse "what was on the card is gone: pull it with keep" ;;
	esac
	rm -f "$F/out"
	attach
	name_it
	say "back: $LOOP"
}

### pulled out while the console sleeps
v_arm() {
	the_card
	ours_mounted || refuse "the card is not in use"
	[ -f "$SLEEP_STATE" ] || refuse "lume-sleep is not running"
	get "$SUSPENDS" || refuse "the kernel does not count its suspensions"
	SO_FAR=$GOT
	[ ! -f "$F/armed" ] || refuse "already armed"
	rm -f "$F/pulled"
	SESSION=$(cat "$F/session")
	echo "$SESSION" > "$F/armed"
	( trap '' HUP; asleep "$SO_FAR" "${1:-}" ) > /dev/null 2>&1 < /dev/null 9>&- &
	say "armed: the next suspension pulls the card"
}
phase() { sed -n 's/^phase //p' "$SLEEP_STATE" 2>/dev/null; }
# asleep <suspensions so far> [keep]: lume-sleep says `suspended` after it read the card for the last
# time and right before the kernel sleeps
asleep() {
	local k v p
	while get "$F/armed" && [ "$GOT" = "$SESSION" ]; do
		p=
		while read -r k v; do [ "$k" != phase ] || p=$v; done < "$SLEEP_STATE"
		if [ "$p" != suspended ]; then sleep 0.02; continue; fi
		( take_out "${2:-}" ) 2> "$F/pulled.err"
		if [ $? != 0 ]; then
			echo "not pulled: $(cat "$F/pulled.err")" > "$F/pulled"
		elif get "$SUSPENDS" && [ "$GOT" = "$1" ]; then
			echo "pulled right before the sleep" > "$F/pulled"
		else
			echo "pulled after the wake (too late: do it again)" > "$F/pulled"
		fi
		rm -f "$F/armed" "$F/pulled.err"
		wait_for '[ "$(phase)" != suspended ]' 6000
		wake
		return
	done
}

### what is on the card
on_card() {
	ours_mounted || refuse "the card of the test is not in use"
	[ "$(key slot2)" = ready ] || refuse "slot2 is '$(key slot2)', not ready"
	case $1 in '' | *[!a-z0-9_-]*) refuse "no system '$1'" ;; esac
	[ -f "$CARD/use/copy" ] || refuse "no lock file copy"
	exec 5< "$CARD/use/copy"
	flock -sn 5 || refuse "the card is being released"
	mkdir -p "$STORAGE2/roms/$1" || die "roms/$1 cannot be made"
}
to_card() {  # <file> <system> <name>
	[ ! -e "$STORAGE2/roms/$2/$3" ] || refuse "the card already has it"
	cp "$1" "$STORAGE2/roms/$2/$3" && sync -f "$STORAGE2/roms/$2/$3" || die "the file cannot be copied to the card"
	[ ! -x "$LIBEXEC/index-card2" ] || "$LIBEXEC/index-card2" scan 5>&- 9>&-
	say "copied to roms/$2 of the card"
}
v_put() {
	case $2 in '' | .* | */*) refuse "a file name" ;; esac
	[ -f "$F/upload" ] || refuse "nothing was sent"
	on_card "$1"
	to_card "$F/upload" "$1" "$2"
	rm -f "$F/upload"
}
v_dup() {
	local f
	case $2 in '' | 0* | *[!0-9]*) refuse "the number of a game" ;; esac
	on_card "$1"
	f=$(find "$STORAGE/roms/$1" -maxdepth 1 -type f ! -name '.*' ! -name '*.xml' ! -name '*.txt' ! -name '*.prev' 2>/dev/null | sort | sed -n "$2p")
	[ -n "$f" ] || refuse "card 1 has no game $2 there"
	to_card "$f" "$1" "${f##*/}"
}

v_ask() {
	case $1 in eject-card2 | mount-card2 | build-card2 | format-card2) ;; *) refuse "no request '$1'" ;; esac
	[ -p "$CARD/cmd" ] || refuse "lume-card is not running"
	{ echo "$1" >&4; } 4<> "$CARD/cmd"
	say "asked: $1"
}

count() { find "$STORAGE2/$1" -type f 2>/dev/null | wc -l; }
v_state() {
	grep -E '^(slot2|card2|eject-card2|mount-card2|format-card2)' "$CARD/state" 2>/dev/null
	if our_loop; then say "loop $LOOP $(cat "$SYS/$LOOP/size" 2>/dev/null) sectors"; else say "loop none"; fi
	if ours_mounted; then
		say "mounted $(grep " $STORAGE2 " "$MOUNTS" | cut -d' ' -f1,3,4 | cut -d, -f1)"
		say "files roms $(count roms) saves $(count saves) states $(count states)"
	elif mounted; then
		say "mounted NOT BY THE TEST"
	else
		say "mounted none"
	fi
	[ ! -f "$F/armed" ] || say "armed yes"
	[ ! -f "$F/room" ] || say "nowrite yes"
	[ ! -f "$F/pulled" ] || say "suspension $(cat "$F/pulled")"
	return 0
}
v_log() {  # the events of card 2: they have no game name
	cat /storage/logs/events.log /run/lume/logs/events.pending 2>/dev/null | grep ' card [A-Z]* card2: ' | tail -n 30
	return 0
}

### the end
# clean: only what this tool made, whatever point it was stopped at; again when something is still held
v_clean() {
	[ -e "$F" ] || [ -L "$F" ] || { say "clean: nothing to do"; return 0; }
	if ! ours; then
		# stopped right after the mkdir: an empty folder goes, anything else is not of this tool
		rmdir "$F" 2>/dev/null && { say "clean"; return 0; }
		die "$F was not made by this tool: nothing was touched"
	fi
	rm -f "$F/armed" "$F/room"
	# a card being written: it comes out first, and the writer ends by itself
	if get "$CARD2_PID" && kill -0 "$GOT" 2>/dev/null; then
		PID=$GOT
		! our_loop || ( take_out )
		wait_for '! kill -0 $PID 2>/dev/null' 1200 || die "card2 is still writing"
	fi
	if ours_mounted; then
		if [ -p "$CARD/cmd" ] && [ "$(key slot2)" = ready ]; then
			{ echo eject-card2 >&4; } 4<> "$CARD/cmd"
			wait_for 'free_mnt || case $(key eject-card2) in fail*) true ;; *) false ;; esac' 300
		fi
		if ours_mounted; then
			# in use: as a card that is pulled out, which ends its game
			( take_out )
			wake
			wait_for free_mnt 300
		fi
		# no service to do it. The device was seen to be ours just now
		! ours_mounted || $UMOUNT "$STORAGE2" 2>/dev/null || $UMOUNT -l "$STORAGE2"
		! ours_mounted || die "$STORAGE2 is still mounted"
	fi
	detach || die "$LOOP is still in use: a program holds a file of the card"
	rm -f "$F/switch" "$F/switch.new"
	drop_cards
	if img_mounted; then
		rm -f "$IMG/page"
		$UMOUNT "$IMG" || die "$IMG cannot be unmounted"
	fi
	[ ! -d "$IMG" ] || rmdir "$IMG" || die "something else is in $IMG"
	rm -f "$F/upload" "$F/out" "$F/pulled" "$F/pulled.err" "$F/lease" "$F/lease.new" "$F/lock"
	# the session last: until then a second clean knows the folder
	SESSION_WAS=$(cat "$F/session")
	rm -f "$F/session"
	rmdir "$F" || { echo "$SESSION_WAS" > "$F/session"; die "something else is in $F"; }
	wake
	say "clean"
}

main() {
	local verb=${1:-}
	[ $# = 0 ] || shift
	case $verb in
	open) [ $# = 1 ] || refuse "open <lease>"; v_open "$1"; return ;;
	clean) ours || { v_clean; return; } ;;
	state) v_state; return ;;
	log) v_log; return ;;
	card | pull | back | fail | nowrite | arm | put | dup | ask | lease) need ;;
	*) refuse "no verb '$verb'" ;;
	esac
	# one command at a time; the guard and a command cut short may still be at work
	exec 9>> "$F/lock"
	wait_for 'flock -xn 9' 1500 || die "another command is running"
	[ "$verb" = clean ] || need
	case $verb in
	card) [ $# = 4 ] || refuse "card <kind> <MiB> <RAM MiB> <id>" ;;
	put | dup) [ $# = 2 ] || refuse "$verb needs two words" ;;
	ask | lease) [ $# = 1 ] || refuse "$verb needs one word" ;;
	esac
	case $verb in lease) set_lease "$1"; say "lease $1 s" ;; *) "v_$verb" "$@" ;; esac
}
main "$@" < /dev/null
exit
