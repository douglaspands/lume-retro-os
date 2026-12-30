#!/bin/sh
# launcher-adjustments 7.4: lume-btd, the root helper of the launcher's Bluetooth requests and
# of the pairings kept on the card, with a fake bluetoothctl (a script that logs its arguments
# and plays BlueZ from files). Runs in busybox (builder container). Covers: the request checks,
# the restore of the card before bluetoothd, power on/off kept on the card, "pair the first
# device of a type" (the first headset in pairing mode chosen, a controller ignored in headset
# mode and the other way round, the 15 s timeout, cancel while searching and while pairing
# undoes the pairing), a search, the pairings saved on the card after a pair and a forget,
# forget all, the reconnection of the last headset and of the controllers, and that no link
# key shows in a process argument, a log or an answer.
set -u
cd "$(dirname "$0")/../.."
BTD=$PWD/aports/lume-net/files/usr/libexec/lume/btd
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/run/bt" "$W/logs" "$W/card" "$W/lib" "$W/bin" "$W/fake/dev" "$W/sys/hci0"
echo 310 > "$W/logs/boot-n"
# (not ADAPTER: the helper's own variable)
AD=00:1A:7D:DA:71:13
ADAPTER_US=00_1A_7D_DA_71_13

# The fake bluetoothctl. State in $W/fake: adapter (the controller's address; missing: no
# dongle), power (yes|no), and per device dev/<address>/: name, icon, class, uuid (lines),
# inrange (it answers a discovery), appear (the discovery tick it shows up at, default 0),
# pairable (in pairing mode), pairdelay (seconds the pairing takes), away (a connection
# fails); the state files paired, trusted, connected, seen (an RSSI of the current
# discovery). A paired device gets its BlueZ info file in $BT_LIB/<adapter>/<address>/info,
# with a link key. A device is listed when paired or seen. Every call is logged in argv.log.
cat > "$W/bin/bluetoothctl" <<'EOF'
#!/bin/sh
F=$FAKE
echo "$*" >> "$F/../argv.log"
echo "$*" >> "$F/../argv.all"
T=5
TIMED=0
while :; do
	case "${1:-}" in
	--timeout) T=$2; TIMED=1; shift 2 ;;
	--agent) shift 2 ;;
	*) break ;;
	esac
done
# as the real one (5.88): with --timeout it stays until the time is over, whatever the command
[ "$TIMED" = 1 ] && [ "$1" != scan ] && trap 'sleep "$T"' EXIT
D=$F/dev/${2:-none}
case "$1" in
show)
	[ -f "$F/adapter" ] || { echo "No default controller available"; exit 1; }
	echo "Controller $(cat "$F/adapter") (public)"
	echo "	Name: lume"
	echo "	Powered: $(cat "$F/power")"
	exit 0 ;;
power)
	[ "$2" = on ] && echo yes > "$F/power" || { echo no > "$F/power"; rm -f "$F"/dev/*/connected; }
	exit 0 ;;
devices)
	for d in "$F"/dev/*; do
		[ -e "$d/paired" ] || [ -e "$d/seen" ] || continue
		echo "Device ${d##*/} $(cat "$d/name")"
	done
	exit 0 ;;
info)
	[ -d "$D" ] && { [ -e "$D/paired" ] || [ -e "$D/seen" ]; } || { echo "Device $2 not available"; exit 1; }
	echo "Device $2 (public)"
	echo "	Name: $(cat "$D/name")"
	[ -f "$D/class" ] && echo "	Class: $(cat "$D/class")"
	[ -f "$D/icon" ] && echo "	Icon: $(cat "$D/icon")"
	for s in paired trusted connected; do
		[ -e "$D/$s" ] && v=yes || v=no
		case $s in paired) k=Paired ;; trusted) k=Trusted ;; connected) k=Connected ;; esac
		echo "	$k: $v"
	done
	[ -f "$D/uuid" ] && sed 's/^/	UUID: /' "$D/uuid"
	[ -e "$D/seen" ] && echo "	RSSI: -60"
	exit 0 ;;
