#!/bin/sh
# device-fixes task 8.3 (D11): the lume-sleep service of lume-power. Runs in busybox (builder
# container, as root) on a fake sysfs (plain files), with a fake lume-input that answers the
# phase file, fake lume-clock, nmcli, sync and poweroff, and a fake session.
set -u
cd "$(dirname "$0")/../.."
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

S=$PWD/aports/lume-power/files/usr/libexec/lume/lume-sleep
L=$W/libexec
mkdir -p "$L" "$W/bin" "$W/run" "$W/conf" "$W/logs"
ln -s "$PWD/aports/lume-core/files/usr/libexec/lume/lib.sh" "$L/lib.sh"
ln -s "$PWD/aports/lume-core/files/usr/libexec/lume/logs.sh" "$L/logs.sh"
DIR=$W/run/sleep
SYS=$W/sys
T=$W/trace
export SL_LIBDIR=$L SL_RUN=$W/run LUME_SLEEP_DIR=$DIR LUME_SLEEP_CONF=$W/conf SL_SYS=$SYS
export SL_GROUP=nobody SL_KMSG=$W/kmsg SL_WAIT=10 SL_USB_DELAY=0.5 SL_POWEROFF=$W/bin/poweroff
export SL_POWEROFF_WAIT=0.5 SL_SESSION_PID=$W/run/frontend.pid SL_CLOCK=$W/bin/lume-clock
# lume-power's FIFO at its default place under SL_RUN: power/cmd (the contract, 3.2)
export SL_NMCLI=$W/bin/nmcli SL_SYNC=$W/bin/sync SL_TRACE=$T
export BOARD_FILE=$W/board LOGS_RAM=$W/logs CALLS=$W/calls WIFI=$W/wifi

# fake commands: each call goes to $CALLS
printf '#!/bin/sh\necho "clock $*" >> "$CALLS"\n' >"$W/bin/lume-clock"
printf '#!/bin/sh\necho sync >> "$CALLS"\n' >"$W/bin/sync"
printf '#!/bin/sh\necho poweroff >> "$CALLS"\n' >"$W/bin/poweroff"
cat >"$W/bin/nmcli" <<'EOF'
#!/bin/sh
echo "nmcli $*" >> "$CALLS"
case "$*" in
"radio wifi") cat "$WIFI" ;;
"radio wifi off") echo disabled > "$WIFI" ;;
"radio wifi on") echo enabled > "$WIFI" ;;
esac
EOF
chmod +x "$W/bin/"*
mkdir -p "$W/run/power"
mkfifo "$W/run/power/cmd"
# a reader that keeps the FIFO of lume-power open, as the service does
exec 5<>"$W/run/power/cmd"

# fake sysfs
reset_sys() {
	rm -rf "$SYS"
	mkdir -p "$SYS/class/backlight/backlight" "$SYS/kernel/config/usb_gadget/lume" "$SYS/power"
	echo 7 >"$SYS/class/backlight/backlight/brightness"
	echo musb-hdrc.1.auto >"$SYS/kernel/config/usb_gadget/lume/UDC"
	: >"$SYS/power/state"
	echo "[s2idle]" >"$SYS/power/mem_sleep"
}

# fake lume-input: answers each new `phase suspend <seq>` in `clients` (by rename, as root);
# $1: ok | timeout | spam (answers ok and also makes a second suspend request)
fake_input() {
	(
		last=
		while :; do
			p=
			read -r p <"$DIR/phase" 2>/dev/null
			case $p in
			"suspend "*)
				s=${p#suspend }
				if [ "$s" != "$last" ]; then
					last=$s
					# the state the clients see while they are asked (the contract, 3.2)
					cp "$DIR/state" "$W/suspending.state" 2>/dev/null
					case $1 in
					timeout) printf 'suspend %s timeout 0/1\n' "$s" >"$W/c.tmp" ;;
					*) printf 'suspend %s ok 1/1\n' "$s" >"$W/c.tmp" ;;
					esac
					[ "$1" != spam ] || : >"$DIR/suspend"
					mv -f "$W/c.tmp" "$DIR/clients"
				fi
				;;
			esac
			sleep 0.05
		done
	) &
	FI=$!
}
stop_input() { kill "$FI" 2>/dev/null; wait "$FI" 2>/dev/null; }

