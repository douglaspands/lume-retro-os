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
# The image runs the EMERGENCY guard only (the user, 2026-11-22): until the gauge and the
# estimate are calibrated (P-127), lume-power does not power off (PW_BAT_SHUTDOWN=0) and the
# guard does not use the percentage (BOOT_MIN_PCT=0: the gauge read 29% at 2.86 V). It still
# keeps a console whose battery is really empty from trying to boot over and over (P-122): at
# 3.30 V estimated the battery is empty (half a battery estimated 3.59 V at boot 253, 14.1),
# with or without a charger. The calibrated values (7% and 3.50 V, tied to lume-power's 5% and
# 3.45 V) come back with P-127; the tests cover both. BAT_GUARD=0 switches the guard off.
BAT_GUARD=${BAT_GUARD:-1}
BOOT_MIN_PCT=${BOOT_MIN_PCT:-0}
BOOT_MIN_UV=${BOOT_MIN_UV:-3300000}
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
	[ "$mode" = discharging ] && [ "$BOOT_MIN_PCT" -gt 0 ] && [ -n "$cap" ] && [ "$cap" -lt "$BOOT_MIN_PCT" ] && low=1
	[ -n "$est" ] && [ "$est" -lt "$BOOT_MIN_UV" ] && low=1
	[ -n "$low" ] || return 0
	mv="?" emv="?"
	[ -z "$uv" ] || mv=$((uv / 1000))
	[ -z "$est" ] || emv=$((est / 1000))
	t="$((BOOT_MIN_UV / 1000)) mV est"
	[ "$BOOT_MIN_PCT" = 0 ] || t="$BOOT_MIN_PCT% or $t"
	warn "battery: ${cap:-?}% $mv mV est $emv mV $mode, below the boot minimum ($t); powering off"
	${BAT_POWEROFF:-poweroff -f}
	log "ERROR: battery: power off failed; booting on"
	return 0
}