scan)
	if [ "$2" = off ]; then rm -f "$F"/dev/*/seen; exit 0; fi
	i=0
	while [ "$i" -lt "$T" ]; do
		for d in "$F"/dev/*; do
			[ -e "$d/inrange" ] || continue
			[ "$(cat "$d/appear" 2>/dev/null || echo 0)" -le "$i" ] && : > "$d/seen"
		done
		sleep 0.1
		i=$((i + 1))
	done
	exit 0 ;;
pair)
	[ -f "$D/pairdelay" ] && sleep "$(cat "$D/pairdelay")"
	[ -e "$D/pairable" ] || { echo "Failed to pair"; exit 1; }
	: > "$D/paired"
	mkdir -p "$BT_LIB/$(cat "$F/adapter")/$2"
	printf '[General]\nName=%s\nTrusted=false\n\n[LinkKey]\nKey=%s\nType=4\nPINLength=0\n' \
		"$(cat "$D/name")" "$(cat "$D/key")" > "$BT_LIB/$(cat "$F/adapter")/$2/info"
	echo "Pairing successful"; exit 0 ;;
trust) : > "$D/trusted"; exit 0 ;;
connect)
	[ -e "$D/paired" ] && [ ! -e "$D/away" ] && [ "$(cat "$F/power")" = yes ] ||
		{ echo "Failed to connect"; exit 1; }
	: > "$D/connected"; echo "Connection successful"; exit 0 ;;
disconnect) rm -f "$D/connected"; exit 0 ;;
remove)
	rm -f "$D/paired" "$D/trusted" "$D/connected" "$D/seen"
	rm -rf "$BT_LIB/$(cat "$F/adapter")/$2"
	echo "Device has been removed"; exit 0 ;;
esac
echo "fake bluetoothctl: unexpected: $*" >&2
exit 2
EOF
chmod +x "$W/bin/bluetoothctl"
# rc-service: with the file bt.stopped, bluetooth is stopped until it is started
cat > "$W/bin/rc-service" <<'EOF'
#!/bin/sh
echo "rc $*" >> "$FAKE/../argv.log"
case "$*" in
"bluetooth status") [ ! -e "$FAKE/bt.stopped" ]; exit ;;
"bluetooth start")
	rm -f "$FAKE/bt.stopped"
	[ -e /proc/$$/fd/3 ] && : > "$FAKE/start.fd3" ;;
esac
exit 0
EOF
chmod +x "$W/bin/rc-service"

echo "$AD" > "$W/fake/adapter"
echo yes > "$W/fake/power"
# dev <address> <name> <icon|-> <class|-> <key>: a made-up device
dev() {
	mkdir -p "$W/fake/dev/$1"
	echo "$2" > "$W/fake/dev/$1/name"
	[ "$3" = - ] || echo "$3" > "$W/fake/dev/$1/icon"
	[ "$4" = - ] || echo "$4" > "$W/fake/dev/$1/class"
	echo "$5" > "$W/fake/dev/$1/key"
}
HS1=11:11:11:11:11:01   # headset, by its icon
HS2=11:11:11:11:11:02   # headset, by the Audio Sink UUID only
PAD1=22:22:22:22:22:01  # controller, by its icon
PAD2=22:22:22:22:22:02  # controller, by the class of device only (gamepad)
KBD=33:33:33:33:33:01   # a keyboard: neither
dev $HS1 "Fone Azul" audio-headset 0x240404 KEYHS1AAAAAAAAAAAAAAAAAAAAAAAAAA
dev $HS2 "Caixa" - - KEYHS2BBBBBBBBBBBBBBBBBBBBBBBBBB
echo "Audio Sink                (0000110b-0000-1000-8000-00805f9b34fb)" > "$W/fake/dev/$HS2/uuid"
dev $PAD1 "Controle" input-gaming 0x002508 KEYPAD1CCCCCCCCCCCCCCCCCCCCCCCCC
dev $PAD2 "Pad sem icone" - 0x002508 KEYPAD2DDDDDDDDDDDDDDDDDDDDDDDDD
dev $KBD "Teclado" input-keyboard 0x002540 KEYKBDEEEEEEEEEEEEEEEEEEEEEEEEEE
KEYS="KEYHS1AAAA KEYHS2BBBB KEYPAD1CCC KEYPAD2DDD KEYKBDEEEE"

export FAKE="$W/fake" LUME_RUN="$W/run" LOGS_RAM="$W/logs" BTD_LIBDIR="$PWD/aports/lume-core/files/usr/libexec/lume" \
	BTCTL="$W/bin/bluetoothctl" RC_SERVICE="$W/bin/rc-service" BTD_DIR="$W/run/bt" \
	BTD_WORK="$W/run/bt-work" BTD_GROUP="$(id -gn)" BT_LIB="$W/lib" \
	BT_SYS="$W/sys" BTD_CARD="$W/card/bluetooth" BTD_SCAN_SECS=10 BTD_TICK=0.1 BTD_TRIES=1 \
	BTD_SELF="$BTD"
# the functions only, in this shell (not exported: the jobs run the whole program)
LUME_BTD_LIB=1
. "$BTD"
# the service folder as the daemon makes it: the state of version 1 and the cmd FIFO (fd 3)
svc_init "$BTD_DIR" "$BTD_WORK" "$BTD_GROUP" btd 1 "$SVC_PIECES" > /dev/null 2>&1

events() { cat "$W/logs/events.pending" 2>/dev/null; }
N=0
# request <verb> [key=value...]: one request line, as the launcher sends it (with its id), served
# in this shell; the answer in ANSWER, as the old reply file read: "ok" or "fail <reason>", then
# the data lines
request() {
	N=$((N + 1))
	req_serve "$* id=$N"
	ANSWER=$(answer_of "$N")
}
# answer_of <id>: the lines "reply <id> ..." and "data <id> ..." of the state
answer_of() {
	local line
	while IFS= read -r line; do
		case "$line" in
		"reply $1 "*) printf '%s\n' "${line#"reply $1 "}" ;;
		"data $1 "*) printf '%s\n' "${line#"data $1 "}" ;;
		esac
	done < "$W/run/bt/state"
}
first() { echo "$ANSWER" | head -n1; }
has() { echo "$ANSWER" | grep -qxF "$1"; }
# the job lines of the state (what the old job file held, with "job." in front)
job_has() { grep -qxF "job.$1" "$W/run/bt/state" 2>/dev/null; }
job_state() { sed -n 's/^job\.state //p' "$W/run/bt/state" 2>/dev/null; }
# wait_job <state...>: up to 10 s for the job file to reach one of the states
wait_job() {
	local i=0 s
	while [ "$i" -lt 100 ]; do
		s=$(job_state)
		for want in "$@"; do [ "$s" = "$want" ] && return 0; done
		sleep 0.1
		i=$((i + 1))
	done
	return 1
}
# reset_range: nobody in range, nobody seen, nothing in pairing mode
reset_range() {
	rm -f "$W"/fake/dev/*/inrange "$W"/fake/dev/*/seen "$W"/fake/dev/*/pairable \
		"$W"/fake/dev/*/appear "$W"/fake/dev/*/pairdelay
}
in_pairing() {  # <address> [<tick it appears at>]
	: > "$W/fake/dev/$1/inrange"
	: > "$W/fake/dev/$1/pairable"
	[ -n "${2:-}" ] && echo "$2" > "$W/fake/dev/$1/appear"
	return 0
}
paired() { [ -e "$W/fake/dev/$1/paired" ]; }
connected() { [ -e "$W/fake/dev/$1/connected" ]; }
card_of() { echo "$W/card/bluetooth/$ADAPTER_US/$(echo "$1" | tr : _)/info"; }