fresh() {  # a fresh boot: folder, private state, logs, trace
	rm -rf "$DIR" "$W/run"/sleep.* "$W/logs"/* "$T" "$CALLS" "$W/kmsg"
	mkdir -p "$DIR"
	echo awake >"$W/run/sleep.status"
	: >"$T"; : >"$CALLS"; : >"$W/kmsg"
	echo enabled >"$WIFI"
	echo ga36 >"$BOARD_FILE"
	reset_sys
}
request() {  # request <name>: the file and the inotifyd call
	: >"$DIR/$1"
	busybox sh "$S" w "$DIR" "$1"
}
AWAKE=$(printf 'version 1\nphase awake')
events() { cat "$LOGS_RAM/events.pending" 2>/dev/null; }
has_event() { events | grep -q " sleep $1\$"; }
trace() { tr '\n' '|' <"$T"; }
fifo_lines() {  # what reached lume-power's FIFO
	local l out=
	while read -t 1 -r l <&5; do out="$out$l|"; [ "$l" != resume ] || break; done
	echo "$out"
}

### 1. the whole sequence, in order
fresh
fake_input ok
request suspend
stop_input
UDC_AT_RETURN=$(cat "$SYS/kernel/config/usb_gadget/lume/UDC")
EXP="phase suspend 1|clients suspend 1 ok 1/1|run $W/bin/lume-clock save|run $W/bin/sync|write class/backlight/backlight/brightness 0|run $W/bin/nmcli radio wifi off|power suspend|write kernel/config/usb_gadget/lume/UDC |write power/state freeze|power resume|run $W/bin/nmcli radio wifi on|write class/backlight/backlight/brightness 7|phase resume 1|"
check "suspend: the steps in the D11 order and back in reverse" '[ "$(trace)" = "$EXP" ]'
check "suspend: the clock hook, sync and Wi-Fi off/on ran" \
	'[ "$(tr "\n" "|" <"$CALLS")" = "clock save|sync|nmcli radio wifi|nmcli radio wifi off|nmcli radio wifi on|" ]'
check "suspend: the governor got suspend and resume on its FIFO" '[ "$(fifo_lines)" = "suspend|resume|" ]'
check "suspend: freeze written to /sys/power/state (GA36 mode)" '[ "$(cat "$SYS/power/state")" = freeze ]'
check "suspend: mem_sleep untouched in freeze" '[ "$(cat "$SYS/power/mem_sleep")" = "[s2idle]" ]'
check "suspend: the screen is back at its level" '[ "$(cat "$SYS/class/backlight/backlight/brightness")" = 7 ]'
check "suspend: the Wi-Fi radio is back on" '[ "$(cat "$WIFI")" = enabled ]'
check "suspend: events OK suspend freeze and OK resume after <s>" \
	'has_event "OK suspend freeze" && events | grep -Eq " sleep OK resume after [0-9]+$" && ! events | grep -q " sleep FAIL"'
check "suspend: phase resume 1 and status awake" \
	'[ "$(cat "$DIR/phase")" = "resume 1" ] && [ "$(cat "$DIR/state")" = "$AWAKE" ] && [ "$(cat "$W/run/sleep.status")" = awake ]'
# the state of the contract (lume-integration 3.2), the same text as lume-core's
# sleep::Status::to_state (the_state_is_the_contract_text_of_the_service): no pid for a handler
# run by hand, no published `status` any more
check "state: suspending 1 while the clients are asked, awake after, whole lines" \
	'[ "$(cat "$W/suspending.state")" = "$(printf "version 1\nphase suspending\nseq 1")" ] && [ "$(tail -c 1 "$DIR/state" | wc -l)" -eq 1 ] && [ ! -e "$DIR/status" ]'
check "suspend: the request file is gone" '[ ! -e "$DIR/suspend" ]'
check "usb: still unbound when the screen comes back" '[ -z "$UDC_AT_RETURN" ]'
sleep 0.8
check "usb: bound again ~1 s later, in the background" \
	'[ "$(cat "$SYS/kernel/config/usb_gadget/lume/UDC")" = musb-hdrc.1.auto ] && grep -qx "usb rebound musb-hdrc.1.auto" "$T"'

### 2. the wake guard and the sequence number
request suspend
check "guard: a suspend right after the wake is the waking press, dropped" \
	'grep -q "lume-sleep: suspend request dropped: the press that woke the console" "$W/kmsg" && ! grep -q "phase suspend 2" "$T"'
sleep 1.1
fake_input ok
request suspend
stop_input
check "guard: past 1 s the next suspend runs, with sequence 2" '[ "$(cat "$DIR/phase")" = "resume 2" ]'
sleep 0.8

### 3. a mute client, and lume-input not answering
fresh
fake_input timeout
request suspend
stop_input
check "mute client: lume-input's timeout is logged and the suspension goes on" \
	'has_event "FAIL clients: 0/1 answered within 2s" && has_event "OK suspend freeze" && grep -q "^write power/state freeze$" "$T"'
fresh
t0=$(date +%s)
request suspend
t1=$(date +%s)
check "no lume-input: suspends after its own deadline" \
	'has_event "FAIL clients: lume-input did not answer within 3s" && has_event "OK suspend freeze" && [ $((t1 - t0)) -le 4 ]'
sleep 0.8
fresh
# a clients file that is not root's (the game group can create files in the folder) does not
# count; the planter answers right after the phase
(
	while [ "$(cat "$DIR/phase" 2>/dev/null)" != "suspend 1" ]; do sleep 0.05; done
	printf 'suspend 1 ok 1/1\n' >"$W/planted"
	chown nobody "$W/planted"
	mv "$W/planted" "$DIR/clients"
) &
request suspend
wait
check "planted clients: a file not owned by root is ignored" \
	'has_event "FAIL clients: lume-input did not answer within 3s" && grep -qx "clients none" "$T"'
fifo_lines >/dev/null
sleep 0.8

### 4. the kernel refuses: everything back, the screen on
fresh
rm -f "$SYS/power/state"
mkdir "$SYS/power/state"
fake_input ok
request suspend
stop_input
check "kernel refusal: the failed suspend event with the reason" \
	'has_event "FAIL suspend freeze: write /sys/power/state failed (Is a directory)"'
check "kernel refusal: no resume event" '! events | grep -q " sleep OK resume"'
check "kernel refusal: the screen is on again at its level" '[ "$(cat "$SYS/class/backlight/backlight/brightness")" = 7 ]'
check "kernel refusal: Wi-Fi back, governor back, clients resumed, status awake" \
	'[ "$(cat "$WIFI")" = enabled ] && grep -qx "power resume" "$T" && [ "$(cat "$DIR/phase")" = "resume 1" ] && [ "$(cat "$DIR/state")" = "$AWAKE" ]'
fifo_lines >/dev/null
sleep 0.8
check "kernel refusal: the gadget bound again" '[ "$(cat "$SYS/kernel/config/usb_gadget/lume/UDC")" = musb-hdrc.1.auto ]'
fake_input ok
request suspend
stop_input
check "kernel refusal: no wake guard after it (the next request runs)" '[ "$(cat "$DIR/phase")" = "resume 2" ]'
fifo_lines >/dev/null
sleep 0.8

### 5. mem mode, and the console file
fresh
echo r36s >"$BOARD_FILE"
printf '# test\nmode mem # measured\n' >"$W/conf/r36s.conf"
fake_input ok
request suspend
stop_input
check "mem: deep to mem_sleep, then mem to state" \
	'grep -n "" "$T" | grep -q "write power/mem_sleep deep" && [ "$(cat "$SYS/power/mem_sleep")" = deep ] && [ "$(cat "$SYS/power/state")" = mem ] && has_event "OK suspend mem"'
check "mem: mem_sleep before state" '[ "$(grep -n "^write power/mem_sleep" "$T" | cut -d: -f1)" -lt "$(grep -n "^write power/state" "$T" | cut -d: -f1)" ]'
fifo_lines >/dev/null
sleep 0.8
fresh
printf 'mode deep\n' >"$W/conf/ga36.conf"
fake_input ok
request suspend
stop_input
check "mode: a bad value gives freeze" '[ "$(cat "$SYS/power/state")" = freeze ]'
rm -f "$W/conf/ga36.conf"
fifo_lines >/dev/null
sleep 0.8

### 5b. wakeup sources (task 8.1): the listed ones off around the suspension, the rest untouched
nowake_sys() {  # fake devices with a power/wakeup switch
	for d in class/power_supply/usb class/power_supply/bat bus/platform/devices/rtc.1.auto \
		bus/platform/devices/rtc.2.auto bus/platform/devices/pek bus/platform/devices/idle; do
		mkdir -p "$SYS/$d/power"
		echo enabled >"$SYS/$d/power/wakeup"
	done
	echo disabled >"$SYS/bus/platform/devices/idle/power/wakeup"
}
fresh
nowake_sys
cat >"$W/conf/ga36.conf" <<'EOF'
mode freeze
nowake class/power_supply/usb   # the charger
nowake class/power_supply/bat
nowake bus/platform/devices/rtc.*
nowake bus/platform/devices/idle
nowake bus/platform/devices/missing
nowake /sys/bus/platform/devices/pek
nowake bus/platform/devices/../devices/pek
nowake two words here
EOF
# what each switch reads while the console sleeps: /sys/power/state is a FIFO, so the write of
# the mode blocks until this reader opens it, after copying the switches (the trace line of a
# write comes before the write itself)
rm -f "$SYS/power/state"
mkfifo "$W/state.fifo"
ln -s "$W/state.fifo" "$SYS/power/state"
(
	n=0
	while [ $n -lt 200 ] && ! grep -q "^write power/state" "$T"; do sleep 0.05; n=$((n + 1)); done
	for d in class/power_supply/usb class/power_supply/bat bus/platform/devices/rtc.1.auto \
		bus/platform/devices/rtc.2.auto bus/platform/devices/pek bus/platform/devices/idle; do
		printf '%s=%s|' "${d##*/}" "$(cat "$SYS/$d/power/wakeup")"
	done >"$W/asleep"
	cp "$DIR/state" "$W/asleep.state"
	read -r _ <"$W/state.fifo"
) &
RD=$!
fake_input ok
request suspend
stop_input
wait "$RD"
check "state: suspended 1 in freeze while the console sleeps" \
	'[ "$(cat "$W/asleep.state")" = "$(printf "version 1\nphase suspended\nseq 1\nmode freeze")" ]'
check "wakeup: the listed sources are disabled while asleep, the power key and the rest untouched" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|pek=enabled|idle=disabled|" ]'
check "wakeup: enabled again after the wake, the one already disabled stays so" \
	'[ "$(for d in class/power_supply/usb class/power_supply/bat bus/platform/devices/rtc.1.auto bus/platform/devices/rtc.2.auto bus/platform/devices/pek bus/platform/devices/idle; do cat "$SYS/$d/power/wakeup"; done | tr "\n" " ")" = "enabled enabled enabled enabled enabled disabled " ]'
