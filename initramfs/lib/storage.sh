# Games partition logic (D6), shared by the init and the tests.
# Works on a real disk (/dev/mmcblk0, /dev/vda) or on an image file: on files, the
# operations on a partition use a temporary copy that is then written back at the
# right offset.
#
# Core rule: an existing partition 2 is never formatted, recreated or resized. One exception, on
# the user's request only: roms_expand makes it larger.

SECTOR=512
ALIGN=2048          # partitions aligned to 1 MiB
MIN_ROMS=131072     # ROMS is only created with at least 64 MiB free
: "${TMPDIR:=/tmp}"

# Messages go to the kernel log, which ends up in the boot log and in the splash's console, and
# the kernel copies to its own consoles (the serial; on the vm the panel too) the ones below its
# console level (fast-boot D4). So the priority decides what a quiet serial shows, loglevel=5 of
# board/<console>/kernel.config: ERROR lines are errors (3) and warn is a warning (4), always
# shown; the rest is a notice (5), only shown in the verbose mode. Without a priority the kernel
# would take them all as warnings. Not on stderr too: /dev/console is that same serial. Only
# when the kernel log cannot be written does the line go to stderr. KMSG changes for the tests.
KMSG=${KMSG:-/dev/kmsg}
klog() {  # priority text
	{ [ -w "$KMSG" ] && echo "<$1>lume: $2" > "$KMSG"; } 2>/dev/null || echo "lume: $2" >&2
	return 0
}
log() {
	case "$*" in
	ERROR:*) klog 3 "$*" ;;
	*) klog 5 "$*" ;;
	esac
}
warn() { klog 4 "$*"; }

# The console level of the kernel: messages below $1 reach the serial. A write to /proc, no
# process; the other values of the file stay as they are. PRINTK changes for the tests.
PRINTK=${PRINTK:-/proc/sys/kernel/printk}
serial_level() { { echo "$1" > "$PRINTK"; } 2>/dev/null || dmesg -n "$1" 2>/dev/null; return 0; }

# The verbose mode (fast-boot D4): a file named "verbose" at the root of the BOOT mounted at $1
# makes the serial show every message of the log from here on. rc-tee and bootlog look for the
# same file by themselves in the real root.
SERIAL_VERBOSE=""
serial_mode() {
	[ -e "$1/verbose" ] || return 0
	SERIAL_VERBOSE=1
	serial_level 8
	log "verbose mode: the serial shows every message (BOOT/verbose)"
}
# The emergency shell: notices and up on the serial, the same in both modes
serial_rescue() { [ -n "$SERIAL_VERBOSE" ] || serial_level 6; }

# Block node of partition N (mmcblk0 -> mmcblk0p2, vda -> vda2).
part_node() {
	case "$1" in
	*[0-9]) echo "${1}p$2" ;;
	*) echo "$1$2" ;;
	esac
}

# The card the system boots from, by its MBR signature (P-119). Both consoles have a second
# card slot (mmc1), and a Lume card there carries the same signature as the system card, so
# slot 1 (mmcblk0, the mmc0 alias of both device trees) always wins: a match on another
# mmcblk is taken only once mmcblk0 exists, or after FIND_DISK_SLOT1_WAIT tries (0.1 s
# each) without it. Other disks (vda on the vm) are taken at once. The tests replace
# SYS_BLOCK, disk_present and disk_sig.
SYS_BLOCK=/sys/block
FIND_DISK_SLOT1_WAIT=30
disk_present() { [ -b "/dev/$1" ]; }
disk_sig() { dd if="/dev/$1" bs=1 skip=440 count=4 2>/dev/null | hexdump -e '1/4 "%08x"'; }
find_disk() {  # signature [tries so far] -> /dev/<disk>
	local want=$1 tries=${2:-0} d first=""
	for d in "$SYS_BLOCK"/*; do
		d=${d##*/}
		case "$d" in loop*|ram*|zram*|mmcblk*boot*|mmcblk*rpmb) continue ;; esac
		disk_present "$d" || continue
		[ "$(disk_sig "$d")" = "$want" ] || continue
		[ "$d" = mmcblk0 ] && { echo /dev/mmcblk0; return 0; }
		[ -n "$first" ] || first=$d
	done
	[ -n "$first" ] || return 1
	case "$first" in
	mmcblk*)
		[ -e "$SYS_BLOCK/mmcblk0" ] || [ "$tries" -ge "$FIND_DISK_SLOT1_WAIT" ] || return 1 ;;
	esac
	echo "/dev/$first"
}

