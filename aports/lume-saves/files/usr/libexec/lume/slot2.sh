# Card 2: which device it is, who uses it, and commands that may hang on a bad card (openspec
# second-card D11, D20; docs/SERVICOS.md, section 9). Sourced after lib.sh by slot2, card2, card
# and card-event. Nothing here writes to a card.
#
# s2_identify is the ONLY way to say "this device is card 2": mounting, installing and formatting
# all go through it, and through s2_same right before they write.
#
# Environment for the tests (root's only: the service is started by OpenRC, never by the user):
# CARD_DIR, CARD_PARTS, CARD_DEV, CARD2_SYS, CARD2_BOOT, CARD_MOUNTS, CARD_STORAGE, CARD_STORAGE2,
# SLOT2_WORK, SLOT2_PROC, SLOT2_FAKE, SLOT2_STAT.

CARD_DIR=${CARD_DIR:-$LUME_RUN/card}
CARD_PARTS=${CARD_PARTS:-$LUME_RUN/card-work}
S2_DEVDIR=${CARD_DEV:-/dev}
S2_SYS=${CARD2_SYS:-/sys/class/block}
S2_BOOT=${CARD2_BOOT:-/boot}
S2_STORAGE=${CARD_STORAGE:-/storage}
S2_MNT=${CARD_STORAGE2:-/storage2}
S2_MOUNTS=${CARD_MOUNTS:-/proc/mounts}
S2_PROC=${SLOT2_PROC:-/proc}
# root only, and never removed: the lock in it must stay the same file while a worker lives
S2_WORK=${SLOT2_WORK:-$LUME_RUN/card-slot2}
# The name only says where to look (mmc1 of both device trees, SLOT2_DISK of cardreq.rs); that the
# disk there is not the system card is decided by s2_identify, never by the name.
S2_NAME=mmcblk1
S2_REAL=$S2_NAME
# the disk signature (as in the sector) of a card whose format did not end (card2 format): never mounted
S2_UNFINISHED=464d5432

# The test switch (D22; docs/SERVICOS.md 9.6): the folder $S2_FAKE, in RAM and never in the image. It
# can only take the slot away: while it is there, in whatever form, the disk of slot 2 is not looked at
# at all, and card 2 is the loop device its file `switch` names, or nothing. That loop must be backed
# by a file of the folder's own img/, whose name gives it a CID that no card has.
S2_FAKE=${SLOT2_FAKE:-$LUME_RUN/card2-fake}
S2_STAT=${SLOT2_STAT:-stat}

_s2_is() { [ "$($S2_STAT -c "$1" "$2" 2>/dev/null)" = "$3" ]; }   # <format> <path> <text>; no link is followed