check "wakeup: disabled after the gadget unbind, before the kernel; enabled first on the way back" \
	'[ "$(grep -n "^write kernel/config/usb_gadget/lume/UDC" "$T" | cut -d: -f1)" -lt "$(grep -n "^write class/power_supply/usb/power/wakeup disabled" "$T" | cut -d: -f1)" ] && [ "$(grep -n "^write bus/platform/devices/rtc.2.auto/power/wakeup disabled" "$T" | cut -d: -f1)" -lt "$(grep -n "^write power/state" "$T" | cut -d: -f1)" ] && [ "$(grep -n "^write power/state" "$T" | cut -d: -f1)" -lt "$(grep -n "^write class/power_supply/usb/power/wakeup enabled" "$T" | cut -d: -f1)" ] && [ "$(grep -n "^write bus/platform/devices/rtc.2.auto/power/wakeup enabled" "$T" | cut -d: -f1)" -lt "$(grep -n "^power resume" "$T" | cut -d: -f1)" ]'
check "wakeup: absolute and parent paths are refused and logged, nothing written outside" \
	'has_event "FAIL wakeup: refused path /sys/bus/platform/devices/pek" && has_event "FAIL wakeup: refused path bus/platform/devices/../devices/pek" && ! grep -q "devices/pek" "$T" && ! grep -q "devices/idle" "$T"'
check "wakeup: a missing folder and a bad line are skipped, the suspension runs" \
	'has_event "OK suspend freeze" && events | grep -q " sleep OK resume after" && [ "$(events | grep -c " sleep FAIL")" = 2 ]'
rm -f "$SYS/power/state" "$W/state.fifo" "$W/asleep"
fifo_lines >/dev/null
sleep 0.8
# a refusal of the kernel gives the switches back too
fresh
nowake_sys
rm -f "$SYS/power/state"
mkdir "$SYS/power/state"
fake_input ok
request suspend
stop_input
check "wakeup: the kernel refusal enables the sources again" \
	'grep -q "^write class/power_supply/usb/power/wakeup disabled" "$T" && [ "$(cat "$SYS/class/power_supply/usb/power/wakeup")" = enabled ] && [ "$(cat "$SYS/bus/platform/devices/rtc.1.auto/power/wakeup")" = enabled ] && has_event "FAIL suspend freeze: write /sys/power/state failed (Is a directory)"'
rm -f "$W/conf/ga36.conf"
fifo_lines >/dev/null
sleep 0.8
# the files of the image: the power key and the R36S PMIC are never listed
check "wakeup: the image files list the charger, the battery and the RTC, never the power key" \
	'grep -qx "nowake class/power_supply/axp20x-usb" aports/lume-power/files/usr/share/lume/sleep/ga36.conf && grep -qx "nowake class/power_supply/rk817-charger" aports/lume-power/files/usr/share/lume/sleep/r36s.conf && ! grep -E "^nowake .*(pek|pwrkey|0020|i2c)" aports/lume-power/files/usr/share/lume/sleep/*.conf'

### 5c. RTC test wake (game-experience-tuning task 9.5)
test_wake_sys() {
	nowake_sys
	mkdir -p "$SYS/class/rtc/rtc0"
	: >"$SYS/class/rtc/rtc0/wakealarm"
	ln -s ../../../bus/platform/devices/rtc.1.auto "$SYS/class/rtc/rtc0/device"
	cat >"$W/conf/ga36.conf" <<'EOF'
mode freeze
nowake class/power_supply/usb
nowake class/power_supply/bat
nowake bus/platform/devices/rtc.*
EOF
}
test_wake_run() {
	rm -f "$SYS/power/state" "$W/state.fifo" "$W/asleep"
	mkfifo "$W/state.fifo"
	ln -s "$W/state.fifo" "$SYS/power/state"
	(
		n=0
		while [ $n -lt 200 ] && ! grep -q "^write power/state" "$T"; do sleep 0.05; n=$((n + 1)); done
		for d in class/power_supply/usb class/power_supply/bat \
			bus/platform/devices/rtc.1.auto bus/platform/devices/rtc.2.auto; do
			printf '%s=%s|' "${d##*/}" "$(cat "$SYS/$d/power/wakeup")"
		done >"$W/asleep"
		read -r _ <"$W/state.fifo"
	) &
	RD=$!
	fake_input ok
	request suspend
	stop_input
	wait "$RD"
	rm -f "$SYS/power/state" "$W/state.fifo"
	fifo_lines >/dev/null
	sleep 0.8
}

# valid root-owned 0600 file: keeps rtc0 out of nowake, arms wakealarm, removes file
fresh
test_wake_sys
printf '5\n' >"$W/run/sleep.test-wake"
chown 0:0 "$W/run/sleep.test-wake"
chmod 600 "$W/run/sleep.test-wake"
test_wake_run
check "test wake: valid root 0600 file keeps rtc0 enabled while charger/bat/other rtc go disabled" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=enabled|rtc.2.auto=disabled|" ]'
check "test wake: wakealarm cleared with 0 then armed with +5, file removed, event emitted" \
	'grep -qx "write class/rtc/rtc0/wakealarm 0" "$T" && grep -qx "write class/rtc/rtc0/wakealarm +5" "$T" && [ "$(grep -n "^write class/rtc/rtc0/wakealarm 0$" "$T" | cut -d: -f1)" -lt "$(grep -n "^write class/rtc/rtc0/wakealarm +5$" "$T" | cut -d: -f1)" ] && [ "$(cat "$SYS/class/rtc/rtc0/wakealarm")" = "+5" ] && [ ! -e "$W/run/sleep.test-wake" ] && has_event "OK test wake armed 5"'
rm -f "$W/asleep"

# next suspend without file returns to normal: RTC goes into nowake again
fresh
test_wake_sys
test_wake_run
check "test wake: without the file, RTC goes back into nowake as normal" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|" ] && ! grep -q "wakealarm" "$T" && ! events | grep -q "test wake"'
rm -f "$W/asleep"

# rtc0 starting disabled is enabled for the test wake and restored disabled on resume
fresh
test_wake_sys
echo disabled >"$SYS/bus/platform/devices/rtc.1.auto/power/wakeup"
printf '3\n' >"$W/run/sleep.test-wake"
chown 0:0 "$W/run/sleep.test-wake"
chmod 600 "$W/run/sleep.test-wake"
test_wake_run
check "test wake: disabled rtc0 wakeup is enabled while asleep and restored on resume" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=enabled|rtc.2.auto=disabled|" ] && [ "$(cat "$SYS/bus/platform/devices/rtc.1.auto/power/wakeup")" = disabled ] && has_event "OK test wake armed 3"'
rm -f "$W/asleep"

# wrong owner (nobody) is ignored and logged; RTC stays in nowake
fresh
test_wake_sys
printf '5\n' >"$W/run/sleep.test-wake"
chown nobody "$W/run/sleep.test-wake"
chmod 600 "$W/run/sleep.test-wake"
test_wake_run
check "test wake: file owned by non-root is ignored, logged, and RTC stays disabled" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|" ] && ! grep -q "wakealarm" "$T" && [ ! -s "$SYS/class/rtc/rtc0/wakealarm" ] && events | grep -q " sleep FAIL test wake: owner .* is not 0, ignored"'
rm -f "$W/asleep"

# wrong permissions (0644) is ignored and logged; RTC stays in nowake
fresh
test_wake_sys
printf '5\n' >"$W/run/sleep.test-wake"
chown 0:0 "$W/run/sleep.test-wake"
chmod 644 "$W/run/sleep.test-wake"
test_wake_run
check "test wake: file with mode 0644 is ignored, logged, and RTC stays disabled" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|" ] && ! grep -q "wakealarm" "$T" && has_event "FAIL test wake: mode 644 is not 0600, ignored"'
rm -f "$W/asleep"

# symlink is ignored and logged; RTC stays in nowake
fresh
test_wake_sys
printf '5\n' >"$W/wake.target"
chown 0:0 "$W/wake.target"
chmod 600 "$W/wake.target"
ln -s "$W/wake.target" "$W/run/sleep.test-wake"
test_wake_run
check "test wake: symlink is ignored, logged, and RTC stays disabled" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|" ] && ! grep -q "wakealarm" "$T" && has_event "FAIL test wake: symlink ignored"'
rm -f "$W/asleep" "$W/wake.target"

