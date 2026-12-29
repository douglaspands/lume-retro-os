# Card 2: which device it is, who uses it, and commands that may hang on a bad card (openspec
# second-card D11, D20; docs/SERVICOS.md, section 9). Sourced after lib.sh by slot2, card2, card
# and card-event. Nothing here writes to a card.
#
# s2_identify is the ONLY way to say "this device is card 2": mounting, installing and formatting
# all go through it, and through s2_same right before they write.
#
# Environment for the tests (root's only: the service is started by OpenRC, never by the user):
# CARD_DIR, CARD_PARTS, CARD_DEV, CARD2_SYS, CARD2_BOOT, CARD_MOUNTS, CARD_STORAGE, CARD_STORAGE2,
# SLOT2_WORK, SLOT2_PROC.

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
	{ read -r CID < "$S2_SYS/$1/device/cid"; } 2>/dev/null
	[ ${#CID} = 32 ] || return 1
	case $CID in *[!0-9a-f]*) return 1 ;; *[!0]*) return 0 ;; esac
	return 1
}

# s2_present: a disk with a size in slot 2; S2_BYTES, and S2_KEY = "<CID> <diskseq>". The kernel
# gives each disk that appears a new diskseq, so the same card put back is another key.
s2_present() {
	local n= seq=
	S2_BYTES= S2_KEY=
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
# them. $S2_WORK/late names it while it runs (s2_late). Its output is $S2_WORK/out.
s2_limited() {
	local n=$(($1 * 20)) rc=124 f="$S2_WORK/rc.$$"
	shift
	rm -f "$f"
	(
		"$@"
		echo $? > "$f.new"
		mv -f "$f.new" "$f"
	) > "$S2_WORK/out" 2>&1 < /dev/null 3>&- 5>&- 6>&- 7>&- 8>&- 9>&- &
	echo "$! $f" > "$S2_WORK/late"
	while [ ! -e "$f" ] && [ "$n" -gt 0 ]; do
		sleep 0.05
		n=$((n - 1))
	done
	[ -e "$f" ] || return 124
	read -r rc < "$f"
	rm -f "$f" "$S2_WORK/late"
	return "$rc"
}

# s2_late: a command that did not return in its time is still running
s2_late() {
	local pid= f=
	{ read -r pid f < "$S2_WORK/late"; } 2>/dev/null
	[ -n "$pid" ] || return 1
	[ ! -e "$f" ] && kill -0 "$pid" 2>/dev/null && return 0
	rm -f "$S2_WORK/late" "$f"
	return 1
}

# s2_wake: an empty line on the FIFO of the service, which then looks at the slot
s2_wake() {
	[ -p "$CARD_DIR/cmd" ] || return 0
	{ echo >&4; } 4<> "$CARD_DIR/cmd"
}
