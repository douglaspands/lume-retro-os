# Shared functions of the Lume Retro OS scripts (ash/busybox).

LUME_RUN=${LUME_RUN:-/run/lume}
mkdir -p "$LUME_RUN"

# A message on the screen/serial (the service's stdout) and in the syslog.
log() { echo "lume: $*"; logger -t lume "$*" 2>/dev/null; return 0; }

# Atomic copy (for the card): a temporary in the same folder, fsync, rename, fsync of the folder.
atomic_copy() {
	local src="$1" dst="$2" tmp
	mkdir -p "$(dirname "$dst")"
	tmp="$(dirname "$dst")/.$(basename "$dst").tmp.$$"
	cp "$src" "$tmp" || { rm -f "$tmp"; return 1; }
	fsync "$tmp" 2>/dev/null
	mv -f "$tmp" "$dst" || { rm -f "$tmp"; return 1; }
	# FAT: the renamed entry gets its size with the file itself
	fsync "$dst" 2>/dev/null
	fsync "$(dirname "$dst")" 2>/dev/null
	return 0
}

# end_direct <dir of card 1> <command> [<argument>...]: the console ends without init, which would
# wait for a sync of everything (a card 2 that hangs, second-card D21): the command runs only when card 1
# is read-only or not mounted. Whoever has a file of it open is ended first: TERM, 3 s, KILL. It returns
# only when card 1 cannot be made read-only (1), and nothing was cut, or when the command failed.
end_direct() {
	local dir=$1 n=0
	shift
	until storage_ro "$dir"; do
		[ $n -lt 8 ] || return 1
		case $n in
		0) end_users TERM "$dir" ;;
		[3-7]) end_users KILL "$dir" ;;
		esac
		sleep 1
		${SYNC:-sync} -f "$dir"
		${MOUNT:-mount} -o remount,ro "$dir" 2>/dev/null
		n=$((n + 1))
	done
	"$@"
}
# storage_ro <dir>: nothing can be written there. A table that cannot be read is no proof
storage_ro() {
	local dev mnt fs opts rest o=
	[ -r "${MOUNTS_FILE:-/proc/mounts}" ] || return 1
	while read -r dev mnt fs opts rest; do
		[ "$mnt" != "$1" ] || o=$opts
	done < "${MOUNTS_FILE:-/proc/mounts}"
	case ",$o," in *,rw,*) return 1 ;; esac
}
# end_users <signal> <dir>: to every other process with an open file or its folder in <dir>
end_users() {
	local p
	for p in $(ls -l /proc/[0-9]*/fd /proc/[0-9]*/cwd 2>/dev/null | awk -v d="$2/" '
		/^\/proc\// { split($0, a, "/"); p = a[3] }
		{ i = index($0, " -> "); if (!i) next }
		{ j = index($0, " /proc/"); q = p; if (j && j < i) { split(substr($0, j + 1), a, "/"); q = a[3] } }
		index(substr($0, i + 4) "/", d) == 1 { print q }' | sort -u); do
		[ "$p" = $$ ] || [ "$p" = 1 ] || kill -"$1" "$p" 2>/dev/null
	done
}

# Mirrors $1 into $2 (only the files that changed, removing the ones that are gone).
# Skips temporaries (*.tmp.*) and the logs/ folder.
mirror() {
	local src="$1" dst="$2" f rel
	mkdir -p "$dst"
	(cd "$src" && find . -type f ! -name '*.tmp.*' ! -path './logs/*') | while read -r rel; do
		cmp -s "$src/$rel" "$dst/$rel" || atomic_copy "$src/$rel" "$dst/$rel"
	done
	(cd "$dst" && find . -type f ! -name '*.tmp.*' ! -path './logs/*') | while read -r rel; do
		[ -e "$src/$rel" ] || rm -f "$dst/$rel"
	done
	(cd "$dst" && find . -mindepth 1 -depth -type d) | while read -r rel; do
		[ -d "$src/$rel" ] || rmdir "$dst/$rel" 2>/dev/null
	done
	return 0
}

# uptime_cs [<var>]: the uptime in centiseconds in LUME_UP, or in <var> (no process)
uptime_cs() {
	local u
	read -r u _ </proc/uptime
	u=$((${u%.*} * 100 + 1${u#*.} - 100))
	if [ -z "${1:-}" ]; then LUME_UP=$u; else eval "$1=\$u"; fi
}

# run_write <path> <text>: a state file in RAM (/run) replaced whole: <text> and an end of line
# go to the hidden temporary .<name>.tmp.<pid> of the same folder, renamed in (no fsync: RAM).
# A failure leaves no temporary.
run_write() {
	local tmp="${1%/*}/.${1##*/}.tmp.$$"
	printf '%s\n' "$2" > "$tmp" && mv -f "$tmp" "$1" || {
		rm -f "$tmp"
		return 1
	}
}

# fifo_open <path> <mode> [<group>]: a new FIFO of the service at <path>, opened read-write on
# file descriptor 3 (the open never blocks and the service is always a writer of its own FIFO,
# so a read -t on it never sees an end of file). Fails when the FIFO cannot be made.
fifo_open() {
	rm -f "$1"
	mkfifo -m "$2" "$1" 2>/dev/null || return 1
	[ -z "${3:-}" ] || chgrp "$3" "$1" 2>/dev/null
	exec 3<>"$1"
}

# Progress of a long task for the loading screens (launcher-adjustments 5.2; format frozen in
# docs/LAUNCHER.md, "Protocolo do progresso", and lume-core's progress.rs): the file
# $PROGRESS_DIR/<task> is written whole to a temporary and renamed in. <label> is the
# translation key of the step (ld_e2), or "unit:<key>" for a counted unit ("Partition 2 of 3",
# unit:ld_part); <title> is a key too. Keys only, never a game name or a path.
# Nothing when the folder does not exist (the session makes it: no reader, no work) and never
# a failure: a task never stops for its screen. The time is uptime_cs (a test may replace it).
#   progress <task> <steps|bytes|indet> <step> <total> <label> [<title>] [<bytes> <bytes_total>]
#   progress_end <task> done|fail    (the last write again with that state)
#   progress_clear <task>
#
# The learned step times (launcher-adjustments 16.7; lume-core's steptimes.rs): the file
# $STEP_TIMES (ROMS/system/lume/step-times) has "<task> <variant> <step> <centiseconds>" lines.
# After progress_learn, each new step of that task by steps is measured and its file carries
# expect=<learned time> (none when nothing was learned: the screen takes the factory default);
# progress_save records the measured steps in one write of the card (EWMA 0.7 old + 0.3 new,
# clamped to 5..60000). The variant is ids only (poweroff, reboot, -), never a name or a path.
#   progress_learn <task> <variant>
#   progress_save <task>
#   step_times_get <task> <variant> <step>          STEP_CS=the learned time, or empty
#   step_times_record <task> <variant> "<step>:<cs> ..."
PROGRESS_DIR=${PROGRESS_DIR:-$LUME_RUN/progress}
STEP_TIMES=${STEP_TIMES:-${STORAGE:-/storage}/system/lume/step-times}
progress() {
	_pg_task=$1 _pg_bar=$2 _pg_step=$3 _pg_total=$4 _pg_label=$5 _pg_title=${6:-} \
		_pg_bytes=${7:-} _pg_bytes_total=${8:-} _pg_expect=
	[ "$_pg_bar" = steps ] && [ "${_pl_task:-}" = "$1" ] && _progress_learn_step
	_progress_write run
}
progress_learn() {
	_pl_task=$1 _pl_var=$2 _pl_took= _pl_step= _pl_t0=
}
progress_save() {
	[ -n "$1" ] && [ "${_pl_task:-}" = "$1" ] || return 0
	step_times_record "$_pl_task" "$_pl_var" "${_pl_took# }"
	_pl_task= _pl_took= _pl_step=
	return 0
}
_progress_learn_step() {  # a step of the learned task: the previous one measured, expect= read
	if [ "$_pg_step" != "${_pl_step:-}" ]; then
		uptime_cs
		# forward only: a step shown again starts over, nothing measured
		if [ -n "${_pl_step:-}" ] && [ "$_pg_step" -gt "$_pl_step" ] 2>/dev/null; then
			_pl_took="$_pl_took $_pl_step:$((LUME_UP - _pl_t0))"
		fi
		_pl_step=$_pg_step _pl_t0=$LUME_UP
	fi
	step_times_get "$_pl_task" "$_pl_var" "$_pg_step"
	_pg_expect=$STEP_CS
	return 0
}
step_times_get() {  # no process: the shell's own read
	local a b c d e
	STEP_CS=
	[ -r "$STEP_TIMES" ] || return 0
	while read -r a b c d e; do
		[ "$a $b $c" = "$1 $2 $3" ] && [ -z "$e" ] || continue
		case $d in '' | *[!0-9]*) continue ;; esac
		[ "$d" -lt 5 ] && d=5
		[ "$d" -gt 60000 ] && d=60000
		STEP_CS=$d
	done <"$STEP_TIMES"
	return 0
}
step_times_record() {
	local f="$STEP_TIMES" dir tmp src rc
	dir=${f%/*}
	# no card folder (no card), or nothing measured: no write
	[ -d "$dir" ] && [ -n "$3" ] || return 0
	src=$f
	[ -f "$src" ] || src=/dev/null
	tmp="$dir/.step-times.tmp.$$"
	rm -f "$tmp"
	set -C
	awk -v task="$1" -v var="$2" -v took="$3" '
		function clamp(v) { return v < 5 ? 5 : (v > 60000 ? 60000 : v) }
		BEGIN {
			n = split(took, m, " ")
			for (i = 1; i <= n; i++)
				if (split(m[i], p, ":") == 2 && p[1] ~ /^[0-9]+$/ && p[2] ~ /^[0-9]+$/ && p[1] > 0)
					meas[p[1] + 0] = clamp(p[2] + 0)
			print "# Lume: learned times of the loading screen steps (launcher-adjustments 16.7)."
			print "# <task> <variant> <step> <centiseconds>; delete this file to go back to the factory times."
		}
		/^[ \t]*(#|$)/ { next }
		NF != 4 || $1 !~ /^[a-z][a-z0-9_]*$/ || $3 !~ /^[0-9]+$/ || $4 !~ /^[0-9]+$/ { next }
		$1 == task && $2 == var && (($3 + 0) in meas) {
			s = $3 + 0
			printf "%s %s %d %d\n", $1, $2, s, clamp(int((7 * clamp($4 + 0) + 3 * meas[s] + 5) / 10))
			delete meas[s]
			next
		}
		{ printf "%s %s %d %d\n", $1, $2, $3, clamp($4 + 0) }
		END { for (s in meas) printf "%s %s %d %d\n", task, var, s, meas[s] }
	' "$src" 2>/dev/null >"$tmp"
	rc=$?
	set +C
	if [ "$rc" = 0 ]; then
		fsync "$tmp" 2>/dev/null
		mv -f "$tmp" "$f" 2>/dev/null || rm -f "$tmp"
		fsync "$dir" 2>/dev/null
	else
		rm -f "$tmp"
	fi
	return 0
}
progress_end() {
	[ "${_pg_task:-}" = "$1" ] && _progress_write "$2"
	return 0
}
progress_clear() {
	[ -e "$PROGRESS_DIR/$1" ] && rm -f "$PROGRESS_DIR/$1"
	return 0
}
_progress_write() {  # <state>
	local d="$PROGRESS_DIR" tmp
	[ -d "$d" ] || return 0
	uptime_cs
	tmp="$d/.$_pg_task.tmp.$$"
	# noclobber: never through a link or a file someone else left under the temporary's name
	set -C
	{
		printf 'v=1\nstate=%s\nbar=%s\nstep=%s\ntotal=%s\n' "$1" "$_pg_bar" "$_pg_step" "$_pg_total"
		case "$_pg_label" in
		unit:*) printf 'unit=%s\n' "${_pg_label#unit:}" ;;
		*) printf 'text=%s\n' "$_pg_label" ;;
		esac
		[ -z "$_pg_title" ] || printf 'title=%s\n' "$_pg_title"
		[ -z "$_pg_bytes" ] || printf 'bytes=%s\nbytes_total=%s\n' "$_pg_bytes" "$_pg_bytes_total"
		[ -z "${_pg_expect:-}" ] || printf 'expect=%s\n' "$_pg_expect"
		printf 't=%s\npid=%s\n' "$LUME_UP" "$$"
	} 2>/dev/null > "$tmp"
	_pg_rc=$?
	set +C
	if [ "$_pg_rc" = 0 ]; then
		mv -f "$tmp" "$d/$_pg_task" 2>/dev/null || rm -f "$tmp"
	fi
	return 0
}

# Watches the trees "$@" with inotifyd, which runs "<handler> <event> <dir> <file>" for each
# event. While nothing changes no process is started (game-governor D20): the loop waits with
# read -t on its FIFO $LUME_RUN/watch.<name>, and a handler wakes it with watch_wake.
# "rescan" (a new directory, see note_new_dir) starts inotifyd again with the new list, since
# inotifyd is not recursive. WATCH_TICK, when set, is called with each message, with "" when
# WATCH_WAIT seconds passed with none, and with "restart" when inotifyd is started again; it
# may change WATCH_WAIT (WATCH_IDLE, 10 s, by default). Every WATCH_WAIT the loop also checks
# that inotifyd is alive (it exits when a watched directory is removed). WATCH_DEPTH, when set,
# limits how deep below each directory the watched folders go (find -maxdepth). WATCH_MORE, when
# set, is called each time the list is made and may add lines "<path>:<events>$nl" to `args`.
# Usage: WATCH_NAME=<name> watch_tree <handler> <events> <directory>...
watch_tree() {
	export WATCH_NAME="${WATCH_NAME:-watch}"
	local handler="$1" events="$2" args d old_ifs nl msg fifo t0 rescanned; shift 2
	nl='
'
	fifo=$LUME_RUN/watch.$WATCH_NAME
	WATCH_IDLE=${WATCH_IDLE:-10}
	WATCH_WAIT=$WATCH_IDLE
	pid=""
	trap 'kill $pid 2>/dev/null; rm -f "$fifo"; exit 0' TERM INT
	# read-write: the open never blocks and the loop never sees an end of file
	fifo_open "$fifo" 0600 || fifo=""
	while :; do
		# One line per directory: names with spaces ("config/Genesis Plus GX") stay whole.
		args=""
		for d in "$@"; do
			[ -d "$d" ] && args="$args$(find "$d" ${WATCH_DEPTH:+-maxdepth "$WATCH_DEPTH"} -type d | sed "s|\$|:$events|")$nl"
		done
		[ -n "${WATCH_MORE:-}" ] && $WATCH_MORE
		old_ifs=$IFS
		IFS=$nl
		# shellcheck disable=SC2086
		inotifyd "$handler" $args &
		pid=$!
		IFS=$old_ifs
		rescanned=0
		while kill -0 "$pid" 2>/dev/null; do
			msg=""
			if [ -n "$fifo" ]; then
				uptime_cs
				t0=$LUME_UP
				read -t "$WATCH_WAIT" -r msg <&3
				if [ -z "$msg" ]; then
					uptime_cs
					# back at once with nothing: the FIFO broke; never spin
					if [ $((LUME_UP - t0)) -lt 5 ]; then
						log "$WATCH_NAME: wake FIFO failed, waiting with sleep"
						fifo=""
					fi
				fi
			else
				sleep "$WATCH_WAIT"
			fi
			if [ "$msg" = rescan ] || [ -e "$LUME_RUN/rescan.$WATCH_NAME" ]; then
				rm -f "$LUME_RUN/rescan.$WATCH_NAME"
				kill "$pid" 2>/dev/null
				wait "$pid" 2>/dev/null
				rescanned=1
			fi
			[ -n "$WATCH_TICK" ] && $WATCH_TICK "$msg"
		done
		[ -n "$WATCH_TICK" ] && $WATCH_TICK restart
		# inotifyd exited by itself (a watched directory removed, for example): not in a burst
		[ "$rescanned" = 1 ] || sleep 1
	done
}

# For the handlers: wakes the watch_tree loop with one line (never blocks; nothing without
# the loop's FIFO).
watch_wake() {
	local f="$LUME_RUN/watch.${WATCH_NAME:-watch}"
	[ -p "$f" ] || return 0
	{ printf '%s\n' "$1" >&4; } 4<>"$f" 2>/dev/null
	return 0
}

# For the handlers: a new directory asks for a new inotifyd list.
note_new_dir() {
	[ "$1" = n ] && [ -d "$2/$3" ] || return 0
	: > "$LUME_RUN/rescan.${WATCH_NAME:-watch}"
	watch_wake rescan
}

board() { cat "${BOARD_FILE:-/etc/lume/board}" 2>/dev/null; }
# Does the debug serial show everything (BOOT/verbose, or the vm), or only warnings and errors
# (fast-boot D4)? The same rule as rc-tee.
serial_verbose() { [ -e "${BOOT_DIR:-/boot}/verbose" ] || [ "$(board)" = vm ]; }

# Device tree in use (boot-dtb-select): chosen by lume-bootsel in the initramfs among the
# DTBs of BOOT/dtbs/<soc>/. DT_ROOT is overridden by the tests.
DT_ROOT=${DT_ROOT:-/proc/device-tree}
# lume,id of the running device tree (empty without the lume-select node)
dtb_id() { [ -r "$DT_ROOT/lume-select/lume,id" ] && tr -d '\000' < "$DT_ROOT/lume-select/lume,id"; return 0; }
# folder of the SoC under BOOT/dtbs/, from the SoC compatible (the same as /etc/soc)
dtb_soc() {
	case " $(tr '\000' ' ' < "$DT_ROOT/compatible" 2>/dev/null) " in
	*" allwinner,sun8i-a33 "*) echo a33 ;;
	*" rockchip,rk3326 "*) echo rk3326 ;;
	esac
}
# device serial number, as lume-bootsel reads it (D6): the SoC one, else the /serial-number
# the bootloader writes into the device tree; letters and digits only; all zeros is none
SOC0_DIR=${SOC0_DIR:-/sys/devices/soc0}
serial_of() {
	local s
	# test first: a failed redirection is reported by the shell, before 2>/dev/null applies
	[ -r "$1" ] || return 0
	s=$(tr -cd '[:alnum:]' < "$1")
	case "$s" in *[!0]*) echo "$s" ;; esac
}
dtb_serial() {
	local s
	s=$(serial_of "$SOC0_DIR/serial_number")
	[ -n "$s" ] || s=$(serial_of "$DT_ROOT/serial-number")
	[ -z "$s" ] || echo "$s"
}
# state file of the choice on ROMS/system/etc: one per device (dtb-<soc>-<serial>.conf),
# or one per SoC without a serial number (dtb-<soc>.conf)
dtb_conf_name() {
	local soc s
	soc=$(dtb_soc)
	[ -n "$soc" ] || return 0
	s=$(dtb_serial)
	echo "dtb-$soc${s:+-$s}.conf"
}
# "<id> (<reason>)": after a kexec the reason is in /chosen, else in the boot log
dtb_in_use() {
	local id reason
	[ -d "$DT_ROOT" ] || { echo "none (no device tree)"; return 0; }
	id=$(dtb_id)
	[ -n "$id" ] || { echo "no lume-select node"; return 0; }
	if [ -r "$DT_ROOT/chosen/lume,dtb-selected" ]; then
		reason="$(tr '\000' '\n' < "$DT_ROOT/chosen/lume,dtb-selected" | sed -n 2p), after kexec"
	else
		reason=$(dmesg 2>/dev/null | sed -n 's/.*lume-bootsel: selected .* (reason: \([a-z]*\))$/\1/p' | tail -n 1)
	fi
	echo "$id (${reason:-reason unknown})"
}

# Language of the messages for the user: the launcher's language, the same source as lume-ui
# (launcher-adjustments 9.1): `language` of ROMS/system/lume/settings.toml (en, pt or es);
# without a valid one, the build's language (the user_language of the factory RetroArch
# config, `lume build --lang`), as lume-core's Settings::load. RetroArch's own user_language
# follows the launcher (lume-ui and lume-run rewrite it), it is not read here. Logs are always
# in English. RETRO_LANGUAGE_*: 3 = Spanish, 7 = Brazilian Portuguese, 8 = European
# Portuguese; any other falls back to English. The settings file is read by the shell itself
# (no process); the factory file only when the setting is missing.
LUME_SETTINGS=${LUME_SETTINGS:-${LUME_STORAGE:-/storage}/system/lume/settings.toml}
RA_FACTORY_CFG=${RA_FACTORY_CFG:-/usr/share/lume/factory/retroarch/retroarch.cfg}
ui_lang() {
	local l k v=""
	if [ -r "$LUME_SETTINGS" ]; then
		while IFS= read -r l || [ -n "$l" ]; do
			case $l in language*=*) ;; *) continue ;; esac
			k=${l%%=*}
			k=${k%"${k##*[! 	]}"}
			[ "$k" = language ] || continue
			v=${l#*=}
			v=${v#"${v%%[! 	]*}"}
			v=${v%"${v##*[! 	]}"}
			v=${v#\"}
			v=${v%\"}
		done < "$LUME_SETTINGS"
		case $v in en|pt|es) echo "$v"; return 0 ;; esac
	fi
	v=$(sed -n 's/^user_language *= *"\{0,1\}\([0-9][0-9]*\)"\{0,1\} *$/\1/p' "$RA_FACTORY_CFG" 2>/dev/null | tail -n 1)
	case "$v" in 7|8) echo pt ;; 3) echo es ;; *) echo en ;; esac
}

# Games cgroup of the launcher (lume-launcher D9): <root>/lume/ handed to <user>, with the
# leaf <root>/lume/session/ where the frontend runs. lume-run then creates lume/game-<n>/
# itself and may move its games there, because the common ancestor (lume/) is the user's.
# Prints the cgroup.procs file of the session leaf; fails without a cgroup v2 at <root>, with
# the reason on stderr. CGROUP_ROOT only changes for the tests.
lume_cgroup() {  # user
	local root="${CGROUP_ROOT:-/sys/fs/cgroup}" cg f
	cg="$root/lume"
	[ -f "$root/cgroup.controllers" ] || {
		echo "no cgroup v2 at $root" >&2
		return 1
	}
	mkdir -p "$cg/session" 2>/dev/null || {
		echo "cannot create $cg/session" >&2
		return 1
	}
	for f in "$cg" "$cg/cgroup.procs" "$cg/cgroup.subtree_control" "$cg/session" \
		"$cg/session/cgroup.procs"; do
		[ -e "$f" ] || continue
		chown "$1:$1" "$f" 2>/dev/null || {
			echo "cannot hand $f to $1" >&2
			return 1
		}
	done
	echo "$cg/session/cgroup.procs"
}