# invalid content (0, negative, non-numeric, extra token) is ignored and logged
for bad_val in "0" "-4" "abc" "5 10" ""; do
	fresh
	test_wake_sys
	printf '%s\n' "$bad_val" >"$W/run/sleep.test-wake"
	chown 0:0 "$W/run/sleep.test-wake"
	chmod 600 "$W/run/sleep.test-wake"
	test_wake_run
	check "test wake: invalid duration ($bad_val) is ignored and RTC stays disabled" \
		'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|" ] && ! grep -q "wakealarm" "$T" && has_event "FAIL test wake: invalid duration, ignored"'
	rm -f "$W/asleep"
done

# missing wakealarm logs failure and disables RTC wakeup without creating a spurious file
fresh
test_wake_sys
rm -f "$SYS/class/rtc/rtc0/wakealarm"
printf '5\n' >"$W/run/sleep.test-wake"
chown 0:0 "$W/run/sleep.test-wake"
chmod 600 "$W/run/sleep.test-wake"
test_wake_run
check "test wake: missing wakealarm logs failure, consumes file, and disables RTC" \
	'[ "$(cat "$W/asleep")" = "usb=disabled|bat=disabled|rtc.1.auto=disabled|rtc.2.auto=disabled|" ] && [ ! -e "$SYS/class/rtc/rtc0/wakealarm" ] && [ ! -e "$W/run/sleep.test-wake" ] && has_event "FAIL test wake: class/rtc/rtc0/wakealarm missing"'
rm -f "$W/asleep" "$W/conf/ga36.conf"

### 6. what is missing is skipped: no clock hook, no Wi-Fi, no gadget, no backlight, no lume-power
fresh
rm -rf "$SYS/class/backlight" "$SYS/kernel"
echo disabled >"$WIFI"
mv "$W/bin/lume-clock" "$W/lume-clock.off"
exec 5>&-
rm -f "$W/run/power/cmd"
fake_input ok
request suspend
stop_input
check "missing pieces: no clock, no Wi-Fi change, no unbind" \
	'! grep -q "^clock" "$CALLS" && ! grep -q "radio wifi off" "$CALLS" && ! grep -q "usb_gadget" "$T"'
check "missing pieces: only the governor is logged (no lume-power FIFO), the suspension runs" \
	'has_event "FAIL governor: power service not running" && [ "$(events | grep -c " sleep FAIL")" = 1 ] && has_event "OK suspend freeze"'
mv "$W/lume-clock.off" "$W/bin/lume-clock"
mkfifo "$W/run/power/cmd"
exec 5<>"$W/run/power/cmd"

### 7. a second request during the sequence, and a busy status
fresh
fake_input spam
request suspend
stop_input
check "double request: dropped, kernel log only" \
	'[ ! -e "$DIR/suspend" ] && grep -q "lume-sleep: suspend request dropped: busy (suspending 1)" "$W/kmsg" && [ "$(grep -c "^write power/state" "$T")" = 1 ]'
fifo_lines >/dev/null
sleep 0.8
fresh
echo "suspending 4" >"$W/run/sleep.status"
request suspend
check "busy status: the request is dropped without running" \
	'grep -q "suspend request dropped: busy (suspending 4)" "$W/kmsg" && [ ! -s "$T" ] && [ ! -e "$DIR/suspend" ]'
# launcher-adjustments 20.2: card 2 being written (its worker alive) drops the request
fresh
echo $$ >"$W/run/card2.pid"
request suspend
check "card 2 being written: the request is dropped without running" \
	'grep -q "suspend request dropped: card 2 being written" "$W/kmsg" && [ ! -s "$T" ] && [ ! -e "$DIR/suspend" ]'
rm -f "$W/run/card2.pid"

### 8. the power button held during the client wait: no suspension, the power off runs next
fresh
fake_input ok
: >"$DIR/poweroff"
request suspend
stop_input
check "poweroff pending: the suspension is cancelled and everything comes back" \
	'! grep -q "^write power/state" "$T" && [ "$(cat "$SYS/class/backlight/backlight/brightness")" = 7 ] && [ "$(cat "$DIR/phase")" = "resume 1" ] && ! events | grep -q " sleep OK suspend"'
rm -f "$DIR/poweroff"
fifo_lines >/dev/null
sleep 0.8

### 8b. the card (game-experience-tuning D11, task 9.3): mark, read-only and fingerprint before
### the suspension; at the wake the fingerprint again before anything writes to ROMS
CW=$W
export CW
CARD=$W/storage
cat >"$W/bin/mount" <<'EOF'
#!/bin/sh
echo "mount $*" >> "$CALLS"
if [ -e "$CW/mount.busy" ]; then echo "mount: mounting /dev/mmcblk0p3 on $3 failed: Resource busy" >&2; exit 1; fi
case $2 in remount,ro) o=ro ;; remount,rw) o=rw ;; *) exit 1 ;; esac
printf '/dev/mmcblk0p3 %s exfat %s,relatime 0 0\n' "$3" "$o" > "$MOUNTS_FILE"
EOF
# the card as lume-cardid reads it: card.before at the first call, card.after (when there is
# one) from the second on; an empty file is an unreadable card
cat >"$W/bin/lume-cardid" <<'EOF'
#!/bin/sh
echo "cardid $*" >> "$CALLS"
[ "$1" = --shutdown ] && exit 0
n=$(cat "$CW/cardid.n" 2>/dev/null || echo 0)
n=$((n + 1))
echo "$n" > "$CW/cardid.n"
f=$CW/card.before
[ "$n" -gt 1 ] && [ -e "$CW/card.after" ] && f=$CW/card.after
[ -s "$f" ] || { echo "lume-cardid: cannot read the boot sector" >&2; exit 1; }
cat "$f"
EOF
printf '#!/bin/sh\necho "reboot $*" >> "$CALLS"\n' >"$W/bin/reboot"
printf '#!/bin/sh\necho "persist $*" >> "$CALLS"\n' >"$W/bin/persist"
chmod +x "$W/bin/"*
card_fresh() {  # a fresh boot with ROMS mounted read-write at $CARD, boot 204
	fresh
	rm -rf "$CARD" "$W/cardid.n" "$W/card.after" "$W/mount.busy" "$W/sysrq" "$W/asleep"
	mkdir -p "$CARD/logs"
	echo 204 >"$LOGS_RAM/boot-n"
	printf '/dev/mmcblk0p3 %s exfat rw,relatime 0 0\n' "$CARD" >"$W/mounts"
	echo "boot=204 at=6:4:5a6b7c8d.42 bitmap=0123456789abcdef" >"$W/card.before"
}
# what the console looks like while it sleeps: /sys/power/state is a FIFO and this reader
# copies the mount table and the mark before letting the write through
asleep_watch() {
	rm -f "$SYS/power/state" "$W/state.fifo"
	mkfifo "$W/state.fifo"
	ln -s "$W/state.fifo" "$SYS/power/state"
	(
		n=0
		while [ $n -lt 200 ] && ! grep -q "^write power/state" "$T"; do sleep 0.05; n=$((n + 1)); done
		{ cat "$W/mounts"; cat "$CARD/logs/.suspended-ga36" 2>/dev/null; } >"$W/asleep"
		read -r _ <"$W/state.fifo"
	) &
	RD=$!
}
line() { grep -n "^$1" "$T" | head -n 1 | cut -d: -f1; }
card_env() {
	SL_MOUNT=$W/bin/mount SL_CARDID=$W/bin/lume-cardid SL_REBOOT=$W/bin/reboot SL_SYSRQ=$W/sysrq \
		SL_PERSIST=$W/bin/persist MOUNTS_FILE=$W/mounts LOGS_MOUNT=$CARD LOGS_DIR=$CARD/logs \
		SL_PROC=$W/proc "$@"
}
# a fake /proc: one process appending a log, one writing a save, one only reading a ROM
fake_proc() {
	rm -rf "$W/proc"
	mkdir -p "$W/proc/41/fd" "$W/proc/41/fdinfo" "$W/proc/42/fd" "$W/proc/42/fdinfo" \
		"$W/proc/43/fd" "$W/proc/43/fdinfo"
	echo lume-logd >"$W/proc/41/comm"
	ln -s "$CARD/logs/trace/boot-1.log" "$W/proc/41/fd/3"
	printf 'pos:\t0\nflags:\t0102001\n' >"$W/proc/41/fdinfo/3"
	echo retroarch >"$W/proc/42/comm"
	ln -s "$CARD/saves/nes/A Game Name.srm" "$W/proc/42/fd/7"
	printf 'pos:\t0\nflags:\t0100002\n' >"$W/proc/42/fdinfo/7"
	ln -s /tmp/elsewhere "$W/proc/42/fd/8"
	printf 'pos:\t0\nflags:\t0100001\n' >"$W/proc/42/fdinfo/8"
	echo reader >"$W/proc/43/comm"
	ln -s "$CARD/roms/nes/A Game Name.nes" "$W/proc/43/fd/4"
	printf 'pos:\t0\nflags:\t0100000\n' >"$W/proc/43/fdinfo/4"
}
card_request() {
	: >"$DIR/suspend"
	card_env busybox sh "$S" w "$DIR" suspend
}