# s2_slot: the disk to look at in S2_SLOT. S2_TEST is empty without the switch, else what it says
s2_slot() {
	S2_SLOT=$S2_REAL S2_TEST= S2_CID=
	[ -e "$S2_FAKE" ] || [ -L "$S2_FAKE" ] || return 0
	S2_SLOT=none
	_s2_switch || return 0
	S2_SLOT=$S2_TEST
}
_s2_switch() {
	local n= back= dev= id f="$S2_FAKE/switch"
	S2_TEST="no card: the folder is not root's alone"
	_s2_is '%F %u:%g %a' "$S2_FAKE" "directory 0:0 700" || return 1
	S2_TEST="no card"
	[ -e "$f" ] || [ -L "$f" ] || return 1
	S2_TEST="no card: not one exact /dev/loopN, or not root's alone"
	{ IFS= read -r n < "$f"; } 2>/dev/null
	_s2_is '%F %u:%g %a %h %s' "$f" "regular file 0:0 600 1 $((${#n} + 1))" || return 1
	case $n in /dev/loop[0-9]*) n=${n#/dev/loop} ;; *) return 1 ;; esac
	case $n in *[!0-9]* | 0?* | ???????*) return 1 ;; esac
	S2_TEST="no card: loop$n is no loop device of the kernel"
	{ read -r dev < "$S2_SYS/loop$n/dev"; } 2>/dev/null
	[ "$dev" = "7:$n" ] && _s2_is '%F %t:%T' "$S2_DEVDIR/loop$n" "block special file 7:$(printf %x "$n")" || return 1
	S2_TEST="no card: loop$n is not backed by a card of the test"
	{ IFS= read -r back < "$S2_SYS/loop$n/loop/backing_file"; } 2>/dev/null
	id=${back#"$S2_FAKE/img/card-"}
	id=${id%.img}
	[ "$back" = "$S2_FAKE/img/card-$id.img" ] && [ ${#id} = 16 ] || return 1
	case $id in *[!0-9a-f]*) return 1 ;; esac
	_s2_is '%F %u:%g %a' "$S2_FAKE/img" "directory 0:0 700" || return 1
	_s2_is '%F %u:%g %a %h' "$back" "regular file 0:0 600 1" ||
		_s2_is '%F %u:%g %a %h' "$back" "regular empty file 0:0 600 1" || return 1
	S2_CID=4c554d4546414b45$id   # "LUMEFAKE"
	S2_TEST=loop$n
}

s2_slot
[ -z "$S2_TEST" ] || S2_NAME=$S2_SLOT
S2_DEV=$S2_DEVDIR/$S2_NAME

byte_at() { dd if="$1" bs=1 skip="$2" count=1 2>/dev/null | hexdump -v -e '/1 "%u"'; }

# disk_of <device of the mount table>: the name of its disk in DISK, as sysfs says it
disk_of() {
	local n=${1##*/} p
	DISK=
	[ -n "$n" ] && [ -d "$S2_SYS/$n" ] || return 1
	if [ -e "$S2_SYS/$n/partition" ]; then
		p=$(readlink -f "$S2_SYS/$n")
		p=${p%/*}
		n=${p##*/}
	fi
	[ -d "$S2_SYS/$n" ] && DISK=$n
}

# cid_of <disk>: its factory identifier in CID; fails when it cannot be read or is none
cid_of() {
	CID=
	if [ -n "$S2_CID" ] && [ "$1" = "$S2_SLOT" ]; then
		CID=$S2_CID   # the loop of the test switch
	else
		{ read -r CID < "$S2_SYS/$1/device/cid"; } 2>/dev/null
	fi
	[ ${#CID} = 32 ] || return 1
	case $CID in *[!0-9a-f]*) return 1 ;; *[!0]*) return 0 ;; esac
	return 1
}

# s2_present: a disk with a size in slot 2; S2_BYTES, and S2_KEY = "<CID> <diskseq>". The kernel
# gives each disk that appears a new diskseq, so the same card put back is another key.
s2_present() {
	local n= seq=
	S2_BYTES= S2_KEY=
	# the switch as it was when this job began, or there is no card: S2_NAME never changes in a job
	s2_slot
	[ "$S2_SLOT" = "$S2_NAME" ] && [ "$S2_SLOT" != none ] || return 1
	{ read -r n < "$S2_SYS/$S2_NAME/size"; } 2>/dev/null
	case $n in '' | *[!0-9]* | 0) return 1 ;; esac
	{ read -r seq < "$S2_SYS/$S2_NAME/diskseq"; } 2>/dev/null
	cid_of "$S2_NAME"
	S2_BYTES=$((n * 512)) S2_KEY="$CID $seq"
}

# s2_same <key>: the disk in slot 2 is still the one of that key
s2_same() { s2_present && [ "$S2_KEY" = "$1" ]; }

_s2_no() { S2_WHY=$1 S2_TEXT=$2; }

# s2_identify: success when the disk in slot 2 may be used as card 2 (D20). Reads only. Otherwise
# S2_WHY is the reason (docs/SERVICOS.md 9.1) and S2_TEXT says it for the log. When in doubt it
# refuses. The signature and the label never refuse: "Install on card 2" copies the system's.
s2_identify() {
	local dev mnt rest disks= storage= boot= other= type= d
	S2_WHY= S2_TEXT=
	s2_present || { _s2_no nocard "no card in slot 2"; return 1; }
	while read -r dev mnt rest; do
		case $mnt in
		"$S2_STORAGE" | "$S2_BOOT")
			disk_of "$dev" || { _s2_no other "the disk of $mnt is unknown ($dev)"; return 1; }
			disks="$disks $DISK"
			if [ "$mnt" = "$S2_BOOT" ]; then boot=1; else storage=1; fi
			;;
		"$S2_MNT") ;;
		*)
			case ${dev##*/} in "$S2_NAME" | "$S2_NAME"p[0-9]*) other=$mnt ;; esac
			;;
		esac
	done < "$S2_MOUNTS"
	for d in $disks; do
		[ "$d" != "$S2_NAME" ] || { _s2_no system "slot 2 is the system card"; return 1; }
	done
	[ "$storage$boot" = 11 ] ||   # both of them
		{ _s2_no other "the system card was not found ($S2_STORAGE and $S2_BOOT)"; return 1; }
	[ -z "$other" ] || { _s2_no mounted "card 2 is mounted at $other"; return 1; }
	{ read -r type < "$S2_SYS/$S2_NAME/device/type"; } 2>/dev/null
	[ -z "$S2_CID" ] || type=SD   # the loop of the test switch
	[ "$type" = SD ] || { _s2_no notsd "slot 2 holds no SD card (${type:-type unknown})"; return 1; }
	for d in $disks; do
		cid_of "$d" || { _s2_no other "the CID of the system card cannot be read"; return 1; }
		[ "$CID" != "${S2_KEY% *}" ] || { _s2_no samecid "card 2 has the CID of the system card"; return 1; }
	done
	cid_of "$S2_NAME" || { _s2_no read "the CID of card 2 cannot be read"; return 1; }
	return 0
}