disk_sectors() {
	if [ -b "$1" ]; then
		cat "/sys/class/block/$(basename "$1")/size"
	else
		echo $(( $(wc -c < "$1") / SECTOR ))
	fi
}

# Field (start|size|type) of partition N, read from the table by sfdisk.
part_field() {
	sfdisk -d "$1" 2>/dev/null | awk -v n="$2" -v f="$3" '
		/ : start=/ { i++; if (i == n) {
			gsub(/ /, ""); sub(/^[^:]*:/, "")
			k = split($0, kv, ",")
			for (j = 1; j <= k; j++) { split(kv[j], p, "="); if (p[1] == f) print p[2] }
		} }'
}

has_part() { [ -n "$(part_field "$1" "$2" start)" ]; }

# File system type from the boot sector of the partition that starts at $2. "usbc": the
# sector holds a USB Mass Storage command block ("USBC" signature) instead of data, the
# mark of a faulty USB card reader (14cd:125d) that wrote its commands into the card.
fs_type_at() {
	local oem fat32
	if [ "$(dd if="$1" bs=$SECTOR skip="$2" count=1 2>/dev/null | dd bs=1 count=4 2>/dev/null)" = USBC ]; then
		echo usbc
		return
	fi
	oem=$(dd if="$1" bs=$SECTOR skip="$2" count=1 2>/dev/null | dd bs=1 skip=3 count=8 2>/dev/null | tr -d '\000')
	fat32=$(dd if="$1" bs=$SECTOR skip="$2" count=1 2>/dev/null | dd bs=1 skip=82 count=8 2>/dev/null | tr -d '\000')
	case "$oem" in
	"EXFAT   ") echo exfat; return ;;
	"NTFS    ") echo ntfs; return ;;
	esac
	case "$fat32" in "FAT32   ") echo vfat; return ;; esac
	if [ -z "$(dd if="$1" bs=$SECTOR skip="$2" count=8 2>/dev/null | tr -d '\000')" ]; then
		echo empty
	else
		echo unknown
	fi
}

# First free aligned sector after partition 1.
free_start() {
	local s z
	s=$(part_field "$1" 1 start); z=$(part_field "$1" 1 size)
	echo $(( (s + z + ALIGN - 1) / ALIGN * ALIGN ))
}

# What to do with partition 2: create | check | usbc | foreign | nospace
decide_p2() {
	if ! has_part "$1" 2; then
		local start total
		start=$(free_start "$1"); total=$(disk_sectors "$1")
		if [ $(( total - start )) -ge $MIN_ROMS ]; then echo create; else echo nospace; fi
		return
	fi
	case "$(fs_type_at "$1" "$(part_field "$1" 2 start)")" in
	exfat) echo check ;;
	usbc) echo usbc ;;
	*) echo foreign ;;
	esac
}

# Run "$@ <path of partition N>" on the kernel node or on a copy (image file).
with_part() {
	local disk="$1" n="$2" rc; shift 2
	if [ -b "$disk" ]; then
		"$@" "$(part_node "$disk" "$n")"
		return
	fi
	local s z tmp="$TMPDIR/part$n.$$"
	s=$(part_field "$disk" "$n" start); z=$(part_field "$disk" "$n" size)
	dd if="$disk" of="$tmp" bs=$SECTOR skip="$s" count="$z" 2>/dev/null
	rc=0; "$@" "$tmp" || rc=$?
	dd if="$tmp" of="$disk" bs=$SECTOR seek="$s" conv=notrunc 2>/dev/null
	rm -f "$tmp"
	return $rc
}