# the same card: the wake goes on, ROMS writable again, the mark removed
card_fresh
asleep_watch
fake_input ok
card_request
stop_input
wait "$RD"
check "card: asleep with ROMS read-only and the mark holding the boot number" \
	'grep -q " exfat ro," "$W/asleep" && [ "$(tail -n 1 "$W/asleep")" = 204 ]'
check "card: persist flush, sync, mark, read-only, fingerprint, then the kernel" \
	'[ "$(line "run $W/bin/persist flush")" -lt "$(line "run $W/bin/sync")" ] && [ "$(line "run $W/bin/sync")" -lt "$(line "mark .suspended-ga36 204")" ] && [ "$(line "mark ")" -lt "$(line "run $W/bin/mount -o remount,ro $CARD")" ] && [ "$(line "run $W/bin/mount -o remount,ro")" -lt "$(line "card boot=204")" ] && [ "$(line "card boot=204")" -lt "$(line "write power/state")" ]'
check "card: at the wake the check comes first, then ROMS writable, then the rest" \
	'[ "$(line "write power/state")" -lt "$(line "card same")" ] && [ "$(line "card same")" -lt "$(line "run $W/bin/mount -o remount,rw $CARD")" ] && [ "$(line "run $W/bin/mount -o remount,rw")" -lt "$(line "power resume")" ] && [ "$(line "run $W/bin/mount -o remount,rw")" -lt "$(line "write class/backlight/backlight/brightness 7")" ]'
check "card: the fingerprint read twice, from the device of ROMS, the counter of the logs" \
	'[ "$(grep -c "^cardid /dev/mmcblk0p3 logs/.boot$" "$CALLS")" = 2 ]'
check "card: writable again, the mark gone, no restart, no failure" \
	'grep -q " exfat rw," "$W/mounts" && [ ! -e "$CARD/logs/.suspended-ga36" ] && ! grep -q "^reboot" "$CALLS" && ! events | grep -q " sleep FAIL" && events | grep -q " sleep OK resume after"'
fifo_lines >/dev/null
sleep 0.8

# the card started elsewhere: restart at once, nothing written, nothing undone
card_fresh
echo "boot=214 at=9:4:5a6b9000.10 bitmap=fedcba9876543210" >"$W/card.after"
asleep_watch
fake_input ok
card_request
stop_input
wait "$RD"
check "card changed: the exFAT shut down, then reboot without sync and without init" \
	'[ "$(grep -E "^(cardid --shutdown|reboot)" "$CALLS" | tr "\n" "|")" = "cardid --shutdown $CARD|reboot -n -f|" ]'
check "card changed: nothing after the check (no sync, no remount, no undo, no resume phase)" \
	'[ "$(grep -c "^sync" "$CALLS")" = 1 ] && ! grep -q "remount,rw" "$CALLS" && ! grep -q "^power resume" "$T" && [ "$(cat "$SYS/class/backlight/backlight/brightness")" = 0 ] && [ "$(cat "$DIR/phase")" = "suspend 1" ]'
check "card changed: ROMS still read-only and the mark left for the next boot" \
	'grep -q " exfat ro," "$W/mounts" && [ "$(cat "$CARD/logs/.suspended-ga36")" = 204 ]'
# (the fake /dev/kmsg keeps only the last line: the reason is in the trace)
check "card changed: the reason in the trace; sysrq b when reboot returns" \
	'grep -qx "card changed: fingerprint changed" "$T" && grep -q "lume-sleep: reboot -n -f returned: sysrq b" "$W/kmsg" && [ "$(cat "$W/sysrq")" = b ]'
fifo_lines >/dev/null
sleep 0.8

# a card that stays unreadable at the wake counts as changed, after 5 reads
card_fresh
: >"$W/card.after"
fake_input ok
card_request
stop_input
check "card unreadable: read 5 times, then the restart" \
	'[ "$(grep -c "^cardid /dev" "$CALLS")" = 6 ] && grep -qx "card changed: card unreadable: cannot read the boot sector" "$T" && grep -qx "reboot -n -f" "$CALLS"'
fifo_lines >/dev/null
sleep 0.8

# a read-only remount that fails: logged, the suspension and the check go on
card_fresh
: >"$W/mount.busy"
fake_proc
fake_input ok
card_request
stop_input
check "card busy: 5 tries, the failure logged, the suspension and the check run" \
	'[ "$(grep -c "remount,ro" "$CALLS")" = 5 ] && has_event "FAIL card: $CARD not read-only (Resource busy); checked at the wake all the same" && grep -qx "card same" "$T" && has_event "OK suspend freeze"'
check "card busy: no remount back, the mark removed" '! grep -q "remount,rw" "$CALLS" && [ ! -e "$CARD/logs/.suspended-ga36" ]'
# task 9.4: who held the card open for writing, without a file name (a save names the game)
check "card busy: the writers in the trace, two folders deep, no file name, no reader" \
	'grep -qx "writer lume-logd 0102001 logs/trace" "$T" && grep -qx "writer retroarch 0100002 saves/nes" "$T" && [ "$(grep -c "^writer " "$T")" = 2 ] && ! grep -q "Game Name" "$T"'
# task 9.6: the same lines reach the system trace (SL_TRACE is set only by these tests)
check "card busy: the writers also in the system trace (trace.pending)" \
	'grep -q "sleep: writer lume-logd 0102001 logs/trace$" "$LOGS_RAM/trace.pending" && grep -q "sleep: writer retroarch 0100002 saves/nes$" "$LOGS_RAM/trace.pending" && ! grep -q "Game Name" "$LOGS_RAM/trace.pending"'
rm -rf "$W/proc"
# busy with no writer at all (the 9.6 case on the GA36): said in the system trace
card_fresh
: >"$W/mount.busy"
fake_input ok
card_request
stop_input
check "card busy, no writer: the system trace says so" \
	'grep -q "sleep: no writer open on $CARD$" "$LOGS_RAM/trace.pending"'
fifo_lines >/dev/null
sleep 0.8
fifo_lines >/dev/null
sleep 0.8