### fields
check "mac: valid" 'valid_mac "$HS1" && valid_mac AB:CD:EF:01:23:45 && valid_mac_us 00_1A_7D_DA_71_13'
check "mac: refused" '! valid_mac ab:cd:ef:01:23:45 && ! valid_mac "11:11:11:11:11" && ! valid_mac "11:11:11:11:11:1G" && ! valid_mac "../../x" && ! valid_mac_us "$HS1"'
check "name in hex" '[ "$(hexname "Fone")" = 466f6e65 ] && [ "$(hexname "a;b")" = 613b62 ] &&[ "$(hexname "$(printf "%070d" 0)" | wc -c)" = 128 ]'
: > "$W/fake/dev/$HS1/seen"
INFO=$(bt 5 info $HS1); check "kind: headset by icon" '[ "$(info_kind)" = headset ]'
: > "$W/fake/dev/$HS2/seen"; : > "$W/fake/dev/$PAD2/seen"; : > "$W/fake/dev/$KBD/seen"
INFO=$(bt 5 info $HS2); check "kind: headset by the Audio Sink UUID" '[ "$(info_kind)" = headset ]'
INFO=$(bt 5 info $PAD2); check "kind: controller by the class of device" '[ "$(info_kind)" = controller ]'
INFO=$(bt 5 info $KBD); check "kind: a keyboard is other" '[ "$(info_kind)" = other ]'
reset_range

### status, power on/off kept on the card
request status
check "status: power, adapter" '[ "$(first)" = ok ] && has "power on" && has "adapter $AD"'
request off
check "off: adapter off, card says off, headset output stopped" '[ "$ANSWER" = ok ] && [ "$(cat "$W/fake/power")" = no ] && grep -qx "power off" "$W/card/bluetooth/state" && grep -qx "rc lume-btaudio stop" "$W/argv.log"'
request pair-first "kind=headset"
check "pair-first while off: fail off" '[ "$ANSWER" = "fail off" ]'
request on
check "on: adapter on, card says on" '[ "$ANSWER" = ok ] && [ "$(cat "$W/fake/power")" = yes ] && grep -qx "power on" "$W/card/bluetooth/state"'
check "power: logged" 'events | grep -q " 310 bluetooth OK power off$" && events | grep -q " 310 bluetooth OK power on$"'
rm -f "$W/fake/adapter"
request status
check "status: no dongle" '[ "$(first)" = ok ] && has "adapter -"'
request on
check "on without a dongle: fail noadapter" '[ "$ANSWER" = "fail noadapter" ]'
echo "$AD" > "$W/fake/adapter"
sleep 0.3   # the reconnection that "on" started (nothing to reconnect)