wait_node() {
	local i=0
	while [ ! -b "$1" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
	[ -b "$1" ]
}

create_p2() {
	local start
	start=$(free_start "$1")
	echo "start=$start, type=7" | sfdisk --append --no-reread -q "$1" >/dev/null || return 1
	if [ -b "$1" ]; then
		blockdev --rereadpt "$1" || return 1
		wait_node "$(part_node "$1" 2)" || return 1
	fi
}

format_roms() { mkfs.exfat -L ROMS "$1" >/dev/null; }

# VolumeFlags of the exFAT boot sector of the partition that starts at sector $2, in decimal
# (device-fixes D1): 2 bytes, little-endian, at offset 106. Bit 1 (0x0002) is VolumeDirty:
# the kernel sets it on mount and clears it on unmount or remount, so it stays set after a
# power cut. Bit 2 (0x0004) is MediaFailure. Same mould as fs_type_at: one sector read.
volume_flags() {
	set -- $(dd if="$1" bs=$SECTOR skip="$2" count=1 2>/dev/null | dd bs=1 skip=106 count=2 2>/dev/null | hexdump -v -e '/1 "%u "')
	[ $# = 2 ] || return 1
	echo $(( $1 + $2 * 256 ))
}

# The flags for the log: "0x0002 VolumeDirty", "0x0000".
flags_text() {
	local t
	t=$(printf '0x%04x' "$1")
	[ $(( $1 & 2 )) = 0 ] || t="$t VolumeDirty"
	[ $(( $1 & 4 )) = 0 ] || t="$t MediaFailure"
	echo "$t"
}

# Check and repair of ROMS. $1: why it runs (dirty | requested), $2: the flags for the log,
# $3: the partition. One line "ROMS <why>: checked: <result> (flags <flags>)", which lume-logd
# turns into the event "roms OK <why>: checked: ..."; no "(flags ...)" when $2 is empty.
# fsck.exfat -p: 0 = clean, 1 = errors corrected, others = errors left.
check_roms() {
	local why="$1" flags="${2:+ (flags $2)}" out rc=0
	out=$(fsck.exfat -p "$3" 2>&1) || rc=$?
	case $rc in
	0) log "ROMS $why: checked: clean$flags" ;;
	1) log "ROMS $why: checked: errors corrected$flags" ;;
	*) warn "ROMS $why: checked: uncorrected errors (code $rc)$flags"; echo "$out" | while read -r l; do log "  $l"; done ;;
	esac
	return 0
}