# s2_mounted: something is mounted at /storage2; its device in M_DEV, its file
# system in M_FS, its options in M_OPTS
s2_mounted() {
	local dev mnt fs opts rest
	M_DEV= M_FS= M_OPTS=
	while read -r dev mnt fs opts rest; do
		[ "$mnt" = "$S2_MNT" ] && M_DEV=$dev M_FS=$fs M_OPTS=$opts
	done < "$S2_MOUNTS"
	[ -n "$M_DEV" ]
}

# s2_lock_users: the three locks of who uses card 2 (9.3), exclusive, without waiting, on fds 5 to
# 7. A lock that does not come is the reason, in S2_WHY, and none is kept.
s2_lock_users() {
	local u
	for u in game copy pc; do
		# opening a missing one would make it: without it nobody can say the card is free
		[ -f "$CARD_DIR/use/$u" ] || { _s2_no other "no lock file $u"; s2_unlock_users; return 1; }
		case $u in
		game) exec 5<> "$CARD_DIR/use/$u" && flock -xn 5 ;;
		copy) exec 6<> "$CARD_DIR/use/$u" && flock -xn 6 ;;
		pc) exec 7<> "$CARD_DIR/use/$u" && flock -xn 7 ;;
		esac || { _s2_no $u "card 2 is in use: $u"; s2_unlock_users; return 1; }
	done
}
s2_unlock_users() { exec 5>&- 6>&- 7>&-; }

# s2_limited <seconds> <command...>: runs it and gives its exit code, or 124 when it has not
# returned by then: a sync or an umount on a card that hangs cannot be killed. It runs in the
# background WITHOUT the locks and the FIFO (fds 3 and 5 to 9), so one that hangs keeps none of
# them. A line of $S2_WORK/late names it while it runs (s2_late). Its output is $S2_WORK/out. One that
# comes back late has its own files: it is never taken for the command that runs after it.
# With S2_STILL set (the console ends, and what is cut is lost), a card that is only slow has more
# time: past the limit, the command is given up after S2_STILL seconds in which the disk moved no
# data, or after 10 minutes.
s2_limited() {
	local n=$(($1 * 20)) rc=124 f moved more=12000
	S2_N=$((${S2_N:-0} + 1))
	f="$S2_WORK/rc.$$.$S2_N"
	shift
	rm -f "$f" "$f.hung" "$S2_WORK/out"
	(
		"$@"
		echo $? > "$f.new"
		mv -f "$f.new" "$f"
	) > "$S2_WORK/out" 2>&1 < /dev/null 3>&- 5>&- 6>&- 7>&- 8>&- 9>&- &
	echo "$! $f" >> "$S2_WORK/late"
	s2_moved
	moved=$S2_MOVED
	while [ ! -e "$f" ] && [ "$n" -gt 0 ]; do
		sleep 0.05
		n=$((n - 1))
		[ "$n" = 0 ] && [ -n "${S2_STILL:-}" ] && [ "$more" -gt 0 ] || continue
		s2_moved
		[ "$S2_MOVED" != "$moved" ] || continue
		moved=$S2_MOVED n=$((S2_STILL * 20))
		more=$((more - n))
	done
	[ -e "$f" ] || { : > "$f.hung"; return 124; }
	read -r rc < "$f"
	s2_late || :   # forgets this one, unless one before it still runs
	return "$rc"
}

# s2_moved: the sectors that the disk has read and written, in S2_MOVED. Not its times: those go on
# with a request that hangs
s2_moved() {
	local r= w= x
	{ read -r x x r x x x w x < "$S2_SYS/$S2_NAME/stat"; } 2>/dev/null
	S2_MOVED="$r $w"
}

# s2_late: a command that did not return in its time is still running. When none is, their files go
s2_late() {
	local pid f all=
	[ -e "$S2_WORK/late" ] || return 1
	while read -r pid f; do
		[ -e "$f" ] || ! kill -0 "$pid" 2>/dev/null || return 0
		all="$all $f $f.hung"
	done 2>/dev/null < "$S2_WORK/late"
	rm -f "$S2_WORK/late" $all
	return 1
}

# s2_hung: one that is past its time is still running. One within it only works
s2_hung() {
	local pid f
	while read -r pid f; do
		[ -e "$f.hung" ] && [ ! -e "$f" ] && kill -0 "$pid" 2>/dev/null && return 0
	done 2>/dev/null < "$S2_WORK/late"
	return 1
}

# s2_wake: an empty line on the FIFO of the service, which then looks at the slot
s2_wake() {
	[ -p "$CARD_DIR/cmd" ] || return 0
	{ echo >&4; } 4<> "$CARD_DIR/cmd"
}