### pair the first headset: a controller in pairing mode first is ignored
reset_range
in_pairing $PAD1 0
in_pairing $HS1 3
: > "$W/argv.log"
request pair-first "kind=headset"
check "pair-first: started as a job" '[ "$(first)" = ok ] && has "job $N"'
wait_job done "fail pair" "fail connect" nothing
check "pair-first headset: done" '[ "$(job_state)" = done ] && job_has "id $N" && job_has "what pair-first headset"'
check "pair-first headset: the headset paired, trusted, connected" 'paired $HS1 && [ -e "$W/fake/dev/$HS1/trusted" ] && connected $HS1'
check "pair-first headset: the controller ignored" '! paired $PAD1 && ! grep -q "pair $PAD1" "$W/argv.log"'
check "pair-first headset: the device line" 'job_has "device $HS1 headset $(hexname "Fone Azul")"'
check "pair-first headset: bluealsa up first" 'grep -qx "rc lume-btaudio start" "$W/argv.log"'
check "pair-first headset: no discovery while pairing" '[ "$(grep -n "scan off" "$W/argv.log" | head -n1 | cut -d: -f1)" -lt "$(grep -n "pair $HS1" "$W/argv.log" | cut -d: -f1)" ]'
check "pair-first headset: saved on the card" '[ -f "$(card_of $HS1)" ] && grep -q "^\[LinkKey\]$" "$(card_of $HS1)"'
check "pair-first headset: last headset on the card" 'grep -qx "headset $HS1" "$W/card/bluetooth/state"'
check "pair-first headset: logged" 'events | grep -q " bluetooth OK paired a headset$"'
check "pair-first: no job process left" '[ ! -f "$W/run/bt-work/job.pid" ]'

### pair the first controller: a headset in pairing mode is ignored
reset_range
in_pairing $HS2 0
in_pairing $PAD2 2
request pair-first "kind=controller"
wait_job done "fail pair" "fail connect" nothing
check "pair-first controller: the controller paired and connected" '[ "$(job_state)" = done ] && paired $PAD2 && connected $PAD2'
check "pair-first controller: the headset ignored" '! paired $HS2'
check "pair-first controller: saved, the last headset unchanged" '[ -f "$(card_of $PAD2)" ] && grep -qx "headset $HS1" "$W/card/bluetooth/state"'

### nothing of that kind in 15 s (here 10 ticks): "nothing"
reset_range
in_pairing $HS2 0
in_pairing $KBD 0
request pair-first "kind=controller"
check "timeout: searching first, with the time left" 'wait_job searching && grep -q "^job.left [0-9]" "$W/run/bt/state"'
wait_job done nothing "fail pair"
check "timeout: nothing found, nothing paired" '[ "$(job_state)" = nothing ] && ! paired $HS2 && ! paired $KBD'
check "timeout: logged" 'events | grep -q " bluetooth FAIL pair-first controller: nothing found$"'

### a device of the kind that refuses the pairing: fail pair, nothing kept
reset_range
in_pairing $HS2 0
rm -f "$W/fake/dev/$HS2/pairable"
request pair-first "kind=headset"
wait_job done nothing "fail pair" "fail connect"
check "refused pairing: fail pair, not paired, not on the card" '[ "$(job_state)" = "fail pair" ] && ! paired $HS2 && [ ! -e "$(card_of $HS2)" ]'

### cancel while searching
reset_range
in_pairing $HS2 0
request pair-first "kind=controller"
wait_job searching
request cancel
check "cancel while searching: ok, job cancelled" '[ "$ANSWER" = ok ] && [ "$(job_state)" = cancelled ]'
check "cancel while searching: discovery stopped, no job left" '[ ! -f "$W/run/bt-work/job.pid" ] && ! ps -o pid,args | grep -v grep | grep -q "scan on"'
request cancel
check "cancel without a job: idle" '[ "$(first)" = ok ] && has idle'

### cancel of one job: a newer job that replaced it is left running (launcher-adjustments 16.2)
reset_range
in_pairing $HS2 0
request pair-first "kind=controller"
OLD=$N
wait_job searching
request pair-first "kind=controller"
NEW=$N
wait_job searching
request cancel "job=$OLD"
check "cancel job <old>: ok other, the newer job still searching" '[ "$(first)" = ok ] && has other && job_has "id $NEW" && [ "$(job_state)" = searching ] && [ -f "$W/run/bt-work/job.pid" ]'
request cancel "job=$NEW"
check "cancel job <current>: cancelled" '[ "$ANSWER" = ok ] && job_has "id $NEW" && [ "$(job_state)" = cancelled ] && [ ! -f "$W/run/bt-work/job.pid" ]'
request cancel "job=$NEW"
check "cancel job <current> already ended: idle" '[ "$(first)" = ok ] && has idle'
request cancel "job=12x"
check "cancel job: a bad id refused" '[ "$ANSWER" = "fail bad job" ]'
request scan "job=1"
check "job field on another verb: refused" '[ "$ANSWER" = "fail unexpected field" ]'
request cancel "job=1" "job=2"
check "job field twice: refused" '[ "$ANSWER" = "fail field twice" ]'