# Number of the boot that is starting, for ROMS mounted at $1: lume-logd numbers it later in
# this boot as ROMS/logs/.boot + 1 (logd start), so the same number is computed here.
roms_boot_n() {
	local prev
	prev=$(tr -cd '0-9' < "$1/logs/.boot" 2>/dev/null)
	prev=${prev#"${prev%%[!0]*}"}   # no leading zeros: "08" is no octal number
	echo $(( ${prev:-0} + 1 ))
}

# TRIM of ROMS mounted at $1 (the "Optimize now" of the launcher, launcher-adjustments 15.4):
# one line "ROMS requested: trimmed: <bytes> bytes" (or "trim failed: <reason>"), and
# ROMS/system/card/last-trim-result for the Card panel ("ok <bytes>", "ok", "fail <reason>",
# the status format of lume-core cardreq); on success ROMS/system/card/last-trim with the
# number of this boot. busybox fstrim -v prints "<mnt>: <n> bytes trimmed" (util-linux:
# "<mnt>: <size> (<n> bytes) trimmed").
FSTRIM=${FSTRIM:-fstrim}
trim_roms() {
	local mnt="$1" dir="$1/system/card" out rc=0 bytes reason
	out=$("$FSTRIM" -v "$mnt" 2>&1) || rc=$?
	if [ $rc != 0 ]; then
		reason=$(echo "$out" | head -n 1)
		log "ROMS requested: trim failed: $reason"
		echo "fail ${reason:-code $rc}" > "$dir/last-trim-result.tmp" && mv -f "$dir/last-trim-result.tmp" "$dir/last-trim-result"
		return 0
	fi
	bytes=$(echo "$out" | sed -n 's/.*(\([0-9]*\) bytes) trimmed.*/\1/p; s/.*: \([0-9]*\) bytes trimmed.*/\1/p' | head -n 1)
	log "ROMS requested: trimmed: ${bytes:-?} bytes"
	echo "ok${bytes:+ $bytes}" > "$dir/last-trim-result.tmp" && mv -f "$dir/last-trim-result.tmp" "$dir/last-trim-result"
	roms_boot_n "$mnt" > "$dir/last-trim.tmp" && mv -f "$dir/last-trim.tmp" "$dir/last-trim"
}

# The optimization request of the user (device-fixes D3, launcher-adjustments 15.4; contract
# in docs/LAUNCHER.md): ROMS/system/card/check-next-boot, seen only once ROMS is mounted at
# $2. With a request: unmount, check the partition of disk $1, mount again with the command
# $3, TRIM it, then delete the request and write ROMS/system/card/last-check with the number
# of this boot. A volume already checked in this boot ($4 = checked: it was dirty) is not
# checked twice (the TRIM still runs). Without a request this is one file test. Fails only
# when ROMS could not be mounted again (the request then stays for the next boot).
roms_request() {
	local disk="$1" mnt="$2" mountcmd="$3" dir="$2/system/card"
	[ -e "$dir/check-next-boot" ] || return 0
	if [ "$4" = checked ]; then
		log "ROMS requested: checked: by the dirty volume check of this boot"
	elif ! umount "$mnt"; then
		log "ERROR: failed to unmount ROMS for the requested check; the request stays for the next boot"
		return 0
	else
		with_part "$disk" 2 check_roms requested ""
		"$mountcmd" || return 1
	fi
	trim_roms "$mnt"
	rm -f "$dir/check-next-boot"
	roms_boot_n "$mnt" > "$dir/last-check.tmp" && mv -f "$dir/last-check.tmp" "$dir/last-check"
	return 0
}

# The BOOT check of "Optimize now" (launcher-adjustments 15.12): the same request also checks
# partition 1 (FAT), in this boot and before anything opens a file on it (once the system runs,
# the slots are loop mounts of BOOT files and it cannot be checked). fsck.fat -a takes lost
# clusters back into files FSCKnnnn.REC at the root of BOOT (in -a it cannot free them without
# asking); they are deleted right after, with BOOT mounted read-write for that only, and their
# size is the space recovered.
FSCKFAT=${FSCKFAT:-fsck.fat}

# fsck.fat -a on the FAT volume $1, then fsck.fat -n to know whether it is clean now (the exit
# code of -a says "changed" and "failed" alike). BOOT_RESULT: "ok" or "fail <reason>".
fsck_boot() {
	local out rc=0 n
	out=$("$FSCKFAT" -a "$1" 2>&1) || rc=$?
	if ! "$FSCKFAT" -n "$1" > /dev/null 2>&1; then
		BOOT_RESULT="fail errors left"
		warn "ROMS requested: BOOT checked: uncorrected errors (code $rc)"
		echo "$out" | tail -n 5 | while read -r l; do log "  $l"; done
		return 1
	fi
	BOOT_RESULT=ok
	n=$(echo "$out" | sed -n 's/^Reclaimed [0-9]* unused clusters* (\([0-9]*\) bytes).*/\1/p' | head -n 1)
	case "$out" in
	*"Filesystem was changed"*) log "ROMS requested: BOOT checked: errors corrected${n:+, $n bytes of lost clusters into FSCK files}" ;;
	*) log "ROMS requested: BOOT checked: clean" ;;
	esac
}

# Deletes the FSCKnnnn.REC files at the root of the BOOT mounted at $1 (the chains fsck.fat
# took back, of this boot or an older check) and prints their bytes. Fails on a file it could
# not delete.
boot_rec_drop() {
	local f s n=0
	for f in "$1"/FSCK[0-9][0-9][0-9][0-9].REC "$1"/fsck[0-9][0-9][0-9][0-9].rec; do
		[ -f "$f" ] || continue
		s=$(ls -ln "$f" | awk '{ print $5 }')
		rm -f "$f" || return 1
		[ ! -e "$f" ] || return 1
		n=$(( n + ${s:-0} ))
	done
	echo "$n"
}