# the kernel refuses: no check (the card never left), ROMS writable again
card_fresh
rm -f "$SYS/power/state"
mkdir "$SYS/power/state"
fake_input ok
card_request
stop_input
check "card, kernel refusal: one fingerprint, ROMS writable again, the mark removed" \
	'[ "$(grep -c "^cardid /dev" "$CALLS")" = 1 ] && grep -q " exfat rw," "$W/mounts" && [ ! -e "$CARD/logs/.suspended-ga36" ] && ! grep -q "^reboot" "$CALLS"'
fifo_lines >/dev/null
sleep 0.8

# no lume-cardid: logged, the old behaviour (no check), ROMS writable again
card_fresh
rm -f "$W/card.before"
fake_input ok
card_request
stop_input
check "card, no fingerprint: logged, no check, no restart, ROMS writable again" \
	'has_event "FAIL card: no fingerprint (cannot read the boot sector); not checked at the wake" && ! grep -q "^reboot" "$CALLS" && grep -q " exfat rw," "$W/mounts"'
fifo_lines >/dev/null
sleep 0.8

### 8c. card 2 (second-card D12, task 2.5). What is done to the card is in slot2 (tests/card/test_slot2.sh);
### here: when it is called, with which lock, and that nothing of it stops the console
C2=$W/run/card-slot2
cat >"$W/bin/slot2" <<'EOF'
#!/bin/sh
echo "slot2 $*" >> "$CALLS"
flock -xn 9 || echo "slot2 without the lock" >> "$CALLS"
! flock -xn "$SL_RUN/card-slot2/lock" true 9>&- || echo "slot2 with a lock that is free" >> "$CALLS"
[ "$1 $2" != "wake slept" ] || cat "$SL_SYS/power/sync_on_suspend" > "$CW/sync.wake"
[ "$1" != wake ] || [ ! -e "$CW/c2.after" ] || sleep 2 &
[ "$1" != sleep ] || [ ! -e "$CW/c2.hangs" ]
EOF
chmod +x "$W/bin/slot2"
card2_fresh() {  # <slot2 state>, mounted unless it is safe
	fifo_lines >/dev/null
	sleep 0.8   # the USB of the last case
	card_fresh
	rm -rf "$W/run/card-work" "$C2" "$W"/c2.*
	mkdir -p "$W/run/card-work" "$C2"
	echo "$1" >"$W/run/card-work/slot2"
	echo look >"$C2/job"
	echo 1 >"$SYS/power/sync_on_suspend"
	case $1 in safe | absent) ;; *) printf '/dev/mmcblk1p1 %s exfat rw,relatime 0 0\n' "$W/storage2" >>"$W/mounts" ;; esac
}
card2_request() {
	fake_input ok
	echo ${BY:-} >"$DIR/suspend"
	SL_SLOT2=$W/bin/slot2 SL_STORAGE2=$W/storage2 SL_CARD2_TRIES=${TRIES:-5} card_env busybox sh "$S" w "$DIR" suspend
	stop_input
}
c2_calls() { grep "^slot2" "$CALLS" | tr '\n' '|'; }
lock_free() { flock -xn "$C2/lock" true; }
wait_for() {  # <condition>, 5 s at most
	local i=0
	until eval "$1"; do
		[ $i -lt 100 ] || return 1
		sleep 0.05; i=$((i + 1))
	done
}
# busybox compares file times in whole seconds: a tap in the second of the notice is not a new one
next_second() { : >"$W/now"; [ "$W/now" -nt "$W/run/sleep.card2-wait" ]; }

card2_fresh ready
card2_request
check "card 2: sleep and wake once each, with the lock held" '[ "$(c2_calls)" = "slot2 sleep|slot2 wake slept|" ]'
check "card 2: read-only before the sync, looked at after card 1 and before the rest" \
	'[ "$(line "card2 sleep")" -lt "$(line "run $W/bin/sync")" ] && [ "$(line "card same")" -lt "$(line "card2 wake")" ] && [ "$(line "card2 wake")" -lt "$(line "power resume")" ]'
check "card 2: the lock is free at once after the wake" lock_free
check "card 2: the console sleeps, no failure" 'has_event "OK suspend freeze" && ! events | grep -q " sleep FAIL"'

card2_fresh safe
card2_request
check "card 2 safe: told of the sleep too" '[ "$(c2_calls)" = "slot2 sleep|slot2 wake slept|" ]'

card2_fresh ready
: >"$W/c2.after"
t0=$(date +%s)
card2_request
check "card 2 changed: what goes on after the wake keeps the lock, not the console" '! lock_free && [ "$(cat "$DIR/state")" = "$AWAKE" ] && ! grep -q "^reboot" "$CALLS"'
sleep 2
check "card 2 changed: the lock is free when it ends" lock_free

# without a card 2: nothing more than before, no call, no file
card2_fresh absent
rm -rf "$C2"
card2_request
check "no card 2: the same steps, no call, no lock file" '[ -z "$(c2_calls)" ] && ! grep -q card2 "$T" && [ ! -e "$C2" ] && has_event "OK suspend freeze"'

# the kernel refuses
card2_fresh ready
rm -f "$SYS/power/state"
mkdir "$SYS/power/state"
card2_request
check "card 2, kernel refusal: undone without a comparison" '[ "$(c2_calls)" = "slot2 sleep|slot2 wake awake|" ] && lock_free'

# card 1 changed: its rule, before anything of card 2
card2_fresh ready
echo "boot=214 at=9:4:5a6b9000.10 bitmap=fedcba9876543210" >"$W/card.after"
card2_request
check "card 1 changed: the restart comes first, card 2 is not looked at" 'grep -q "^reboot -n -f" "$CALLS" && [ "$(c2_calls)" = "slot2 sleep|" ]'

# a command on card 2 hangs
card2_fresh ready
: >"$W/c2.hangs"
card2_request
check "card 2 hangs: only card 1 is synced, and the kernel syncs nothing" '! grep -qx "run $W/bin/sync" "$T" && grep -qx "run $W/bin/sync -f $CARD" "$T" && grep -qx "write power/sync_on_suspend 0" "$T" && has_event "OK suspend freeze"'
check "card 2 hangs: the sync of the kernel is back after the wake" '[ "$(cat "$SYS/power/sync_on_suspend")" = 1 ] && [ "$(cat "$W/sync.wake")" = 1 ]'

# the same with card 2 out of the mount table: an umount that did not return
card2_fresh absent
: >"$C2/late"
: >"$W/c2.hangs"
card2_request
check "card 2 not mounted, a command hangs: slot2 is asked, and nothing syncs everything" '[ "$(c2_calls)" = "slot2 sleep|slot2 wake slept|" ] && ! grep -qx "run $W/bin/sync" "$T" && grep -qx "write power/sync_on_suspend 0" "$T" && has_event "OK suspend freeze"'

# a job is running
card2_fresh ready
( exec 9>>"$C2/lock"; flock -x 9; exec sleep 60 ) &
JOB=$!
wait_for '! lock_free'
t0=$(date +%s)
card2_request
check "a job on card 2: the request is kept, in a bounded time, the console stays on" \
	'grep -q "suspend request kept: a job on card 2 is running" "$W/kmsg" && [ "$(cut -d" " -f1,2 "$T")" = "phase wait" ] && [ -z "$(c2_calls)" ] && [ $(($(date +%s) - t0)) -le 3 ] && [ "$(cat "$W/run/sleep.status")" = awake ]'