### cancel while pairing undoes the pairing
reset_range
in_pairing $HS2 0
echo 2 > "$W/fake/dev/$HS2/pairdelay"
request pair-first "kind=headset"
wait_job pairing
sleep 0.2
request cancel
check "cancel while pairing: cancelled" '[ "$ANSWER" = ok ] && [ "$(job_state)" = cancelled ]'
sleep 2.2   # what the pairing would have taken: nothing comes back after the cancel
check "cancel while pairing: the pairing undone" '! paired $HS2 && grep -q "remove $HS2" "$W/argv.log" && [ ! -e "$W/lib/$AD/$HS2" ] && [ ! -e "$(card_of $HS2)" ]'
check "cancel: logged" 'events | grep -q " bluetooth OK job cancelled: pair-first headset$"'

### a search: everything not paired, headsets first, then controllers, then the rest
reset_range
in_pairing $KBD 0
in_pairing $PAD1 0
in_pairing $HS2 1
request scan
wait_job done
F1=$(grep "^job.found " "$W/run/bt/state" | cut -d" " -f2-3 | tr "\n" " ")
check "scan: found, headsets first" '[ "$F1" = "$HS2 headset $PAD1 controller $KBD other " ]'
check "scan: the paired ones are not found again" '! grep -q "job.found $HS1" "$W/run/bt/state"'
# a new job replaces the running one
request scan
wait_job searching
request pair-first "kind=controller"
wait_job done "fail pair" nothing
check "a new job replaces the search: the controller paired" '[ "$(job_state)" = done ] && paired $PAD1'

### pair a chosen device
reset_range
in_pairing $HS2 0
: > "$W/fake/dev/$HS2/seen"
request pair "mac=$HS2"
wait_job done "fail pair" "fail connect"
check "pair: the chosen headset paired and connected, one headset at a time" '[ "$(job_state)" = done ] && connected $HS2 && ! connected $HS1 && grep -qx "headset $HS2" "$W/card/bluetooth/state"'

### paired list
request paired
check "paired: one line per device" '[ "$(first)" = ok ] && [ "$(echo "$ANSWER" | grep -c "^dev ")" = 4 ] && has "dev $HS1 headset 0 $(hexname "Fone Azul")" && has "dev $HS2 headset 1 $(hexname Caixa)" && has "dev $PAD2 controller 1 $(hexname "Pad sem icone")"'

### connect and disconnect
request connect "mac=$HS1"
check "connect: ok, the other headset disconnected" '[ "$ANSWER" = ok ] && connected $HS1 && ! connected $HS2 && grep -qx "headset $HS1" "$W/card/bluetooth/state"'
request disconnect "mac=$HS1"
check "disconnect: ok" '[ "$ANSWER" = ok ] && ! connected $HS1'
request connect "mac=$KBD"
check "connect: not paired" '[ "$ANSWER" = "fail not paired" ]'

### forget: BlueZ and the card
request forget "mac=$HS2"
check "forget: removed from BlueZ and from the card" '[ "$ANSWER" = ok ] && ! paired $HS2 && [ ! -e "$(card_of $HS2)" ] && [ -e "$(card_of $HS1)" ]'