# The request (ROMS/system/card/check-next-boot), seen once ROMS of disk $1 is mounted at $2;
# BOOT is mounted at $3, $4 unmounts it and $5 mounts it again (read-only). Without a request
# this is one file test. ROMS/system/card/last-boot-check gets "ok <bytes recovered>" or "fail
# <reason>" (the status format of lume-core cardreq). The request itself is left for
# roms_request, which deletes it at its end: a power cut in the middle leaves it, and the next
# boot checks again (a clean volume, and the FSCK files of the cut boot deleted and counted).
boot_request() {
	local disk="$1" dir="$2/system/card" boot="$3" bytes off=1
	[ -e "$dir/check-next-boot" ] || return 0
	if ! "$4"; then
		BOOT_RESULT="fail BOOT is in use"
		log "ROMS requested: BOOT not checked: BOOT is in use"
		off=""
	else
		with_part "$disk" 1 fsck_boot
	fi
	if [ "$BOOT_RESULT" = ok ]; then
		if ! mount -t vfat -o rw,noatime "$(part_node "$disk" 1)" "$boot"; then
			BOOT_RESULT="fail BOOT not mounted to delete the FSCK files"
			log "ROMS requested: BOOT recovered: nothing, BOOT did not mount read-write"
		else
			if bytes=$(boot_rec_drop "$boot"); then
				BOOT_RESULT="ok $bytes"
				[ "$bytes" = 0 ] || log "ROMS requested: BOOT recovered: $bytes bytes"
			else
				BOOT_RESULT="fail FSCK files not deleted"
				log "ROMS requested: BOOT recovered: nothing, the FSCK files were not deleted"
			fi
			sync
			if ! umount "$boot"; then
				# still mounted: read-only again, as the init expects it
				log "ERROR: failed to unmount BOOT after the check; remounting it read-only"
				mount -o remount,ro "$boot"
				off=""
			fi
		fi
	fi
	[ -z "$off" ] || "$5"
	echo "$BOOT_RESULT" > "$dir/last-boot-check.tmp" && mv -f "$dir/last-boot-check.tmp" "$dir/last-boot-check"
	return 0
}

# Growing ROMS to the end of the card (launcher-adjustments 15.11), asked by the Card panel with
# ROMS/system/card/expand-next-boot. The one exception to the core rule at the top: partition 2
# gets a new size, only here, only larger, and never a new file system.
EXFATGROW=${EXFATGROW:-lume-exfatgrow}
fsck_clean() { fsck.exfat -n "$1" >/dev/null 2>&1; }
grow_plan() { "$EXFATGROW" --plan "$2" "$1"; }      # free sectors, partition
grow_run() { "$EXFATGROW" --grow "$2" "$1"; }       # backup file, partition
grow_undo() { "$EXFATGROW" --restore "$2" "$1"; }   # backup file, partition

# The kernel takes the table of the disk again (no partition of it may be mounted).
reread_table() {
	[ -b "$1" ] || return 0
	blockdev --rereadpt "$1" && wait_node "$(part_node "$1" 2)"
}

# Partition 2 of disk $1 with $2 sectors: the same start and type.
resize_p2() {
	echo "start=$(part_field "$1" 2 start), size=$2, type=$(part_field "$1" 2 type)" \
		| sfdisk --no-reread --wipe never --wipe-partitions never -q -N 2 "$1" >/dev/null || return 1
	reread_table "$1" || return 1
	[ "$(part_field "$1" 2 size)" = "$2" ] || return 1
	[ ! -b "$1" ] || [ "$(cat "/sys/class/block/$(basename "$(part_node "$1" 2)")/size")" = "$2" ]
}

