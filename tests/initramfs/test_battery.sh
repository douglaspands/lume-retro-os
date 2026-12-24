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
#      [current file] [microamps]   ("-" leaves a file out)
mkps() {
	rm -rf "$PS" "$W/calls" "$W/log"
	mkdir -p "$PS/$1" "$PS/charger"
	echo Battery > "$PS/$1/type"
	[ "$2" = - ] || echo "$2" > "$PS/$1/status"
	[ "$3" = - ] || echo "$3" > "$PS/$1/capacity"
	[ "$4" = - ] || echo "$5" > "$PS/$1/$4"
	[ -z "${7:-}" ] || echo "$8" > "$PS/$1/$7"
	echo USB > "$PS/charger/type"
	echo "${6:-0}" > "$PS/charger/online"
}
run() { battery_guard "$PS" 2>"$W/log"; }
off() { [ -s "$W/calls" ]; }

### 0. the image runs the emergency guard (the user, 2026-11-22): voltage only, 3.30 V est
check "image defaults: guard on, no percent rule, 3.30 V" \
	'[ "$BAT_GUARD" = 1 ] && [ "$BOOT_MIN_PCT" = 0 ] && [ "$BOOT_MIN_UV" = 3300000 ]'
mkps rk817-battery Discharging 1 voltage_avg 3420000 0 current_avg -1500000; run
check "emergency: 1% but 3.42 V at 1.5 A out (3.585 V est, boot 253) boots" '! off'
mkps rk817-battery Discharging 29 voltage_avg 2860000 0 current_avg -400000; run
check "emergency: the gauge at 29% with 2.86 V (2.90 V est, boot 253 end) powers off" \
	'off && grep -qx "lume: battery: 29% 2860 mV est 2904 mV discharging, below the boot minimum (3300 mV est); powering off" "$W/log"'
mkps rk817-battery Charging 0 voltage_avg 3070000 1 current_avg 875000; run
check "emergency: charging at 0% and 3.07 V (the loop of 14.1) powers off" 'off'
mkps rk817-battery Charging 0 voltage_avg 3500000 1 current_avg 875000; run
check "emergency: charging at 0% and 3.50 V (3.40 V est) boots" '! off'
BAT_GUARD=0
mkps axp20x-battery Discharging 1 voltage_now 3000000; run
check "BAT_GUARD=0: 3.0 V discharging boots on, no log" '! off && [ ! -s "$W/log" ]'
# the rest of the file covers the calibrated guard (P-127): 7% and 3.50 V
BAT_GUARD=1 BOOT_MIN_PCT=7 BOOT_MIN_UV=3500000

### 1. below the minimum while discharging: one log line and the power off
mkps axp20x-battery Discharging 6 voltage_now 3700000; run
check "6% discharging: powers off" 'off'
check "6% discharging: logged with the percent, the voltage and the estimate" \
	'grep -qx "lume: battery: 6% 3700 mV est 3700 mV discharging, below the boot minimum (7% or 3500 mV est); powering off" "$W/log"'
check "the power off is forced (the init is PID 1)" 'grep -q "BAT_POWEROFF:-poweroff -f}" ../../initramfs/lib/battery.sh'
mkps axp20x-battery Discharging 40 voltage_now 3499000; run
check "3.499 V discharging at 40%, no current (the gauge is wrong near empty): powers off" 'off && grep -q "40% 3499 mV est 3499 mV" "$W/log"'
mkps rk817-battery Discharging 50 voltage_avg 3300000 0 current_avg -1000000; run
check "RK817: voltage_avg and current_avg, 3.30 V at 1 A out is 3.41 V est: powers off" 'off && grep -q "50% 3300 mV est 3410 mV discharging" "$W/log"'
mkps rk817-battery "Not charging" 3 voltage_avg 3800000 0; run
check "Not charging without a charger online counts as discharging" 'off && grep -q " discharging, " "$W/log"'

### 2. the current compensation: v - I*R, I positive charging, negative discharging
mkps rk817-battery Discharging 53 voltage_avg 3420000 0 current_avg -1500000; run
check "boot 253 of 14.1: 3.42 V at 1.5 A out is 3.585 V est: boots" '! off && [ ! -s "$W/log" ]'
mkps axp20x-battery Discharging 60 voltage_now 3450000 0 current_now -500000; run
check "AXP current_now: 3.45 V at 0.5 A out is 3.505 V est: boots" '! off'
mkps axp20x-battery Discharging 60 voltage_now 3440000 0 current_now -500000; run
check "AXP: 3.44 V at 0.5 A out is 3.495 V est: powers off" 'off && grep -q "3440 mV est 3495 mV" "$W/log"'
mkps axp20x-battery Discharging 60 voltage_now 3800000 0 current_now garbage; run
check "garbage current: no compensation, 3.80 V boots" '! off'
mkps axp20x-battery Discharging 60 voltage_now 3480000 0 current_now x-5; run
check "garbage current: no compensation, 3.48 V powers off" 'off && grep -q "3480 mV est 3480 mV" "$W/log"'