### reboot: /var/lib/bluetooth empty, the card restores it, the reconnection brings them back
rm -rf "$W/lib"; mkdir -p "$W/lib"
rm -f "$W"/fake/dev/*/connected "$W"/fake/dev/*/paired "$W"/fake/dev/*/trusted
# a planted card: a symlink, a bad name, a file without a key, a stray line
mkdir -p "$W/card/bluetooth/$ADAPTER_US/44_44_44_44_44_01" "$W/card/bluetooth/$ADAPTER_US/bad"
printf '[General]\nName=x\n' > "$W/card/bluetooth/$ADAPTER_US/44_44_44_44_44_01/info"
echo "secret" > "$W/target"
mkdir -p "$W/card/bluetooth/$ADAPTER_US/44_44_44_44_44_02"
ln -s "$W/target" "$W/card/bluetooth/$ADAPTER_US/44_44_44_44_44_02/info"
printf '[LinkKey]\nKey=X\n' > "$W/card/bluetooth/$ADAPTER_US/bad/info"
printf '\001evil line\n' >> "$(card_of $PAD2)"
restore
check "restore: the pairings back as root 0600 files" '[ "$(stat -c %a "$W/lib/$AD/$HS1/info")" = 600 ] && grep -q "^Key=KEYHS1" "$W/lib/$AD/$HS1/info" && [ -f "$W/lib/$AD/$PAD1/info" ] && [ -f "$W/lib/$AD/$PAD2/info" ]'
check "restore: folders 0700" '[ "$(stat -c %a "$W/lib/$AD")" = 700 ]'
check "restore: only lines of the BlueZ form" '! grep -q evil "$W/lib/$AD/$PAD2/info" && grep -q "^\[LinkKey\]$" "$W/lib/$AD/$PAD2/info"'
check "restore: planted or broken pairings refused" '[ "$(ls "$W/lib/$AD" | wc -l)" = 3 ] && [ "$(cat "$W/target")" = secret ]'
check "restore: logged" 'events | grep -q " bluetooth OK restored pairings=3$" && events | grep -q " bluetooth FAIL restore: 3 saved pairing(s) refused$"'
# bluetoothd read them: the fake sees them as paired again; PAD1 is switched off
for d in $HS1 $PAD1 $PAD2; do : > "$W/fake/dev/$d/paired"; done
: > "$W/fake/dev/$PAD1/away"
reset_range
: > "$W/argv.log"
reconnect_run
check "reconnect: last headset and the controllers" 'connected $HS1 && connected $PAD2 && ! connected $PAD1'
check "reconnect: the state" 'grep -qx "reconnect.device $HS1 headset connected" "$W/run/bt/state" && grep -qx "reconnect.device $PAD2 controller connected" "$W/run/bt/state" && grep -qx "reconnect.device $PAD1 controller failed" "$W/run/bt/state" && grep -qx "reconnect.state done" "$W/run/bt/state"'
check "reconnect: the headset first" '[ "$(grep "^connect " "$W/argv.log" | head -n1 | cut -d" " -f2)" = "$HS1" ]'
check "reconnect: logged" 'events | grep -q " bluetooth OK reconnect: 2/3 connected$"'

### the daemon: the service folder (state, cmd), power off on the card applied, requests of the
### FIFO served one at a time, the answers in the state
# daemon_start: the daemon in the background; waits for its cmd FIFO. daemon_stop: TERM.
daemon_start() {
	busybox sh "$BTD" run > /dev/null 2>&1 &
	DPID=$!
	local i=0
	while [ ! -p "$W/run/bt/cmd" ] && [ "$i" -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
}
daemon_stop() { kill "$DPID" 2>/dev/null; wait "$DPID" 2>/dev/null; return 0; }
# wait_state <line>: up to 10 s for that whole line in the state
wait_state() {
	local i=0
	while ! grep -qxF -- "$1" "$W/run/bt/state" 2>/dev/null && [ "$i" -lt 100 ]; do sleep 0.1; i=$((i + 1)); done
	grep -qxF -- "$1" "$W/run/bt/state" 2>/dev/null
}
rm -f "$W/fake/dev/$PAD1/away" "$W"/fake/dev/*/connected
printf 'power off\nheadset %s\n' "$HS1" > "$W/card/bluetooth/state"
rm -rf "$W/run/bt" "$W/run/bt-work"
daemon_start
# the request is the example line of docs/SERVICOS.md section 7: written to the FIFO by hand,
# the way the launcher's client writes it; the daemon may still be starting: it waits there
printf 'status id=6 by=999999999\n' > "$W/run/bt/cmd"
wait_state "reply 6 ok"
check "daemon: folder 2750, the state 0640, the FIFO 0620" '[ "$(stat -c %a "$W/run/bt")" = 2750 ] && [ "$(stat -c %a "$W/run/bt/state")" = 640 ] && [ "$(stat -c %a "$W/run/bt/cmd")" = 620 ]'
check "daemon: the state starts with the version and the pid of the daemon" '[ "$(sed -n 1,2p "$W/run/bt/state")" = "version 1
pid $DPID" ]'
check "daemon: power off from the card, nothing reconnected" '[ "$(cat "$W/fake/power")" = no ] && ! connected $HS1'
check "daemon: the request of the FIFO served, answered in the state" 'wait_state "data 6 power off" && wait_state "data 6 headset $HS1" && wait_state "power off" && wait_state "headset $HS1"'
check "daemon: no process of the daemon holds a request file or a temporary" '[ -z "$(ls -A "$W/run/bt" | grep -v "^state$\|^cmd$")" ]'
# a request that is late (its "by" second passed) is dropped, never run
: > "$W/argv.log"
printf 'forget mac=%s id=7 by=1\n' "$HS1" > "$W/run/bt/cmd"
wait_state "reply 7 fail expired"
check "daemon: a request past its by second is dropped, not run" 'wait_state "reply 7 fail expired" && ! grep -q "remove" "$W/argv.log"'
# a request without an id is answered under id 0
printf 'status\n' > "$W/run/bt/cmd"
wait_state "reply 0 ok"
check "daemon: a request without an id is answered under id 0" 'wait_state "reply 0 ok" && wait_state "data 0 power off"'
# the old answers are pushed out: only the last ones stay
j=10
while [ "$j" -lt 20 ]; do printf 'status id=%s\n' "$j" > "$W/run/bt/cmd"; j=$((j + 1)); done
wait_state "reply 19 ok"
check "daemon: the last 6 answers stay in the state" '[ "$(grep -c "^reply " "$W/run/bt/state")" = 6 ] && ! grep -qx "reply 6 ok" "$W/run/bt/state" && wait_state "reply 14 ok"'
daemon_stop
echo yes > "$W/fake/power"
printf 'power on\nheadset %s\n' "$HS1" > "$W/card/bluetooth/state"
rm -rf "$W/run/bt" "$W/run/bt-work"
daemon_start
wait_state "reconnect.state done"
check "daemon: power on from the card reconnects" 'connected $HS1 && connected $PAD1'
check "daemon: the first state has the power, the adapter and the headset" 'wait_state "power on" && wait_state "adapter $AD" && wait_state "headset $HS1"'
daemon_stop
# the FIFO is the daemon's alone: with it gone nothing (the reconnection it started, its
# bluetoothctl calls) keeps it open, so a request finds "no service" at once instead of waiting
check "daemon: stopped, the FIFO has no reader" '[ -p "$W/run/bt/cmd" ] && ! timeout 1 busybox sh -c "echo x > \"\$0\"" "$W/run/bt/cmd"'
rm -rf "$W/sys/hci0"
rm -rf "$W/run/bt" "$W/run/bt-work"
: > "$W/argv.log"
daemon_start
wait_state "adapter -"
daemon_stop
check "daemon: no adapter, no wait for bluetoothd" '! grep -q show "$W/argv.log" && events | grep -q " bluetooth OK no adapter$" && grep -qx "power off" "$W/run/bt/state"'
check "only scan on runs with bluetoothctl's own --timeout (it waits it all)" '! grep -e "--timeout" "$W/argv.all" | grep -vq " scan on$"'