# The work on disk $1, with ROMS and BOOT unmounted. EXPAND_RESULT: "ok <bytes>" or "fail
# <reason>". The volume is checked before and after; whatever fails after the first change puts
# the sectors of the volume and then the old table back.
expand_roms() {
	local disk="$1" start size total plan rc=0 mbr="$TMPDIR/expand.mbr" bak="$TMPDIR/expand.bak" err="$TMPDIR/expand.err"
	EXPAND_RESULT="fail partition table"
	if has_part "$disk" 3; then
		EXPAND_RESULT="fail the games partition is not the last one"
		return 1
	fi
	start=$(part_field "$disk" 2 start); size=$(part_field "$disk" 2 size); total=$(disk_sectors "$disk")
	[ -n "$start" ] && [ -n "$size" ] && [ -n "$total" ] || return 1
	[ "$total" -le 4294967295 ] || total=4294967295     # the limit of the MBR
	[ $(( total - start - size )) -ge 0 ] || return 1
	with_part "$disk" 2 check_roms expand ""
	if ! with_part "$disk" 2 fsck_clean; then
		EXPAND_RESULT="fail the file system has errors"
		return 1
	fi
	plan=$(with_part "$disk" 2 grow_plan $(( total - start - size )) 2>"$err") || rc=$?
	if [ $rc != 0 ]; then
		EXPAND_RESULT="fail $(head -n 1 "$err")"
		return 1
	fi
	set -- $plan
	if [ "$1" != all ] && [ "$1" != part ]; then
		EXPAND_RESULT="fail no room to grow"
		return 1
	fi
	dd if="$disk" of="$mbr" bs=$SECTOR count=1 2>/dev/null && [ "$(wc -c < "$mbr")" = $SECTOR ] || return 1
	rm -f "$bak"
	if [ "$3" -gt "$size" ] && ! resize_p2 "$disk" "$3"; then
		EXPAND_RESULT="fail the partition table was not changed"
		rc=1
	elif ! with_part "$disk" 2 grow_run "$bak" >/dev/null 2>"$err"; then
		EXPAND_RESULT="fail $(head -n 1 "$err")"
		rc=1
	elif ! with_part "$disk" 2 fsck_clean; then
		EXPAND_RESULT="fail the check after the expansion found errors"
		rc=1
	fi
	if [ $rc = 0 ]; then
		EXPAND_RESULT="ok $2"
		rm -f "$mbr" "$bak" "$err"
		return 0
	fi
	if [ -s "$bak" ] && ! with_part "$disk" 2 grow_undo "$bak" 2>"$err"; then
		log "ERROR: ROMS not put back after the failed expansion: $(head -n 1 "$err")"
	fi
	if ! dd if="$mbr" of="$disk" bs=$SECTOR count=1 conv=notrunc 2>/dev/null || ! reread_table "$disk"; then
		log "ERROR: the partition table was not put back after the failed expansion"
	fi
	sync
	return 1
}

# The request, seen once ROMS of disk $1 is mounted at $2 ($3 mounts it again; $4 and $5 unmount
# and mount BOOT, because the kernel does not take a new table with a partition mounted). Without
# a request this is one file test. ROMS/system/card/last-expand gets the number of this boot and
# last-expand-result the outcome (the status format of lume-core cardreq). The request is
# deleted whatever the outcome; a power cut in the middle leaves it, and the next boot goes on.
# Fails only when ROMS could not be mounted again.
roms_expand() {
	local disk="$1" mnt="$2" mountcmd="$3" bootoff="$4" booton="$5" dir="$2/system/card"
	[ -e "$dir/expand-next-boot" ] || return 0
	if ! umount "$mnt"; then
		log "ERROR: failed to unmount ROMS for the expansion; the request stays for the next boot"
		return 0
	fi
	if "$bootoff"; then
		if expand_roms "$disk"; then
			log "ROMS expand: expanded: ${EXPAND_RESULT#ok } bytes"
		else
			log "ROMS expand: not expanded: ${EXPAND_RESULT#fail }"
		fi
		"$booton"
	else
		EXPAND_RESULT="fail BOOT is in use"
		log "ROMS expand: not expanded: BOOT is in use"
	fi
	"$mountcmd" || return 1
	rm -f "$dir/expand-next-boot"
	echo "$EXPAND_RESULT" > "$dir/last-expand-result.tmp" && mv -f "$dir/last-expand-result.tmp" "$dir/last-expand-result"
	roms_boot_n "$mnt" > "$dir/last-expand.tmp" && mv -f "$dir/last-expand.tmp" "$dir/last-expand"
	return 0
}

# ROMS did not mount: when its boot region was cut in the middle of a write, the copy goes back,
# the volume is checked, and the command $2 tries once more. Nothing is written otherwise.
roms_repair_mount() {
	with_part "$1" 2 "$EXFATGROW" --fix-boot 2>/dev/null || return 1
	log "ROMS boot region repaired from its copy"
	with_part "$1" 2 check_roms dirty "boot region"
	"$2"
}

