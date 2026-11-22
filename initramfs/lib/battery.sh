# The boot guard of the battery (game-experience-tuning 14.2, P-122), shared by the init and
# the tests. Needs log() from storage.sh.
#
# A console whose battery ran out must stay off. Without the guard the R36S went into a loop:
# the PMIC cut the power on undervoltage, the battery recovered at rest, the console powered on
# again, and each boot spent what was left. So the init refuses to go on, before it touches the
# card, when the battery discharges below the boot minimum: one line in the kernel log and an
# immediate power off (busybox `poweroff -f`, the init is PID 1 and nothing is mounted for
# writing yet).
#
# The minimum is tied to the critical level of lume-power (`battery critical=5 critical_mv=3450`
# in /usr/share/lume/power/<console>.conf): the system powers off at 5% or 3.45 V, and the boot
# asks for 7% and 3.50 V. The gap keeps a battery that recovers at rest after that shutdown from
# letting the console boot back, only to be shut down again a minute later.
BOOT_MIN_PCT=7
BOOT_MIN_UV=3500000
# a voltage below this is not a reading (0 from a driver that has not measured yet): ignored
BAT_PLAUSIBLE_UV=2500000

# bat_read <file>: first line in BAT_V, digits only (empty when unreadable or not a number)
bat_read() {
	BAT_V=""
	[ -r "$1" ] || return 0
	read -r BAT_V 2>/dev/null < "$1" || [ -n "$BAT_V" ] || BAT_V=""
	case "$BAT_V" in '' | *[!0-9]*) BAT_V="" ;; esac
	return 0
}

# battery_guard [power_supply class folder]: returns when the boot may go on; below the boot
# minimum while discharging it powers off ($BAT_POWEROFF, default `poweroff -f`) and only
# returns if that failed. Charging, full, no battery supply (the vm) or values that cannot be
# read: the boot goes on. A few sysfs reads with the shell's own read, no process, no wait.
battery_guard() {
	local root="${1:-/sys/class/power_supply}" d t bat="" st cap uv mv low=""
	for d in "$root"/*; do
		read -r t 2>/dev/null < "$d/type" || continue
		[ "$t" = Battery ] && { bat=$d; break; }
	done
	[ -n "$bat" ] || return 0
	st=""
	read -r st 2>/dev/null < "$bat/status" || [ -n "$st" ] || return 0
	case "$st" in
	Discharging) ;;
	"Not charging")
		# the RK817 says so when its current reads 0, the AXP when no discharge current flows:
		# discharging unless a charger (any other supply) is online
		for d in "$root"/*; do
			[ "$d" != "$bat" ] || continue
			bat_read "$d/online"
			[ "$BAT_V" != 1 ] || return 0
		done
		;;
	*) return 0 ;;
	esac
	bat_read "$bat/capacity"
	cap=$BAT_V
	# the RK817 of the R36S has no voltage_now, only voltage_avg (as lume-logd reads it)
	bat_read "$bat/voltage_now"
	[ -n "$BAT_V" ] || bat_read "$bat/voltage_avg"
	uv=$BAT_V
	[ -z "$uv" ] || [ "$uv" -ge "$BAT_PLAUSIBLE_UV" ] || uv=""
	[ -n "$cap" ] && [ "$cap" -lt "$BOOT_MIN_PCT" ] && low=1
	[ -n "$uv" ] && [ "$uv" -lt "$BOOT_MIN_UV" ] && low=1
	[ -n "$low" ] || return 0
	mv="?"
	[ -z "$uv" ] || mv=$((uv / 1000))
	log "battery: ${cap:-?}% $mv mV discharging, below the boot minimum ($BOOT_MIN_PCT% or $((BOOT_MIN_UV / 1000)) mV); powering off"
	${BAT_POWEROFF:-poweroff -f}
	log "ERROR: battery: power off failed; booting on"
	return 0
}