### bluetoothd is in no runlevel: the daemon starts it with an adapter (emulator-code-tuning 7.14)
rm -rf "$W/run/bt" "$W/run/bt-work"
: > "$W/fake/bt.stopped"; : > "$W/argv.log"
daemon_start
wait_state "adapter -"
printf 'status id=30 by=999999999\n' > "$W/run/bt/cmd"
wait_state "reply 30 ok" || wait_state "reply 30 fail"
check "no adapter: a request starts nothing" '[ -e "$W/fake/bt.stopped" ] && ! grep -q "^rc " "$W/argv.log"'
mkdir -p "$W/sys/hci0"
printf 'status id=31 by=999999999\n' > "$W/run/bt/cmd"
check "an adapter without an event: the first request starts bluetoothd" 'wait_state "reply 31 ok" && [ ! -e "$W/fake/bt.stopped" ] && events | grep -q " bluetooth OK adapter found by a request$"'
daemon_stop
rm -rf "$W/run/bt" "$W/run/bt-work"
: > "$W/fake/bt.stopped"; : > "$W/argv.log"
daemon_start
check "an adapter at the start: the daemon starts bluetoothd" 'wait_state "adapter $AD" && grep -qx "rc bluetooth start" "$W/argv.log"'
check "bluetoothd does not hold the FIFO" '[ ! -e "$W/fake/start.fd3" ]'
daemon_stop
rm -rf "$W/sys/hci0"

