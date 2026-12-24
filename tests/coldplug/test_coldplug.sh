#!/bin/sh
# Tests of the two parts of the coldplug (fast-boot D7), with a fake udevadm.
# Run: busybox sh tests/coldplug/test_coldplug.sh (from the repo root)
W=$(mktemp -d)
FAILS=0
check() {
	if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi
}
C=aports/lume-core/files/usr/libexec/lume/coldplug
printf '#!/bin/sh\necho "$*" >> "%s/calls"\n' "$W" > "$W/udevadm"
chmod +x "$W/udevadm"
echo r36s > "$W/console"
echo vm > "$W/vm"
run() {  # board early|late [wait]
	UDEVADM=$W/udevadm BOARD_FILE=$W/$1 FIRST_FRAME=$W/ff WAIT=${3:-20} busybox sh "$C" "$2"
}

run console early
check "early: no bus, driver or module event" '! grep -q "type=subsystems" "$W/calls"'
for s in input sound drm graphics backlight block tty power_supply; do
	check "early: $s" 'grep -q -- "--subsystem-match=$s\( \|$\)" "$W/calls"'
done
check "early: of the platform devices, only the power button" \
	'[ "$(grep -c "match=platform" "$W/calls")" = 1 ] && grep -q -- "--subsystem-match=platform --sysname-match=\*pwrkey\*$" "$W/calls"'
early=$(grep -o -- "--subsystem-match=[a-z_]*" "$W/calls" | cut -d= -f2 | grep -vx platform | sort | tr "\n" " ")

rm -f "$W/calls"
run console late &
sleep 1.5
check "late: nothing before the first frame" '[ ! -e "$W/calls" ]'
echo 7.5 > "$W/ff"
wait
check "late: buses, drivers and modules after it" 'grep -qx "trigger --type=subsystems --action=add" "$W/calls"'
late=$(grep -o -- "--subsystem-nomatch=[a-z_]*" "$W/calls" | cut -d= -f2 | sort | tr "\n" " ")
check "late: exactly the early kinds are left out" '[ -n "$early" ] && [ "$early" = "$late" ]'
check "late: the platform devices are in" '! grep -q "nomatch=platform" "$W/calls"'

rm -f "$W/calls" "$W/ff"
run console late 1
check "late: a launcher that never draws does not stop it" '[ "$(wc -l < "$W/calls")" = 2 ]'

rm -f "$W/calls"
run vm early
check "vm: early is the whole list" \
	'[ "$(cat "$W/calls")" = "trigger --type=subsystems --action=add
trigger --type=devices --action=add" ]'
rm -f "$W/calls"
run vm late
check "vm: late is nothing" '[ ! -e "$W/calls" ]'
check "an unknown part is refused" '! run console wrong 2>/dev/null'

### the gate of what the launcher does not use (lume-first-frame)
cat > "$W/gate" <<'EOF'
ebegin() { :; }
eend() { return "$1"; }
. aports/lume-core/files/etc/init.d/lume-first-frame
start
echo "$?" > "$OUT"
EOF
gate() { FIRST_FRAME=$W/shown WAIT=$1 OUT=$W/gate.out busybox sh "$W/gate"; }
rm -f "$W/shown" "$W/gate.out"
gate 20 &
sleep 1
check "gate: closed before the first frame" '[ ! -e "$W/gate.out" ]'
echo 9.1 > "$W/shown"
sleep 0.6
check "gate: open right after it" '[ "$(cat "$W/gate.out")" = 0 ]'
wait
rm -f "$W/shown" "$W/gate.out"
gate 1
check "gate: opens by itself when the launcher never draws" '[ "$(cat "$W/gate.out")" = 0 ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
