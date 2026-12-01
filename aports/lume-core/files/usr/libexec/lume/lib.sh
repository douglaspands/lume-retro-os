# Funções comuns dos scripts do Lume Retro OS (ash/busybox).

LUME_RUN=${LUME_RUN:-/run/lume}
mkdir -p "$LUME_RUN"

# Mensagem na tela/serial (stdout do serviço) e no syslog.
log() { echo "lume: $*"; logger -t lume "$*" 2>/dev/null; return 0; }

# Cópia atômica: temporário no mesmo diretório, fsync, rename, fsync do diretório.
atomic_copy() {
	local src="$1" dst="$2" tmp
	mkdir -p "$(dirname "$dst")"
	tmp="$(dirname "$dst")/.$(basename "$dst").tmp.$$"
	cp "$src" "$tmp" || { rm -f "$tmp"; return 1; }
	fsync "$tmp" 2>/dev/null
	mv -f "$tmp" "$dst" || { rm -f "$tmp"; return 1; }
	fsync "$(dirname "$dst")" 2>/dev/null
	return 0
}

# Espelha $1 em $2 (só arquivos que mudaram, removendo os que sumiram).
# Ignora temporários (*.tmp.*) e a pasta logs/.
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

# uptime in centiseconds in LUME_UP (no process)
uptime_cs() {
	local u
	read -r u _ </proc/uptime
	LUME_UP=$((${u%.*} * 100 + 1${u#*.} - 100))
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
PROGRESS_DIR=${PROGRESS_DIR:-$LUME_RUN/progress}
progress() {
	_pg_task=$1 _pg_bar=$2 _pg_step=$3 _pg_total=$4 _pg_label=$5 _pg_title=${6:-} \
		_pg_bytes=${7:-} _pg_bytes_total=${8:-}
	_progress_write run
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
# limits how deep below each directory the watched folders go (find -maxdepth).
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
	rm -f "$fifo"
	# read-write: the open never blocks and the loop never sees an end of file
	if mkfifo -m 0600 "$fifo" 2>/dev/null; then exec 3<>"$fifo"; else fifo=""; fi
	while :; do
		# One line per directory: names with spaces ("config/Genesis Plus GX") stay whole.
		args=""
		for d in "$@"; do
			[ -d "$d" ] && args="$args$(find "$d" ${WATCH_DEPTH:+-maxdepth "$WATCH_DEPTH"} -type d | sed "s|\$|:$events|")$nl"
		done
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