check "a job on card 2: the clients are told, with a number" 'grep -qE "^wait [1-9][0-9]*$" "$DIR/phase"'
WAITER=$(cat "$W/run/sleep.card2-wait")
card2_request
check "a second press: told again, still one that waits" '[ "$(grep -c "^phase wait" "$T")" = 2 ] && [ "$(cat "$W/run/sleep.card2-wait")" = "$WAITER" ]'
SL_CARD2_JOB=0 card2_request
check "asleep without protection: slot2 is told to take it for another card" '[ -e "$C2/unprotected" ]'
sleep 1.5
check "the request served: who waited does not ask again after the wake" '! kill -0 "$WAITER" 2>/dev/null && [ ! -e "$DIR/suspend" ] && [ ! -e "$W/run/sleep.card2-wait" ]'
check "a job that never ends: asleep all the same, said, no sync that would hang" \
	'has_event "FAIL card2: a job on it does not end; not protected during the sleep" && has_event "OK suspend freeze" && [ -z "$(c2_calls)" ] && ! grep -qx "run $W/bin/sync" "$T" && [ "$(cat "$SYS/power/sync_on_suspend")" = 1 ]'
kill "$JOB"; wait "$JOB" 2>/dev/null
card2_fresh ready
( exec 9>>"$C2/lock"; flock -x 9; exec sleep 1 ) &
JOB=$!
wait_for '! lock_free'
TRIES=30 card2_request
wait "$JOB"
check "a job that ends in time: waited for, then the sleep" '[ "$(c2_calls)" = "slot2 sleep|slot2 wake slept|" ] && has_event "OK suspend freeze"'

# the job ends: the request comes back by itself
card2_fresh ready
( exec 9>>"$C2/lock"; flock -x 9; exec sleep 2 ) &
JOB=$!
wait_for '! lock_free'
card2_request
check "a job that goes on: nothing asked yet" '[ ! -e "$DIR/suspend" ] && [ "$(cat "$W/run/sleep.status")" = awake ]'
wait "$JOB"
n=0
while [ $n -lt 40 ] && [ ! -e "$DIR/suspend" ]; do sleep 0.1; n=$((n + 1)); done
check "the job ends: the suspension is asked for again" '[ -e "$DIR/suspend" ]'
card2_request
check "and the console sleeps, with card 2 protected" '[ "$(c2_calls)" = "slot2 sleep|slot2 wake slept|" ] && has_event "OK suspend freeze" && [ ! -e "$C2/unprotected" ]'

# a new tap of the button takes back a request that waits; the idle launcher asking again does not
card2_fresh ready
( exec 9>>"$C2/lock"; flock -x 9; exec sleep 60 ) &
JOB=$!
wait_for '! lock_free'
BY=button card2_request
WAITER=$(cat "$W/run/sleep.card2-wait")
card2_request
check "the idle launcher asks again: the request still waits" 'kill -0 "$WAITER" && grep -q "^wait " "$DIR/phase"'
echo button >"$DIR/suspend"; touch -d "2020-01-01 00:00" "$DIR/suspend"
SL_SLOT2=$W/bin/slot2 SL_STORAGE2=$W/storage2 SL_CARD2_TRIES=5 card_env busybox sh "$S" w "$DIR" suspend
check "a second tap from before the notice: the same wish, not a cancel" 'kill -0 "$WAITER" && grep -q "^wait " "$DIR/phase"'
wait_for next_second
BY=button card2_request
wait_for '! kill -0 "$WAITER" 2>/dev/null'
check "a new tap: cancelled, told, awake" 'grep -qE "^stay [1-9][0-9]*$" "$DIR/phase" && ! kill -0 "$WAITER" 2>/dev/null && [ ! -e "$W/run/sleep.card2-wait" ] && grep -q "suspend request cancelled by the button" "$W/kmsg" && [ "$(cat "$W/run/sleep.status")" = awake ]'
kill "$JOB"; wait "$JOB" 2>/dev/null
sleep 1.5
check "the job ends after it: the console does not sleep" '[ ! -e "$DIR/suspend" ] && [ -z "$(c2_calls)" ]'
BY=button card2_request
check "a tap with nothing waiting: the console sleeps" 'has_event "OK suspend freeze"'

# the launcher copies files: the same, with or without a card 2
for st in ready absent; do
	card2_fresh $st
	mkdir -p "$W/run/card/use"
	: >"$W/run/card/use/copy"
	card2_request
	check "card 2 $st, nobody copies: the console sleeps" 'has_event "OK suspend freeze"'
	card2_fresh $st
	( exec 8<"$W/run/card/use/copy"; flock -s 8; exec sleep 2 ) &
	JOB=$!
	wait_for '! flock -xn "$W/run/card/use/copy" true'
	card2_request
	check "card 2 $st, a copy: the request is kept, the clients are told, the console stays on" \
		'grep -q "suspend request kept: files are being copied" "$W/kmsg" && grep -qE "^wait [1-9][0-9]*$" "$DIR/phase" && [ -z "$(c2_calls)" ] && [ "$(cat "$W/run/sleep.status")" = awake ] && [ ! -e "$DIR/suspend" ]'
	check "card 2 $st, a copy goes on: nothing asked yet" '[ ! -e "$DIR/suspend" ]'
	check "card 2 $st, a copy goes on: lume-power is not told, its profile (rt_min) stays" '[ -z "$(fifo_lines)" ]'
	wait "$JOB"
	wait_for '[ -e "$DIR/suspend" ]'
	check "card 2 $st, the copy ends: the suspension is asked for again" '[ -e "$DIR/suspend" ]'
	card2_request
	check "card 2 $st, after the copy: the console sleeps" 'has_event "OK suspend freeze" && [ ! -e "$W/run/sleep.copy-busy" ]'
	check "card 2 $st, after the copy: lume-power gets suspend and resume, once" '[ "$(fifo_lines)" = "suspend|resume|" ]'
done
card2_fresh ready
( exec 8<"$W/run/card/use/copy"; flock -s 8; exec sleep 60 ) &
JOB=$!
wait_for '! flock -xn "$W/run/card/use/copy" true'
SL_COPY_JOB=0 card2_request
check "a copy that never ends: asleep all the same" 'has_event "OK suspend freeze"'
kill "$JOB"; wait "$JOB" 2>/dev/null
# the limit counts from the last time the copy advanced
card2_fresh ready
rm -f "$W/run/sleep.copy-busy"
( exec 8<"$W/run/card/use/copy"; flock -s 8; exec sleep 60 ) &
JOB=$!
wait_for '! flock -xn "$W/run/card/use/copy" true'
read -r up _ </proc/uptime
echo "$(stat -c %Y "$W/run/card/use/copy") $((${up%.*} * 100 - 200000))" >"$W/run/sleep.copy-busy"
touch -d @1700000000 "$W/run/card/use/copy"
card2_request
check "a long copy that advanced: the request is kept" 'grep -q "suspend request kept: files are being copied" "$W/kmsg" && ! has_event "OK suspend freeze"'
card2_fresh ready
echo "1700000000 $((${up%.*} * 100 - 200000))" >"$W/run/sleep.copy-busy"
card2_request
check "a copy that stopped advancing: asleep" 'has_event "OK suspend freeze"'
# the power button held for 2 s does not wait for it
card2_fresh ready
rm -f "$W/run/sleep.copy-busy"
card2_request
check "a copy goes on and a sleep waits" 'grep -qE "^wait [1-9][0-9]*$" "$DIR/phase"'
rm -f "$W/run/frontend.pid"
t0=$(date +%s)
request poweroff
check "a power off in the middle of a copy: at once" 'grep -qx poweroff "$CALLS" && [ $(($(date +%s) - t0)) -le 2 ]'
kill "$JOB"; wait "$JOB" 2>/dev/null
sleep 1.5
rm -f "$DIR/suspend"
rm -rf "$W/run/card/use" "$W/run/sleep.copy-busy"

# the power goes first: a job on card 2 holds back no power off
card2_fresh ready
( exec 9>>"$C2/lock"; flock -x 9; exec sleep 60 ) &
JOB=$!
wait_for '! lock_free'
card2_request
rm -f "$W/run/frontend.pid"
t0=$(date +%s)
request poweroff
check "a power off with a job on card 2 and a sleep that waits: at once" 'grep -qx poweroff "$CALLS" && [ $(($(date +%s) - t0)) -le 2 ]'
kill "$JOB"; wait "$JOB" 2>/dev/null
sleep 1.5
rm -f "$DIR/suspend"