### 3. charging: only the estimated voltage counts (the PMIC charges while the console is off)
mkps rk817-battery Charging 3 voltage_avg 3550000 1 current_avg 1000000; run
check "charging 3.55 V at 1 A in is 3.44 V est: powers off, says charging" \
	'off && grep -qx "lume: battery: 3% 3550 mV est 3440 mV charging, below the boot minimum (7% or 3500 mV est); powering off" "$W/log"'
mkps rk817-battery Charging 0 voltage_avg 3700000 1 current_avg 1000000; run
check "charging at 0% (the gauge after a deep discharge) but 3.59 V est: boots" '! off && [ ! -s "$W/log" ]'
mkps rk817-battery Charging 0 voltage_avg 3070000 1 current_avg 500000; run
check "the loop of 14.1: charging at 0% and 3.07 V: powers off" 'off && grep -q "charging" "$W/log"'
mkps axp20x-battery Full 100 voltage_now 4150000 1; run
check "full: boots" '! off'
mkps rk817-battery "Not charging" 3 voltage_avg 3600000 1; run
check "Not charging with a charger online, 3% and 3.60 V: boots (no capacity rule)" '! off'
mkps rk817-battery "Not charging" 50 voltage_avg 3400000 1; run
check "Not charging with a charger online, 3.40 V: powers off, says charging" 'off && grep -q " charging, " "$W/log"'

### 4. at or above the minimum: the boot goes on
mkps axp20x-battery Discharging 7 voltage_now 3500000; run
check "exactly 7% and 3.50 V: boots" '! off && [ ! -s "$W/log" ]'
mkps axp20x-battery Charging 1 voltage_now 3600000 1 current_now 500000; run
check "charging at 1% and 3.545 V est: boots" '! off && [ ! -s "$W/log" ]'

### 5. no battery (the vm) or nothing to read: the boot goes on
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
check "garbage capacity, low voltage: the voltage still counts" 'off && grep -q "?% 3200 mV est 3200 mV" "$W/log"'
mkps axp20x-battery Discharging 50 - - 0 current_now -500000; run
check "a current but no voltage: boots at 50%" '! off'

### 6. the init: right after the libraries, before the card is searched or mounted
INIT=../../initramfs/init
line_of() { grep -n "$1" "$INIT" | head -n1 | cut -d: -f1; }
check "init: sources battery.sh after storage.sh (log)" '[ "$(line_of "^\. /lib/battery.sh$")" -gt "$(line_of "^\. /lib/storage.sh$")" ]'
check "init: one call, on its own line" '[ "$(grep -c "battery_guard" "$INIT")" = 1 ] && grep -qx "battery_guard" "$INIT"'
check "init: after /sys is mounted" '[ "$(line_of "^battery_guard$")" -gt "$(line_of "mount -t sysfs")" ]'
check "init: before the disk search, setup_storage and every mount of the card" \
	'[ "$(line_of "^battery_guard$")" -lt "$(line_of "(find_disk ")" ] && [ "$(line_of "^battery_guard$")" -lt "$(line_of "setup_storage")" ] && [ "$(line_of "^battery_guard$")" -lt "$(line_of "mount_roms()")" ]'
check "lib: no sleep, no mount, no wait, no write" '! grep -v "^[[:space:]]*#" ../../initramfs/lib/battery.sh | grep -Eq "sleep|mount|wait|udevadm|settle|> *\""'
check "lib: emergency defaults in the image (voltage only, 3.30 V) and the 110 mOhm estimate" \
	'grep -q "^BAT_GUARD=\${BAT_GUARD:-1}$" ../../initramfs/lib/battery.sh && grep -q "^BOOT_MIN_PCT=\${BOOT_MIN_PCT:-0}$" ../../initramfs/lib/battery.sh && grep -q "^BOOT_MIN_UV=\${BOOT_MIN_UV:-3300000}$" ../../initramfs/lib/battery.sh && grep -q "^BAT_IR_MOHM=110$" ../../initramfs/lib/battery.sh'
check "initramfs build copies battery.sh" 'grep -q "\"battery.sh\"" ../../src/lume_tool/initramfs.py'

rm -rf "$W"
echo "battery: $FAILS failure(s)"
[ "$FAILS" -eq 0 ]
