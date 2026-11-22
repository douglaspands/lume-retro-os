#!/bin/busybox sh
# Tests of the battery boot guard of the initramfs (game-experience-tuning 14.2, P-122) on a
# fake sysfs. Runs in the builder container: busybox sh tests/initramfs/test_battery.sh
set -u
cd "$(dirname "$0")"
. ../../initramfs/lib/storage.sh
. ../../initramfs/lib/battery.sh
export TMPDIR=$(mktemp -d)
W=$TMPDIR
FAILS=0
ok()   { echo "PASS $1"; }
fail() { echo "FAIL $1"; FAILS=$((FAILS + 1)); }
check() { if eval "$2"; then ok "$1"; else fail "$1"; fi; }

PS=$W/power_supply
# the fake poweroff records the call; the guard returns after it (a real one never returns)
BAT_POWEROFF="fake_poweroff"
fake_poweroff() { echo "poweroff $*" >> "$W/calls"; }

# mkps <driver dir> <status> <capacity> <voltage file> <microvolts> [charger online]
# ("-" leaves a file out)
mkps() {
	rm -rf "$PS" "$W/calls" "$W/log"
	mkdir -p "$PS/$1" "$PS/charger"
	echo Battery > "$PS/$1/type"
	[ "$2" = - ] || echo "$2" > "$PS/$1/status"
	[ "$3" = - ] || echo "$3" > "$PS/$1/capacity"
	[ "$4" = - ] || echo "$5" > "$PS/$1/$4"
	echo USB > "$PS/charger/type"
	echo "${6:-0}" > "$PS/charger/online"
}
run() { battery_guard "$PS" 2>"$W/log"; }
off() { [ -s "$W/calls" ]; }

### 1. below the minimum while discharging: one log line and the power off
mkps axp20x-battery Discharging 6 voltage_now 3700000; run
check "6% discharging: powers off" 'off'
check "6% discharging: logged with the percent and the voltage" \
	'grep -qx "lume: battery: 6% 3700 mV discharging, below the boot minimum (7% or 3500 mV); powering off" "$W/log"'
check "the power off is forced (the init is PID 1)" 'grep -q "BAT_POWEROFF:-poweroff -f}" ../../initramfs/lib/battery.sh'
mkps axp20x-battery Discharging 40 voltage_now 3499000; run
check "3.499 V discharging at 40% (the gauge is wrong near empty): powers off" 'off && grep -q "40% 3499 mV" "$W/log"'
mkps rk817-battery Discharging 50 voltage_avg 3400000; run
check "RK817: voltage_avg when there is no voltage_now" 'off && grep -q "50% 3400 mV" "$W/log"'
mkps rk817-battery "Not charging" 3 voltage_avg 3800000 0; run
check "Not charging without a charger online counts as discharging" 'off'

### 2. at or above the minimum, or charging: the boot goes on
mkps axp20x-battery Discharging 7 voltage_now 3500000; run
check "exactly 7% and 3.50 V: boots" '! off && [ ! -s "$W/log" ]'
for st in Charging Full; do
	mkps axp20x-battery "$st" 1 voltage_now 3300000; run
	check "$st at 1% and 3.30 V: boots" '! off && [ ! -s "$W/log" ]'
done
mkps rk817-battery "Not charging" 3 voltage_avg 3400000 1; run
check "Not charging with a charger online: boots" '! off'

### 3. no battery (the vm) or nothing to read: the boot goes on
rm -rf "$PS" "$W/calls"; mkdir -p "$PS"; run
check "empty power_supply folder: boots" '! off && [ ! -s "$W/log" ]'
rm -rf "$PS"; run
check "no power_supply folder: boots" '! off'
mkps axp20x-battery - 3 voltage_now 3300000; run
check "no status file: boots" '! off'
mkps axp20x-battery Unknown 3 voltage_now 3300000; run
check "Unknown status: boots" '! off'
mkps axp20x-battery Discharging garbage voltage_now x1; run
check "garbage capacity and voltage: boots" '! off'
mkps axp20x-battery Discharging - - -; run
check "no capacity and no voltage files: boots" '! off'
mkps axp20x-battery Discharging 50 voltage_now 0; run
check "voltage 0 (not measured yet) is no reading: boots at 50%" '! off'
mkps axp20x-battery Discharging -5 voltage_now 3800000; run
check "negative capacity is no reading: boots on the voltage" '! off'
mkps axp20x-battery Discharging bad voltage_now 3200000; run
check "garbage capacity, low voltage: the voltage still counts" 'off && grep -q "?% 3200 mV" "$W/log"'

### 4. the init: right after the libraries, before the card is searched or mounted
INIT=../../initramfs/init
line_of() { grep -n "$1" "$INIT" | head -n1 | cut -d: -f1; }
check "init: sources battery.sh after storage.sh (log)" '[ "$(line_of "^\. /lib/battery.sh$")" -gt "$(line_of "^\. /lib/storage.sh$")" ]'
check "init: one call, on its own line" '[ "$(grep -c "battery_guard" "$INIT")" = 1 ] && grep -qx "battery_guard" "$INIT"'
check "init: after /sys is mounted" '[ "$(line_of "^battery_guard$")" -gt "$(line_of "mount -t sysfs")" ]'
check "init: before the disk search, setup_storage and every mount of the card" \
	'[ "$(line_of "^battery_guard$")" -lt "$(line_of "find_disk()")" ] && [ "$(line_of "^battery_guard$")" -lt "$(line_of "setup_storage")" ] && [ "$(line_of "^battery_guard$")" -lt "$(line_of "mount_roms()")" ]'
check "lib: no sleep, no mount, no wait, no write" '! grep -v "^[[:space:]]*#" ../../initramfs/lib/battery.sh | grep -Eq "sleep|mount|wait|udevadm|settle|> *\""'
check "lib: thresholds tied to lume-power critical (5% and 3.45 V)" \
	'grep -q "^BOOT_MIN_PCT=7$" ../../initramfs/lib/battery.sh && grep -q "^BOOT_MIN_UV=3500000$" ../../initramfs/lib/battery.sh'
check "initramfs build copies battery.sh" 'grep -q "\"battery.sh\"" ../../src/lume_tool/initramfs.py'

rm -rf "$W"
echo "battery: $FAILS failure(s)"
[ "$FAILS" -eq 0 ]