# a service that died in the middle
card2_fresh ready
: >"$C2/asleep"
rm -f "$DIR"/*
SL_SLOT2=$W/bin/slot2 SL_STORAGE2=$W/storage2 MOUNTS_FILE=$W/mounts SL_SELF=$S busybox sh "$S" run &
SV=$!
n=0
while [ $n -lt 40 ] && [ -z "$(c2_calls)" ]; do sleep 0.05; n=$((n + 1)); done
sleep 0.3
check "card 2 left read-only by a service that died: undone at the start, the lock free" '[ "$(c2_calls)" = "slot2 wake slept|" ] && lock_free'
kill "$SV"; wait "$SV" 2>/dev/null
rm -rf "$W/run/card-work" "$C2"
fifo_lines >/dev/null
sleep 0.8

### 9. poweroff: through the session, with a fallback
fresh
cat >"$W/session.sh" <<EOF
#!/bin/sh
trap 'echo usr1 >> "$CALLS"; exit 0' USR1
while :; do sleep 0.05; done
EOF
busybox sh "$W/session.sh" &
SP=$!
sleep 0.2
echo "$SP" >"$W/run/frontend.pid"
request poweroff
sleep 0.2
check "poweroff: SIGUSR1 to the session and the event" \
	'grep -qx usr1 "$CALLS" && has_event "OK poweroff: power button held" && grep -qx "session $SP" "$T"'
check "poweroff: status poweroff" '[ "$(cat "$DIR/state")" = "$(printf "version 1\nphase poweroff")" ] && [ "$(cat "$W/run/sleep.status")" = poweroff ]'
sleep 0.6
check "poweroff: a session that does not power off in time gets the fallback poweroff" \
	'grep -qx poweroff "$CALLS" && grep -qx "poweroff fallback" "$T"'
request poweroff
check "poweroff: a second request is dropped" \
	'grep -q "poweroff request dropped: busy (poweroff)" "$W/kmsg" && [ "$(grep -c " sleep OK poweroff" "$LOGS_RAM/events.pending")" = 1 ]'
request suspend
check "poweroff: a suspend after it is dropped" 'grep -q "suspend request dropped: busy (poweroff)" "$W/kmsg"'
fresh
rm -f "$W/run/frontend.pid"
request poweroff
check "poweroff: no session, powers off at once" \
	'grep -qx poweroff "$CALLS" && grep -qx "poweroff direct" "$T" && has_event "OK poweroff: power button held"'

# the same with a card 2 that hangs: card 1 left clean, and no sync of everything (second-card D11)
fresh
rm -f "$W/run/frontend.pid"
mkdir -p "$C2"; : >"$C2/late"
card_fresh
printf '#!/bin/sh\necho "slot2 $*" >> "$CALLS"\nexit 124\n' >"$W/bin/slot2-hangs"
printf '#!/bin/sh\necho "poweroff $*" >> "$CALLS"\n' >"$W/bin/poweroff-n"
chmod +x "$W/bin/slot2-hangs" "$W/bin/poweroff-n"
: >"$CALLS"
SL_SLOT2=$W/bin/slot2-hangs SL_POWEROFF=$W/bin/poweroff-n SL_MOUNT=$W/bin/mount MOUNTS_FILE=$W/mounts LOGS_MOUNT=$CARD request poweroff
check "poweroff, card 2 hangs: card 1 synced and read-only, then the kernel is asked" \
	'grep -qx "slot2 stop" "$CALLS" && grep -qx "poweroff -n -f" "$CALLS" && ! grep -q "$CARD .* rw," "$W/mounts"'
# another job works on it (75): waited for, then the usual power off
fresh
rm -f "$W/run/frontend.pid"
printf '#!/bin/sh\necho "slot2 $*" >> "$CALLS"\nexit 75\n' >"$W/bin/slot2-hangs"
: >"$CALLS"
SL_SLOT2=$W/bin/slot2-hangs SL_POWEROFF=$W/bin/poweroff-n request poweroff
check "poweroff, card 2 only busy: never forced" 'grep -qx "slot2 stop" "$CALLS" && grep -qx "poweroff " "$CALLS" && ! grep -q "poweroff -n" "$CALLS"'
rm -r "$C2"

### 10. unknown names and own files
fresh
request reboot
check "refused: an unknown name is deleted and logged" '[ ! -e "$DIR/reboot" ] && has_event "FAIL refused request: reboot"'
request 'a b$(x)'
check "refused: the name is sanitized" 'has_event "FAIL refused request: a?b??x?"'
echo "suspend 1" >"$DIR/phase"
busybox sh "$S" w "$DIR" phase
busybox sh "$S" w "$DIR" .tmp
check "own files: phase and hidden names are no requests" '[ -e "$DIR/phase" ] && [ ! -s "$T" ] && ! events | grep -q refused.*phase'

### 11. the service: folder, a phase left at suspend, a pending request, inotifyd
fresh
rm -rf "$DIR"
mkdir -p "$DIR"
echo "suspend 7" >"$DIR/phase"
echo "suspend 7 ok 1/1" >"$DIR/clients"
# the published status of a service from before the contract (lume-integration 3.2)
echo awake >"$DIR/status"
: >"$DIR/bogus"
SL_SELF=$S busybox sh "$S" run &
SV=$!
n=0
while [ $n -lt 40 ] && ! has_event "FAIL refused request: bogus"; do sleep 0.05; n=$((n + 1)); done
sleep 0.3
check "service: the folder is root:nobody 1770" \
	'[ "$(stat -c %a "$DIR")" = 1770 ] && [ "$(stat -c %U:%G "$DIR")" = root:nobody ]'
check "service: a phase left at suspend is answered with resume" '[ "$(cat "$DIR/phase")" = "resume 7" ]'
check "service: status awake, stale clients gone, the pending request handled" \
	'[ "$(cat "$W/run/sleep.status")" = awake ] && [ ! -e "$DIR/clients" ] && [ ! -e "$DIR/bogus" ]'
check "service: the state of the contract carries the service's pid (inotifyd), the old status is gone" \
	'[ "$(cat "$DIR/state")" = "$(printf "version 1\nphase awake\npid %s" "$SV")" ] && [ ! -e "$DIR/status" ] && kill -0 "$SV"'
fake_input ok
: >"$DIR/suspend"
n=0
while [ $n -lt 60 ] && ! events | grep -q " sleep OK resume after"; do sleep 0.05; n=$((n + 1)); done
stop_input
check "service: inotifyd runs a request made by creating the file" \
	'has_event "OK suspend freeze" && events | grep -q " sleep OK resume after" && [ ! -e "$DIR/suspend" ]'
check "service: a handler's state carries the service's pid too" \
	'[ "$(cat "$W/suspending.state")" = "$(printf "version 1\nphase suspending\nseq 1\npid %s" "$SV")" ] && [ "$(cat "$DIR/state")" = "$(printf "version 1\nphase awake\npid %s" "$SV")" ]'
kill "$SV" 2>/dev/null
wait "$SV" 2>/dev/null
sleep 0.8

### 12. packaging and wiring
check "init: after the frontend, inotifyd service" \
	'grep -q "after frontend" aports/lume-power/files/etc/init.d/lume-sleep && grep -q "command_args=run" aports/lume-power/files/etc/init.d/lume-sleep'
check "configure.sh: lume-sleep in the default runlevel" 'grep -Eq "^for s in .* lume-sleep " rootfs/configure.sh'
check "the script and the init are executable" '[ -x "$S" ] && [ -x aports/lume-power/files/etc/init.d/lume-sleep ]'

kill "$SP" 2>/dev/null
exec 5>&-
rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