### a dongle plugged or removed with the console on (launcher-adjustments 7.5)
rm -rf "$W/run/bt" "$W/run/bt-work"
: > "$W/argv.log"
hotplug add
sleep 0.3
check "hotplug before the daemon (coldplug): nothing done" '[ ! -s "$W/argv.log" ]'
mkdir -p "$W/sys/hci0" "$W/run/bt" "$W/run/bt-work"
rm -f "$W"/fake/dev/*/connected
printf '#!/bin/sh\nexec busybox sh "%s" "$@"\n' "$BTD" > "$W/bin/btd-self"
chmod +x "$W/bin/btd-self"
export BTD_SELF="$W/bin/btd-self"
hotplug add
wait_state "reconnect.state done"
check "hotplug add: the last headset and the controllers reconnected" 'connected $HS1 && connected $PAD1'
check "hotplug add: bluetoothd checked, logged" 'grep -qx "rc bluetooth status" "$W/argv.log" && events | grep -q " bluetooth OK adapter plugged$"'
reset_range
request pair-first "kind=headset"
wait_job searching
: > "$W/argv.log"
hotplug_run remove
check "hotplug remove with another adapter there: the search goes on" '[ "$(job_state)" = searching ]'
rm -rf "$W/sys/hci0"
hotplug_run remove
check "hotplug remove: the search stopped, the headset output stopped" '[ "$(job_state)" = cancelled ] && grep -qx "rc lume-btaudio stop" "$W/argv.log"'
check "hotplug remove: logged" 'events | grep -q " bluetooth OK adapter removed$"'
: > "$W/argv.log"
hotplug change
check "hotplug: another action ignored" '[ ! -s "$W/argv.log" ]'
export BTD_SELF="$BTD"
mkdir -p "$W/sys/hci0" "$W/run/bt-work"

### forget all: BlueZ and the card, every adapter of the card
mkdir -p "$W/card/bluetooth/AA_AA_AA_AA_AA_AA/55_55_55_55_55_01"
printf '[LinkKey]\nKey=OTHERDONGLE\n' > "$W/card/bluetooth/AA_AA_AA_AA_AA_AA/55_55_55_55_55_01/info"
request forget-all
check "forget-all: nothing paired in BlueZ" '[ "$ANSWER" = ok ] && ! paired $HS1 && ! paired $PAD1 && ! paired $PAD2'
check "forget-all: no pairing on the card, the last headset gone" '[ -z "$(ls "$W/card/bluetooth" | grep -v "^state$")" ] && ! grep -q headset "$W/card/bluetooth/state"'
check "forget-all: logged" 'events | grep -q " bluetooth OK forgot all devices"'

### save: a pairing made outside the helper reaches the card
mkdir -p "$W/lib/$AD/$KBD"
printf '[General]\nName=Teclado\n[LinkKey]\nKey=KEYKBDEEEEEEEE\n' > "$W/lib/$AD/$KBD/info"
request save
check "save: on the card" '[ "$(first)" = ok ] && has "saved 1" && [ -f "$(card_of $KBD)" ]'

### refused requests: answered, logged, nothing run
refused() {  # <label> <reason> <lines...>
	local label=$1 reason=$2
	shift 2
	: > "$W/argv.log"
	request "$@"
	check "refused ($label): fail $reason" '[ "$ANSWER" = "fail $reason" ]'
	check "refused ($label): bluetoothctl not run" '[ ! -s "$W/argv.log" ]'
	check "refused ($label): logged" 'events | grep -qF " bluetooth FAIL request refused: $reason"'
}
refused "unknown verb" "unknown verb" reboot
refused "unknown field" "unknown field" status "cmd=rm"
refused "field twice" "field twice" forget "mac=$HS1" "mac=$HS2"
refused "bare word" "bad line" status bare
refused "uppercase verb" "bad line" Status
refused "bad id" "bad id" status "id=7x"
refused "mac not an address" "bad mac" forget "mac=../../etc"
refused "mac lowercase" "bad mac" connect "mac=aa:bb:cc:dd:ee:ff"
refused "no mac" "bad mac" pair
refused "bad kind" "bad kind" pair-first "kind=keyboard"
refused "mac on status" "unexpected field" status "mac=$HS1"
refused "kind on pair" "unexpected field" pair "mac=$HS1" "kind=headset"
refused "too large" "too large" status "pad=$(printf "%0300d" 0)"
# a blank line, and a line the helper never answers: nothing runs
: > "$W/argv.log"
req_serve ""
check "blank line: nothing runs" '[ ! -s "$W/argv.log" ]'

### the contract, the helper's side: the very lines docs/SERVICOS.md section 7 and the Rust
### client (lume-core bluetooth.rs, the tests that parse the same text) share
: > "$W/argv.log"
in_pairing $HS2 0
req_serve "pair-first kind=headset id=901 by=999999999"
wait_job done "fail pair" "fail connect" nothing
check "contract: the request line of the client, the state the client reads" 'wait_state "reply 901 ok" && wait_state "data 901 job 901" && wait_state "job.id 901" && wait_state "job.what pair-first headset" && wait_state "job.state done" && wait_state "job.device $HS2 headset $(hexname Caixa)"'
check "contract: the state is whole lines of key value, version first, no blank, no space at the end" '[ "$(sed -n 1p "$W/run/bt/state")" = "version 1" ] && ! grep -q "^$" "$W/run/bt/state" && ! grep -q " $" "$W/run/bt/state" && ! grep -q "^[A-Z]" "$W/run/bt/state"'
req_serve "cancel job=901 id=902"
check "contract: cancel of a job that has ended is idle, kept as data" 'wait_state "reply 902 ok" && wait_state "data 902 idle"'

### no link key in a process argument, a log or an answer (over the whole run: the fake
### logs every call in argv.all too)
for k in $KEYS OTHERDONGLE; do
	check "secret: not in bluetoothctl's arguments ($k)" '! grep -qF -- "$k" "$W/argv.all"'
	check "secret: not in the events ($k)" '! events | grep -qF -- "$k"'
	check "secret: not in the state ($k)" '! grep -qF -- "$k" "$W/run/bt/state"'
done
check "no address nor name in the events" '! events | grep -qE "bluetooth.*(11:11|22:22|Fone|Controle)"'
check "secret: the argument log is not empty (the fake really ran)" 'grep -q "NoInputNoOutput pair " "$W/argv.all"'

### wiring
S=aports/lume-net/files/etc/init.d/lume-btd
check "service: restores in start_pre, then runs the daemon" 'grep -q "btd restore" $S && grep -q "command_args=run" $S'
check "service: after the frontend, before bluetooth" 'grep -q "after frontend" $S && grep -q "before bluetooth" $S'
check "btd: executable script" '[ -x "$BTD" ]'
check "udev: the adapter runs btd hotplug" 'grep -q "DEVTYPE.*host.*btd hotplug" aports/lume-net/files/etc/udev/rules.d/92-lume-bluetooth.rules'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
