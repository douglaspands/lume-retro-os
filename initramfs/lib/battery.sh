# The boot guard of the battery (game-experience-tuning 14.2, P-122), shared by the init and
# the tests. Needs log() from storage.sh.
#
# A console whose battery ran out must stay off. Without the guard the R36S went into a loop:
# the PMIC cut the power on undervoltage (or lume-power shut it down on a weak charger that
# could not hold the battery), the PMIC powered on again, and each boot spent what was left.
# So the init refuses to go on, before it touches the card, when the battery is below the boot
# minimum: one line in the kernel log and an immediate power off (busybox `poweroff -f`, the
# init is PID 1 and nothing is mounted for writing yet). With a charger the PMIC keeps
# charging while the console is off.
#
# The voltage is the reliable signal (the RK817 gauge read 53% at 3.42 V and 29% at 2.86 V on
# the R36S, task 14.1), but under load it sags (about 80-165 mOhm measured: 3.53 V at 1.30 A,
# 3.61 V at 0.37 A). So the guard works on an estimate of the open-circuit voltage:
#   est = voltage - current * BAT_IR_MOHM
# with the power_supply sign convention of both drivers (rk817_charger current_avg and
# axp20x_battery current_now: positive while charging, negative while discharging), so a
# discharge current raises the estimate and a charge current lowers it. No current reading:
# no compensation.
#
# Discharging: below 7% or 3.50 V estimated, power off. Charging: only the voltage counts
# (right after a deep discharge the gauge reads about 0% and would block every boot while it
# charges). The minimum is tied to the critical level of lume-power (`battery critical=5
# critical_mv=3450 ir_mohm=110` in /usr/share/lume/power/<console>.conf): the system powers off
# at 5% or 3.45 V, and the boot asks for 7% and 3.50 V. The gap keeps a battery that recovers
# at rest after that shutdown from letting the console boot back, only to be shut down again a
# minute later.
# Switched off in the image (BAT_GUARD=0) until the gauge and the estimate are calibrated
# (P-127; the user, 2026-11-22: without calibration it is not good), like lume-power's power
# off (PW_BAT_SHUTDOWN). 1 turns it on (the tests).
BAT_GUARD=${BAT_GUARD:-0}
BOOT_MIN_PCT=7
BOOT_MIN_UV=3500000
# internal resistance for the estimate, mOhm (the same default as lume-power's ir_mohm)
BAT_IR_MOHM=110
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

# bat_read_signed <file>: like bat_read, with an optional leading minus (a current)
bat_read_signed() {
	BAT_V=""
	[ -r "$1" ] || return 0
	read -r BAT_V 2>/dev/null < "$1" || [ -n "$BAT_V" ] || BAT_V=""
	case "${BAT_V#-}" in '' | *[!0-9]*) BAT_V="" ;; esac
	return 0
}

# battery_guard [power_supply class folder]: returns when the boot may go on; below the boot
# minimum it powers off ($BAT_POWEROFF, default `poweroff -f`) and only returns if that failed.
# No battery supply (the vm), an unknown status or values that cannot be read: the boot goes
# on. A few sysfs reads with the shell's own read, no process, no wait.
battery_guard() {
	local root="${1:-/sys/class/power_supply}" d t bat="" st mode cap uv ua est mv emv low=""
	[ "$BAT_GUARD" = 1 ] || return 0
	for d in "$root"/*; do
		read -r t 2>/dev/null < "$d/type" || continue
		[ "$t" = Battery ] && { bat=$d; break; }
	done
	[ -n "$bat" ] || return 0
	st=""
	read -r st 2>/dev/null < "$bat/status" || [ -n "$st" ] || return 0
	case "$st" in
	Discharging) mode=discharging ;;
	Charging | Full) mode=charging ;;
	"Not charging")
		# the RK817 says so when its current reads 0, the AXP when no discharge current flows:
		# discharging unless a charger (any other supply) is online
		mode=discharging
		for d in "$root"/*; do
			[ "$d" != "$bat" ] || continue
			bat_read "$d/online"
			[ "$BAT_V" != 1 ] || mode=charging
		done
		;;
	*) return 0 ;;
	esac
	bat_read "$bat/capacity"
	cap=$BAT_V
	# the RK817 of the R36S has no voltage_now nor current_now, only the _avg ones
	bat_read "$bat/voltage_now"
	[ -n "$BAT_V" ] || bat_read "$bat/voltage_avg"
	uv=$BAT_V
	[ -z "$uv" ] || [ "$uv" -ge "$BAT_PLAUSIBLE_UV" ] || uv=""
	bat_read_signed "$bat/current_now"
	[ -n "$BAT_V" ] || bat_read_signed "$bat/current_avg"
	ua=$BAT_V
	est=$uv
	# mA x mOhm = uV
	[ -z "$uv" ] || [ -z "$ua" ] || est=$((uv - ua / 1000 * BAT_IR_MOHM))
	[ "$mode" = discharging ] && [ -n "$cap" ] && [ "$cap" -lt "$BOOT_MIN_PCT" ] && low=1
	[ -n "$est" ] && [ "$est" -lt "$BOOT_MIN_UV" ] && low=1
	[ -n "$low" ] || return 0
	mv="?" emv="?"
	[ -z "$uv" ] || mv=$((uv / 1000))
	[ -z "$est" ] || emv=$((est / 1000))
	log "battery: ${cap:-?}% $mv mV est $emv mV $mode, below the boot minimum ($BOOT_MIN_PCT% or $((BOOT_MIN_UV / 1000)) mV est); powering off"
	${BAT_POWEROFF:-poweroff -f}
	log "ERROR: battery: power off failed; booting on"
	return 0
}