# The ROMS lines of this start survive a restart of the kernel in the same boot (kexec, or
# the reboot into a new boot image on the GA36): the next start has a new kernel log, and
# lume-logd reads only that one. Saved on ROMS at $1 right before it is unmounted, each line
# with the suffix $2; the next start logs them again (roms_carry_replay) and deletes the file.
ROMS_CARRY=system/card/.restart-log
roms_carry_save() {  # mnt suffix
	mkdir -p "$1/${ROMS_CARRY%/*}"
	dmesg | sed -n "s/.*lume: \(ROMS [a-z]*: .*\)/\1 $2/p" > "$1/$ROMS_CARRY"
}
roms_carry_replay() {  # mnt
	local l
	[ -f "$1/$ROMS_CARRY" ] || return 0
	while IFS= read -r l; do
		[ -n "$l" ] && log "$l"
	done < "$1/$ROMS_CARRY"
	rm -f "$1/$ROMS_CARRY"
}
# The restart failed and this start goes on: its lines are already in its own log.
roms_carry_drop() { rm -f "$1/$ROMS_CARRY"; }

# Prepare the games partition. Print "ok" if ROMS can be mounted, "ok checked" when it was
# also checked now (a dirty volume), so a check request found after the mount needs no
# second check (roms_request).
setup_storage() {
	local disk="$1" action flags
	action=$(decide_p2 "$disk")
	case "$action" in
	create)
		log "first boot: creating ROMS partition (exFAT) on remaining disk space..."
		if create_p2 "$disk" && with_part "$disk" 2 format_roms; then
			log "ROMS partition created"
			echo ok
		else
			log "ERROR: failed to create ROMS partition"
		fi
		;;
	check)
		# device-fixes D1: the check only on a volume left dirty (power cut, crash) or
		# with a media failure; a clean volume costs this one read
		if ! flags=$(volume_flags "$disk" "$(part_field "$disk" 2 start)"); then
			log "ERROR: ROMS volume flags unreadable; checking the partition"
			with_part "$disk" 2 check_roms dirty unreadable
			echo ok checked
		elif [ $(( flags & 6 )) != 0 ]; then
			with_part "$disk" 2 check_roms dirty "$(flags_text "$flags")"
			echo ok checked
		else
			log "ROMS clean: check skipped (flags $(flags_text "$flags"))"
			echo ok
		fi
		;;
	foreign)
		log "ERROR: partition 2 exists but is not exFAT; nothing formatted. Continuing without ROMS."
		;;
	usbc)
		log "ERROR: the first sector of partition 2 holds a USB command block (\"USBC\") instead of exFAT data: the card was corrupted by a faulty USB card reader on the PC. Nothing formatted; continuing without ROMS. Use another card reader, then repair the partition with fsck.exfat or write the card again (lume flash --full)."
		;;
	nospace)
		log "ERROR: no free space for ROMS partition"
		;;
	esac
}

# Systems whose roms/<id>/ comes ready for the user to drop games in: an empty gamelist.xml
# and images/ (game-experience-tuning 18.1). The same list as GAMELIST_SYSTEMS in
# src/lume_tool/flash.py; the text is EMPTY of lume-index (lume/lume-index/src/gamelist.rs).
GAMELIST_SYSTEMS="ports"
EMPTY_GAMELIST='<?xml version="1.0"?>\n<gameList>\n</gameList>\n'

# Folder structure of the games contract. Only recreates what is missing: on later boots
# it only tests for existence and writes nothing (P-58).
# Reads the ids of the catalog's systems, one per line, from the file $1 into SYSTEM_IDS
# (lume-games writes it from systems.json when it is built). Only the shell: no process.
# A line that is not an id is left out. Fails when there is no id to use.
read_system_ids() {
	local id
	SYSTEM_IDS=""
	[ -r "$1" ] || return 1
	while read -r id || [ -n "$id" ]; do
		case "$id" in
		""|*[!a-z0-9]*) continue ;;
		esac
		SYSTEM_IDS="$SYSTEM_IDS $id"
	done < "$1"
	[ -n "$SYSTEM_IDS" ]
}

make_folders() {
	local root="$1" s d; shift
	# a later boot finds them all: no mkdir process for a folder that is there
	for s in "$@"; do [ -d "$root/roms/$s" ] || mkdir -p "$root/roms/$s"; done
	for s in bios saves states screenshots system; do [ -d "$root/$s" ] || mkdir -p "$root/$s"; done
	for s in $GAMELIST_SYSTEMS; do
		d="$root/roms/$s"
		[ -d "$d" ] || continue    # only systems of the catalog
		[ -d "$d/images" ] || mkdir "$d/images"
		[ -e "$d/gamelist.xml" ] || printf "$EMPTY_GAMELIST" > "$d/gamelist.xml"
	done
}

# SYSTEM of this console on BOOT (design D6 of r36s-single-card): on the single card each
# console has its own folder (ga36/SYSTEM, r36s/SYSTEM); the vm image keeps BOOT/SYSTEM.
# $1: the board name built into the initramfs (/etc/board), empty on older builds.
system_file() {
	case "$1" in
	""|vm) echo SYSTEM ;;
	*) echo "$1/SYSTEM" ;;
	esac
}

# Kernel modules image of this console (kernel-modules-image D1, D4): BOOT/<board>/modules,
# next to its kernel and SYSTEM. Nothing on the vm, which keeps its modules in SYSTEM.
modules_file() {
	case "$1" in
	""|vm) ;;
	*) echo "$1/modules" ;;
	esac
}

# A file of the BOOT mounted at $1, by its path $2 relative to it (push-boot-swap D4):
# prints $2 when it exists. Without it, a push cut between its two renames left only
# $2.old, the previous build, intact: prints that, with an ERROR line in the log. Fails
# when neither exists.
boot_file() {
	if [ -f "$1/$2" ]; then
		echo "$2"
	elif [ -f "$1/$2.old" ]; then
		log "ERROR: BOOT has no $2; using $2.old from the previous build"
		echo "$2.old"
	else
		return 1
	fi
}

# The release folders at the root of a mounted modules image, on one line.
modules_found() { echo $(ls -A "$1" 2>/dev/null); }

# Does the modules image mounted at $1 hold exactly one folder, named $2 (uname -r)?
modules_match() {
	[ -n "$2" ] && [ "$(ls -A "$1" 2>/dev/null)" = "$2" ] && [ -d "$1/$2" ]
}

# Mount the modules image of console $1 from the BOOT at $2 on $4/lib/modules, through the
# mount point $3, only when its release folder is the running kernel's. When it is missing,
# does not mount or is for another kernel, the system starts without modules (the boot
# drivers are built into the kernel) with an ERROR line in the log. Only the .old of an
# interrupted push (boot_file) still passes the release check.
mount_modules() {
	local board="$1" boot="$2" mnt="$3" root="$4" want file
	want=$(modules_file "$board")
	[ -n "$want" ] || return 0
	if ! file=$(boot_file "$boot" "$want"); then
		log "ERROR: BOOT has no $want; starting without kernel modules"
		return 0
	fi
	mkdir -p "$mnt"
	if ! mount -t squashfs -o ro,loop "$boot/$file" "$mnt"; then
		log "ERROR: failed to mount $file; starting without kernel modules"
		return 0
	fi
	modules_attach "$file" "$mnt" "$root"
}

# The modules image $1 (its BOOT path, for the log), already mounted at $2: moved to
# $3/lib/modules when its release folder is the running kernel's; otherwise unmounted, and
# the system starts without modules with an ERROR line in the log. Shared by mount_modules
# and the modules slot of a slot set (build-speed D9).
modules_attach() {
	local file="$1" mnt="$2" root="$3" running found
	running=$(uname -r)
	if ! modules_match "$mnt" "$running"; then
		found=$(modules_found "$mnt")
		umount "$mnt"
		log "ERROR: $file holds modules for ${found:-no kernel}, the running kernel is $running; starting without kernel modules"
		return 0
	fi
	mkdir -p "$root/lib/modules"
	if mount --move "$mnt" "$root/lib/modules"; then
		log "modules: $file ($running)"
	else
		umount "$mnt"
		log "ERROR: failed to move $file to /lib/modules; starting without kernel modules"
	fi
}

# Name of the console for the messages on the screen.
console_label() {
	case "$1" in
	ga36) echo GA36 ;;
	r36s) echo R36S ;;
	""|vm) echo VM ;;
	*) echo "$1" ;;
	esac
}
