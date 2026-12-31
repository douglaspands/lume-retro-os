#!/bin/sh
# usb-device-access tasks 3.2 and 3.3: the "Lume" gadget in configfs, umtprd started before
# the UDC is bound, its configuration, and a clean stop. Runs in busybox (builder
# container) on a fake configfs: plain directories, and fake mount, umount, mountpoint,
# rmdir and umtprd that log what they are asked to do.
set -u
cd "$(dirname "$0")/../.."
GADGET_SH="busybox sh aports/lume-usb/files/usr/libexec/lume/usb-gadget"
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/bin" "$W/cfg" "$W/udc" "$W/mmc" "$W/soc0"
LOG="$W/cmd.log"
marker() { echo "$W/mnt$(echo "$1" | tr / _)"; }
cat > "$W/bin/mount" <<EOF
#!/bin/sh
echo "mount \$*" >> "$LOG"
for a; do last=\$a; done
: > "$W/mnt\$(echo "\$last" | tr / _)"
EOF
cat > "$W/bin/umount" <<EOF
#!/bin/sh
echo "umount \$*" >> "$LOG"
rm -f "$W/mnt\$(echo "\$1" | tr / _)" "\$1"/*   # the endpoint files go with the mount
EOF
cat > "$W/bin/mountpoint" <<EOF
#!/bin/sh
[ -e "$W/mnt\$(echo "\$2" | tr / _)" ]
EOF
cat > "$W/bin/rmdir" <<EOF
#!/bin/sh
echo "rmdir \$1" >> "$LOG"
rm -rf "\$1"
EOF
# umtprd: writes its descriptors (the endpoint files) after a moment, noting what the
# UDC file of the gadget held at that time, then serves until killed
cat > "$W/bin/umtprd" <<EOF
#!/bin/sh
case "\$1" in -cmd:*) echo "umtprd \$1" >> "$LOG"; [ ! -e "$W/cmd-fails" ]; exit ;; esac
echo "[uMTPrd - Info] uMTP Responder"
sleep 0.3
echo "umtprd ready, UDC=[\$(cat "$W/cfg/usb_gadget/lume/UDC" 2>/dev/null)]" >> "$LOG"
touch "\$FFS_DIR/ep0" "\$FFS_DIR/ep1" "\$FFS_DIR/ep2" "\$FFS_DIR/ep3"
while :; do sleep 1; done
EOF
# umtprd that dies before writing its descriptors
printf '#!/bin/sh\necho "uMTPrd: cannot open the configuration file" >&2\nexit 1\n' > "$W/bin/umtprd-broken"
cat > "$W/bin/ip" <<EOF
#!/bin/sh
echo "ip \$*" >> "$LOG"
EOF
# udhcpd: keeps a copy of its configuration, serves until killed
cat > "$W/bin/udhcpd" <<EOF
#!/bin/sh
echo "udhcpd \$*" >> "$LOG"
cp "\$2" "$W/udhcpd.conf.seen"
while :; do sleep 1; done
EOF
# dropbear: logs its arguments, prints the log lines of FAKE_DB_LINES on stderr, serves
cat > "$W/bin/dropbear" <<EOF
#!/bin/sh
echo "dropbear \$*" >> "$LOG"
[ -f "$W/db.lines" ] && cat "$W/db.lines" >&2
while :; do sleep 1; done
EOF
printf '#!/bin/sh\necho "index-card2 $*" >> "%s"\n' "$LOG" > "$W/bin/index-card2"
chmod +x "$W/bin/"*

export BOARD_FILE="$W/board" CONFIGFS="$W/cfg" UDC_CLASS="$W/udc" FFS_DIR="$W/ffs" \
	UMTPRD="$W/bin/umtprd" UMTPRD_CONF="$W/umtprd.conf" USB_RUN="$W/run" \
	SOC0_DIR="$W/soc0" MMC_DEVICE="$W/mmc" GAME_UID=1000 GAME_GID=1000 \
	MOUNT="$W/bin/mount" UMOUNT="$W/bin/umount" MOUNTPOINT="$W/bin/mountpoint" \
	RMDIR="$W/bin/rmdir" KMSG="$W/kmsg" USB_LIBDIR="$PWD/aports/lume-core/files/usr/libexec/lume" \
	LOGS_RAM="$W/logs" NET_CLASS="$W/net" IP="$W/bin/ip" UDHCPD="$W/bin/udhcpd" \
	DROPBEAR="$W/bin/dropbear" LUME_SETTINGS="$W/settings.toml" \
	CARD_STATE="$W/card-state" INDEX_CARD2="$W/bin/index-card2"
EV="$W/logs/events.pending"
G="$W/cfg/usb_gadget/lume"
echo ga36 > "$W/board"
echo 0x1a2b3c4d > "$W/mmc/serial"
: > "$W/kmsg"     # a writable "kernel log": what say() sends to /dev/kmsg
# the state of the service (lume-integration 3.1, docs/SERVICOS.md 5.2 and 19), its console-host
# line, and the sample both sides test (lume-core's usb.rs reads the same file) with a pid
state() { cat "$W/run/state" 2>/dev/null; }
chs() { sed -n 's/^host //p' "$W/run/state" 2>/dev/null; }
SAMPLE=lume/lume-core/samples/usb-state
sample() {  # pid [no-host]
	if [ -n "${2:-}" ]; then grep -v '^host ' "$SAMPLE"; else cat "$SAMPLE"; fi | sed "s/^pid 4242\$/pid $1/"
}

### the vm: no UDC, nothing is built
out=$($GADGET_SH start); rc=$?
check "vm: no UDC exits 0 and says so" '[ $rc = 0 ] && [ "$out" = "usb: no USB device controller, nothing to do" ]'
check "vm: nothing is built or mounted" '[ ! -e "$G" ] && [ ! -e "$LOG" ]'

### GA36: the gadget is built, umtprd is ready before the UDC is bound
mkdir -p "$W/udc/musb-hdrc.2.auto"
: > "$LOG"
out=$($GADGET_SH start); rc=$?
check "start: exit 0" '[ $rc = 0 ]'
check "start: USB IDs of the composite gadget" '[ "$(cat $G/idVendor)" = 0x1d6b ] && [ "$(cat $G/idProduct)" = 0x0104 ]'
check "start: names the console and the card serial (no soc0 on the A33)" '[ "$(cat $G/strings/0x409/product)" = "Lume GA36" ] && [ "$(cat $G/strings/0x409/manufacturer)" = "Lume Retro OS" ] && [ "$(cat $G/strings/0x409/serialnumber)" = 0x1a2b3c4d ]'
check "start: MTP and NCM linked into the configuration" '[ -L $G/configs/c.1/ffs.mtp ] && [ -L $G/configs/c.1/ncm.usb0 ] && [ -d $G/functions/ffs.mtp ] && [ -d $G/functions/ncm.usb0 ]'
check "start: fixed, locally administered MAC addresses" 'grep -qE "^02(:[0-9a-f]{2}){5}$" $G/functions/ncm.usb0/dev_addr && grep -qE "^06(:[0-9a-f]{2}){5}$" $G/functions/ncm.usb0/host_addr'
check "start: configfs and functionfs mounted" 'grep -qx "mount -t configfs none $W/cfg" "$LOG" && grep -qx "mount -t functionfs mtp $W/ffs" "$LOG"'
check "start: umtprd was ready while the UDC was still empty" 'grep -qx "umtprd ready, UDC=\[\]" "$LOG"'
check "start: then the gadget is bound to the UDC" '[ "$(cat $G/UDC)" = musb-hdrc.2.auto ]'
check "start: logged in English" 'printf "%s\n" "$out" | grep -qx "usb: gadget \"Lume GA36\" bound to musb-hdrc.2.auto (MTP, NCM), serial 0x1a2b3c4d"'
pid=$(cat "$W/run/umtprd.pid")
check "start: umtprd keeps running" 'kill -0 "$pid" 2>/dev/null'
check "start: umtprd output reaches the kernel log and umtprd.log" 'grep -qx "<5>lume-usb: umtprd: \[uMTPrd - Info\] uMTP Responder" $W/kmsg && grep -q "uMTP Responder" $W/run/umtprd.log'

### umtprd configuration (3.3): ROMS and card 2, with the frontend user, FunctionFS endpoints
C="$W/umtprd.conf"
check "conf: ROMS on /storage as the game user, the first one" '[ "$(grep -c "^storage " $C)" = 2 ] && [ "$(grep -m1 "^storage " $C | cut -d" " -f2)" = "\"/storage\"" ] && grep -qx "storage \"/storage\" \"ROMS\" \"rw,uid=1000,gid=1000\"" $C'
check "conf: card 2 hidden, removable and with the lock of the PC (second-card 2.6)" 'grep -qx "storage \"/storage2\" \"ROMS SD2\" \"rw,removable,notmounted,guard=/run/lume/card/use/pc,uid=1000,gid=1000\"" $C'
check "conf: no path outside the two cards and the endpoints (no BOOT)" '! grep -E "\"/" $C | grep -vE "\"/storage2?\"|\"$W/ffs/ep[0-3]\"" | grep -q . && ! grep -q "/boot" $C'
check "conf: FunctionFS mode on the mounted endpoints" 'grep -qx "usb_functionfs_mode 0x1" $C && grep -qx "usb_dev_path \"$W/ffs/ep0\"" $C && grep -qx "usb_epin_path \"$W/ffs/ep1\"" $C'
check "conf: same IDs and names as the gadget, kept across disconnects" 'grep -qx "usb_vendor_id 0x1d6b" $C && grep -qx "product \"Lume GA36\"" $C && grep -qx "loop_on_disconnect 1" $C'

### stop: unbound, umtprd stopped, functionfs unmounted, configfs emptied in order
: > "$LOG"
out=$($GADGET_SH stop); rc=$?
check "stop: exit 0" '[ $rc = 0 ]'
check "stop: umtprd stopped" '! kill -0 "$pid" 2>/dev/null'
check "stop: functionfs unmounted" 'grep -qx "umount $W/ffs" "$LOG"'
check "stop: the gadget is gone" '[ ! -e "$G" ]'
check "stop: the state is gone with it (no address of a gadget that is down)" '[ ! -e "$W/run/state" ] && [ ! -e "$W/run/address" ]'
check "stop: configuration removed before the functions, the gadget last" '[ "$(grep "^rmdir" "$LOG" | sed "s|^rmdir $G||" | tr "\n" " ")" = "/configs/c.1/strings/0x409 /configs/c.1 /functions/ffs.mtp /functions/ncm.usb0 /strings/0x409  " ]'
out=$($GADGET_SH stop); rc=$?
check "stop: a second stop is harmless" '[ $rc = 0 ]'

### umtprd that never becomes ready: no bind, everything removed, failure
: > "$LOG"
out=$(UMTPRD="$W/bin/umtprd-broken" READY_TRIES=5 $GADGET_SH start); rc=$?
check "broken umtprd: start fails and says why" '[ $rc = 1 ] && printf "%s\n" "$out" | grep -q "^usb: ERROR: umtprd exited before writing its descriptors"'
check "broken umtprd: its own error reaches the log" 'printf "%s\n" "$out" | grep -qx "usb: umtprd: uMTPrd: cannot open the configuration file"'
check "umtprd is found by name (Alpine installs /bin/umtprd)" 'grep -qx "UMTPRD=\${UMTPRD:-umtprd}" aports/lume-usb/files/usr/libexec/lume/usb-gadget'
check "broken umtprd: nothing left bound or built" '[ ! -e "$G" ] && grep -qx "umount $W/ffs" "$LOG"'

### R36S: the SoC serial number when the kernel gives one
echo r36s > "$W/board"
echo "  c3d9b8674f4b94f6 " > "$W/soc0/serial_number"
rm -rf "$W/udc/"*; mkdir -p "$W/udc/ff300000.usb"
out=$($GADGET_SH start)
check "r36s: product and SoC serial" '[ "$(cat $G/strings/0x409/product)" = "Lume R36S" ] && [ "$(cat $G/strings/0x409/serialnumber)" = c3d9b8674f4b94f6 ] && [ "$(cat $G/UDC)" = ff300000.usb ]'
$GADGET_SH stop >/dev/null

### run (3.4): the R36S role switch follows the ID pin; TERM removes the gadget
mkdir -p "$W/role/ff300000.usb-role-switch" "$W/extcon/extcon0"
echo none > "$W/role/ff300000.usb-role-switch/role"
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"
export ROLE_CLASS="$W/role" EXTCON_CLASS="$W/extcon" POLL=0.1 POLL_IDLE=0.2 ROLE_RESCAN=2
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
i=0; while [ ! -s "$G/UDC" ] && [ $i -lt 30 ]; do sleep 0.1; i=$((i + 1)); done
sleep 0.3
check "run: device role with the ID pin high" '[ "$(cat $W/role/ff300000.usb-role-switch/role)" = device ] && [ "$(cat $G/UDC)" = ff300000.usb ]'
printf 'USB=0\nUSB-HOST=1\n' > "$W/extcon/extcon0/state"
sleep 0.4
check "run: host role while an OTG adapter pulls the ID pin low" '[ "$(cat $W/role/ff300000.usb-role-switch/role)" = host ]'
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"
sleep 0.4
check "run: back to device when the adapter is removed" '[ "$(cat $W/role/ff300000.usb-role-switch/role)" = device ]'
check "run: each role change logged once" '[ "$(grep -c "port role device" $W/run.out)" = 2 ] && [ "$(grep -c "port role host (ID pin low: OTG adapter)" $W/run.out)" = 1 ]'
kill -TERM $RUN; wait $RUN; rc=$?
check "run: TERM stops cleanly and removes the gadget" '[ $rc = 0 ] && [ ! -e "$G" ] && grep -q "usb: gadget removed" $W/run.out'

### run on the GA36: no role switch, nothing is written
echo ga36 > "$W/board"
rm -rf "$W/role/"* "$W/udc/"*; mkdir -p "$W/udc/musb-hdrc.2.auto"
printf 'USB=1\nUSB-HOST=1\n' > "$W/extcon/extcon0/state"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 1
kill -TERM $RUN; wait $RUN
check "run: GA36 has no role switch, the MUSB follows the ID pin by itself" '! grep -q "port role" $W/run.out && [ ! -e "$G" ]'

### lume-launcher 5.5: the PC lets go of the gadget -> the game lists are scanned again
printf '#!/bin/sh\necho "rc-service $*" >> "%s"\n' "$LOG" > "$W/bin/rc-service"
chmod +x "$W/bin/rc-service"
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
: > "$LOG"
RC_SERVICE="$W/bin/rc-service" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 0.5
check "pc: nothing restarted while no PC was ever configured" '! grep -q "^rc-service" "$LOG"'
echo configured > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.4
check "pc: nothing restarted while the PC is configured" '! grep -q "^rc-service" "$LOG"'
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.4
check "pc: disconnect restarts lume-index once" '[ "$(grep -c "^rc-service lume-index restart$" "$LOG")" = 1 ] && grep -q "usb: PC disconnected (not attached): rescanning the game lists" $W/run.out'
kill -TERM $RUN; wait $RUN

### game-experience-tuning 9.7: the gadget left unbound (umtprd reopened FunctionFS) is bound
### again, never while lume-sleep holds it
mkdir -p "$W/sleep/sleep"
# sleep_state <lines>: lume-sleep's state of the channel contract (lume-integration 3.2), the
# lines after `version 1`, written whole as the service does (lume_core::sleep::Status::to_state)
sleep_state() {
	printf 'version %s\n%s\n' "${SLEEP_VERSION:-1}" "$1" > "$W/sleep/.sleep.state.tmp"
	mv -f "$W/sleep/.sleep.state.tmp" "$W/sleep/sleep/state"
}
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
rm -f "$EV"
SLEEP_RUN="$W/sleep" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
i=0; while [ ! -s "$G/UDC" ] && [ $i -lt 30 ]; do sleep 0.1; i=$((i + 1)); done
sleep_state "$(printf 'phase suspended\nseq 4\nmode freeze\npid 1')"
echo "" > "$G/UDC"
sleep 0.8
check "unbound: left alone while lume-sleep has the console asleep" '[ -z "$(cat $G/UDC)" ]'
# the private one-line status of lume-sleep is not read any more: only its state counts
echo "suspended 4 freeze" > "$W/sleep/sleep.status"
sleep_state "$(printf 'phase awake\npid 1')"
echo 123 > "$W/sleep/sleep.usb.pid"
sleep 0.8
check "unbound: left alone while lume-sleep's own rebind waits" '[ -z "$(cat $G/UDC)" ]'
rm -f "$W/sleep/sleep.usb.pid"
sleep 0.9
check "unbound: bound again once awake with no rebind waiting" '[ "$(cat $G/UDC)" = musb-hdrc.2.auto ]'
check "unbound: said and logged as a usb event" 'grep -q "usb: gadget bound again to musb-hdrc.2.auto (it was left unbound)" $W/run.out && grep -q "usb OK gadget bound again: it was left unbound" "$EV"'
# a state of a version this build does not know: one event, and the console counts as awake
# (as without lume-sleep): the gadget is bound again
SLEEP_VERSION=2 sleep_state "$(printf 'phase suspended\nseq 5\nmode freeze')"
echo "" > "$G/UDC"
sleep 0.9
check "unbound: an unknown sleep state version is logged once and read as no service" \
	'[ "$(cat $G/UDC)" = musb-hdrc.2.auto ] && [ "$(grep -c "usb FAIL sleep state version 2 unknown (this side knows 1): service treated as unavailable" "$EV")" = 1 ]'
rm -f "$W/sleep/sleep/state" "$W/sleep/sleep.status"
kill -TERM $RUN; wait $RUN
rm -f "$W/udc/musb-hdrc.2.auto/state"

### USB network and root without a password (4.1, 4.2): the PC brings the NCM link up and down
mkdir -p "$W/net/usb0"
echo 0 > "$W/net/usb0/carrier"
# the lines dropbear 2026.91 writes (seen in Alpine with dropbear -B and an empty root password)
printf '%s\n' "[201] Nov 13 19:00:00 Auth succeeded with blank password for 'root' from 10.55.26.142:40000" \
	"[202] Nov 13 19:00:05 Exit before auth from <10.55.26.142:40002>: (user 'game', 1 fails): Max auth tries reached - user 'game'" > "$W/db.lines"
rm -f "$EV"; : > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
# umtprd takes 0.3 s before the bind: wait for it instead of a fixed time (flaky under load)
i=0; while ! grep -qx "ip link set usb0 up" "$LOG" && [ $i -lt 30 ]; do sleep 0.1; i=$((i + 1)); done
sleep 0.3
check "net: the interface is set up when the gadget is bound" 'grep -qx "ip link set usb0 up" "$LOG"'
check "net: nothing served while the PC has not brought the link up" '! grep -q "^udhcpd\|^dropbear " "$LOG"'
echo 1 > "$W/net/usb0/carrier"
sleep 0.8
check "net: 10.55.26.141/30 on the interface when the link comes up" 'grep -qx "ip addr replace 10.55.26.141/30 dev usb0" "$LOG"'
C="$W/udhcpd.conf.seen"
check "net: udhcpd hands out 10.55.26.142 only" 'grep -qx "start 10.55.26.142" $C && grep -qx "end 10.55.26.142" $C && grep -qx "max_leases 1" $C && grep -qx "interface usb0" $C && grep -qx "option subnet 255.255.255.252" $C'
check "net: no router and no DNS for the PC" '! grep -v "^#" $C | grep -qiE "router|dns|domain"'
check "ssh: root with no password, host key made in RAM, no forwarding, on 10.55.26.141 only" 'grep -qx "dropbear -F -E -R -B -j -k -p 10.55.26.141:22" "$LOG"'
check "ssh: events for the network and both logins" 'grep -q " usb OK network: up on usb0 (console 10.55.26.141, PC 10.55.26.142)$" $EV && grep -q " usb OK ssh: login accepted: with blank password for .root. from 10.55.26.142:40000$" $EV && grep -q " usb FAIL ssh: login refused: from <10.55.26.142:40002>: (user .game., 1 fails)" $EV'
db=$(cat "$W/run/dropbear.pid"); dh=$(cat "$W/run/udhcpd.pid")
echo 0 > "$W/net/usb0/carrier"
sleep 0.8
check "net: link down stops udhcpd and dropbear and clears the address" '! kill -0 $db 2>/dev/null && ! kill -0 $dh 2>/dev/null && grep -qx "ip addr flush dev usb0" "$LOG" && grep -q " usb OK network: down on usb0$" $EV'
### the link comes up again: both serve again, with nothing to set up on the card
: > "$LOG"
echo 1 > "$W/net/usb0/carrier"
sleep 0.8
check "ssh: a new link starts udhcpd and dropbear again" 'grep -q "^udhcpd " "$LOG" && grep -q "^dropbear " "$LOG"'
kill -TERM $RUN; wait $RUN
check "run: TERM with the link up stops everything" '[ ! -e "$G" ] && [ ! -e "$W/run/udhcpd.pid" ]'

### one /30 per console, from its serial number (2026-12-17): another serial, another
### network, so several consoles can be on the PC's cables at the same time
echo "  0123456789abcdef " > "$W/soc0/serial_number"
echo 0 > "$W/net/usb0/carrier"
rm -f "$EV"; : > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 0.6
echo 1 > "$W/net/usb0/carrier"
sleep 0.8
check "net: another serial takes another /30 (10.55.0.201, PC .202), ssh on it" 'grep -qx "ip addr replace 10.55.0.201/30 dev usb0" "$LOG" && grep -qx "start 10.55.0.202" "$W/udhcpd.conf.seen" && grep -qx "dropbear -F -E -R -B -j -k -p 10.55.0.201:22" "$LOG"'
kill -TERM $RUN; wait $RUN
echo 0 > "$W/net/usb0/carrier"
echo "  c3d9b8674f4b94f6 " > "$W/soc0/serial_number"

### second-card 2.6: card 2 is a second storage while lume-card has it ready, also with the cable on
card() { printf 'version 1\npid 1\n%s' "$1" > "$W/card.new"; mv "$W/card.new" "$W/card-state"; }
cmds() { sed -n 's/^umtprd -cmd://p' "$LOG" | tr '\n' ' '; }
ID=3f9c0a17be52d846
echo 1 > "$W/net/usb0/carrier"
echo configured > "$W/udc/musb-hdrc.2.auto/state"
: > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_ok() { i=0; while ! eval "$1" && [ $i -lt 40 ]; do sleep 0.1; i=$((i + 1)); done; eval "$1"; }
until_ok 'grep -q "^dropbear " "$LOG"'
sleep 0.6
mtp=$(cat "$W/run/umtprd.pid"); db=$(cat "$W/run/dropbear.pid"); dh=$(cat "$W/run/udhcpd.pid")
same_net() { [ "$(cat "$W/run/umtprd.pid")" = "$mtp" ] && [ "$(cat "$W/run/dropbear.pid")" = "$db" ] && [ "$(cat "$W/run/udhcpd.pid")" = "$dh" ] && kill -0 "$mtp" "$db" "$dh" && ! grep -q "ip addr flush" "$LOG"; }
check "card 2: without it umtprd is told nothing" '[ -z "$(cmds)" ]'
card "slot2 mounting
slot2-id $ID 42
"
sleep 0.6
check "card 2: not before it is ready" '[ -z "$(cmds)" ]'
card "slot2-id $ID 42
slot2 ready
"
check "card 2: shown when it comes in with the cable on" 'until_ok "[ \"\$(cmds)\" = \"mount:ROMS SD2 \" ]"'
sleep 0.6
check "card 2: told once, and the network, the SSH and umtprd are the same" '[ "$(cmds)" = "mount:ROMS SD2 " ] && same_net'
card "slot2-id $ID 43
slot2 ready
"
check "card 2: another mount is hidden and shown again" 'until_ok "[ \"\$(cmds)\" = \"mount:ROMS SD2 unmount:ROMS SD2 mount:ROMS SD2 \" ]"'
: > "$LOG"
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
check "card 2: the PC let go, both lists are read again" 'until_ok "grep -qx \"index-card2 scan\" \"$LOG\""'
echo configured > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.6
: > "$LOG"; touch "$W/cmd-fails"
mtp=$(cat "$W/run/umtprd.pid")
card "slot2 gone
"
check "card 2: a command that fails is tried again" 'until_ok "[ \$(cmds | wc -w) -ge 4 ]"'
rm "$W/cmd-fails"
sleep 0.8
: > "$LOG"
sleep 0.6
check "card 2: hidden when it leaves, and then quiet" '[ -z "$(cmds)" ] && grep -q "card 2 hidden from the PC" "$W/run.out" && [ "$(grep -c "did not take unmount" "$W/run.out")" = 1 ]'
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.8
check "card 2: without it only the lists of card 1 are read again" '! grep -q index-card2 "$LOG"'
printf 'version 2\nslot2 ready\nslot2-id %s 44\n' $ID > "$W/card-state"
sleep 0.6
check "card 2: a state of another version is no card" '[ -z "$(cmds)" ]'
kill -TERM $RUN; wait $RUN
rm -f "$W/card-state" "$W/udc/musb-hdrc.2.auto/state"
echo 0 > "$W/net/usb0/carrier"

### task 9.6: the network follows the UDC state, not VBUS (GA36 J1: VBUS 0 for ~5 s with the cable in)
mkdir -p "$W/power/axp20x-usb"
echo USB > "$W/power/axp20x-usb/type"
echo 1 > "$W/power/axp20x-usb/online"
echo 1 > "$W/net/usb0/carrier"
echo configured > "$W/udc/musb-hdrc.2.auto/state"
rm -f "$EV"; : > "$LOG"
POWER_CLASS="$W/power" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 1
check "vbus: UDC configured brings the network up" 'grep -qx "ip addr replace 10.55.26.141/30 dev usb0" "$LOG"'
: > "$LOG"
echo 0 > "$W/power/axp20x-usb/online"
echo 0 > "$W/net/usb0/carrier"
sleep 0.8
check "vbus: VBUS 0 with the UDC configured does not take the network down" '! grep -q "ip addr flush" "$LOG" && ! grep -q " usb OK network: down on usb0$" $EV'
check "vbus: the glitch is logged once as an event" '[ "$(grep -c " usb OK vbus glitch: axp20x-usb:0 while the UDC is configured, network kept$" $EV)" = 1 ]'
echo 1 > "$W/power/axp20x-usb/online"
sleep 0.5
check "vbus: VBUS back is logged" 'grep -q " usb OK vbus glitch over: " $EV'
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.5
check "udc: leaving configured takes the network down" 'grep -qx "ip addr flush dev usb0" "$LOG" && grep -q " usb OK network: down on usb0$" $EV'
: > "$LOG"
echo configured > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.8
check "udc: back to configured brings the network up again, even with the carrier at 0" 'grep -qx "ip link set usb0 up" "$LOG" && grep -qx "ip addr replace 10.55.26.141/30 dev usb0" "$LOG" && grep -q "^udhcpd " "$LOG" && grep -q "^dropbear " "$LOG"'
kill -TERM $RUN; wait $RUN
rm -f "$W/udc/musb-hdrc.2.auto/state"

### game-governor 7.1 (D20): the loop reads without processes and waits on its FIFO
now_cs() { read -r u _ </proc/uptime; echo $((${u%.*} * 100 + 1${u#*.} - 100)); }
# until_cs <centiseconds> <condition>: polls every 0.1 s, fails at the deadline
until_cs() {
	local end=$(($(now_cs) + $1))
	while ! eval "$2"; do
		[ "$(now_cs)" -ge "$end" ] && return 1
		sleep 0.1
	done
}
echo 1 > "$W/power/axp20x-usb/online"
echo 1 > "$W/net/usb0/carrier"

# the real rhythm (1 s while the UDC state changes, 2 s without change): a cable pulled after
# a long quiet time is seen within 2 s
echo configured > "$W/udc/musb-hdrc.2.auto/state"
rm -f "$EV"; : > "$LOG"
POWER_CLASS="$W/power" POLL=1 POLL_IDLE=2 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 500 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
sleep 4
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
t0=$(now_cs)
until_cs 400 'grep -q " usb OK network: down on usb0$" "$EV"'
dt=$(($(now_cs) - t0))
check "rhythm: a UDC state change is seen within 2 s while idle (took ${dt} cs)" '[ $dt -le 230 ]'
kill -TERM $RUN; wait $RUN

# the UDC goes away and comes back under another name: it is looked up again
echo configured > "$W/udc/musb-hdrc.2.auto/state"
rm -f "$EV"; : > "$LOG"
POWER_CLASS="$W/power" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
mv "$W/udc/musb-hdrc.2.auto" "$W/udc-away"
echo 0 > "$W/net/usb0/carrier"
until_cs 200 'grep -q " usb OK network: down on usb0$" "$EV"'
check "udc gone: the carrier decides again (network down)" 'grep -q " usb OK network: down on usb0$" "$EV"'
: > "$LOG"
mv "$W/udc-away" "$W/udc/musb-hdrc.3.auto"
until_cs 200 'grep -q "ip addr replace 10.55.26.141/30 dev usb0" "$LOG"'
check "udc back under a new name: found again, its configured state brings the network up" 'grep -qx "ip addr replace 10.55.26.141/30 dev usb0" "$LOG"'
kill -TERM $RUN; wait $RUN
rm -rf "$W/udc/"*; mkdir -p "$W/udc/musb-hdrc.2.auto"

# R36S: the role switch goes away and comes back: looked up again and set from the ID pin
rm -rf "$W/role/"*; mkdir -p "$W/role/ff300000.usb-role-switch"
echo none > "$W/role/ff300000.usb-role-switch/role"
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ "$(cat $W/role/ff300000.usb-role-switch/role)" = device ]'
rm -rf "$W/role/ff300000.usb-role-switch"
sleep 0.4
mkdir -p "$W/role/ff300001.usb-role-switch"
echo none > "$W/role/ff300001.usb-role-switch/role"
printf 'USB=0\nUSB-HOST=1\n' > "$W/extcon/extcon0/state"
until_cs 200 '[ "$(cat $W/role/ff300001.usb-role-switch/role)" = host ]'
check "role: a new role switch is found and follows the ID pin" '[ "$(cat $W/role/ff300001.usb-role-switch/role)" = host ]'
kill -TERM $RUN; wait $RUN
rm -rf "$W/role/"*
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"

# stop and TERM do not wait for the round to end (POLL_IDLE of 5 s)
POLL_IDLE=5 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ] && [ -s "$G/UDC" ]'
sleep 4
t0=$(now_cs)
$GADGET_SH stop > /dev/null
dt=$(($(now_cs) - t0))
check "stop: wakes the loop through its FIFO, which removes the gadget and exits (took ${dt} cs)" '[ $dt -lt 150 ] && ! kill -0 $RUN 2>/dev/null && [ ! -e "$G" ] && [ ! -e "$W/run/wake" ]'
wait $RUN
POLL_IDLE=5 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ] && [ -s "$G/UDC" ]'
sleep 4
t0=$(now_cs)
kill -TERM $RUN; wait $RUN; rc=$?
dt=$(($(now_cs) - t0))
check "TERM: the loop leaves the wait at once (took ${dt} cs)" '[ $rc = 0 ] && [ $dt -lt 150 ] && [ ! -e "$G" ]'

### lume-link 4.1 (D13): the USB option. Until here there was no settings file: on
S=$LUME_SETTINGS
# what each file means, the same cases as lume-core (settings.rs)
while IFS= read -r case; do
	case $case in '#'* | '') continue ;; esac
	want=${case%% *}
	printf '%b' "${case#* }" > "$S"
	$GADGET_SH start > /dev/null
	if [ -L "$G/configs/c.1/ffs.mtp" ]; then got=on; else got=off; fi
	check "usb option: $want for: ${case#* }" '[ $got = $want ] && [ -L $G/configs/c.1/ncm.usb0 ] && [ -s $G/UDC ]'
	$GADGET_SH stop > /dev/null
done < tests/usb/usb_ssh_cases.txt
rm -f "$S"; mkdir "$S"
$GADGET_SH start > /dev/null
check "usb option: on when the settings are not a file" '[ -L $G/configs/c.1/ffs.mtp ]'
$GADGET_SH stop > /dev/null
rmdir "$S"
# a card that fails in the middle of the reading: cat gave the line, and an error
mkdir "$W/badcard"
printf '#!/bin/sh\n/bin/busybox cat "$@"\n[ "$1" != "%s" ]\n' "$S" > "$W/badcard/cat"
chmod +x "$W/badcard/cat"
echo 'usb_ssh = false' > "$S"
PATH="$W/badcard:$PATH" $GADGET_SH start > /dev/null
check "usb option: on when the card gives a read error" '[ -L $G/configs/c.1/ffs.mtp ]'
$GADGET_SH stop > /dev/null
rm -f "$S"

# a dropbear with one open session: a child with the command line of the server, as the real
# one leaves (it runs itself again with -2), that does not die with it
mkdir "$W/ses"
cat > "$W/ses/dropbear" <<EOF
#!/bin/sh
echo "dropbear \$*" >> "$LOG"
if [ "\$1" != -2 ]; then
	"\$0" -2 5 "\$@" &
	echo \$! > "$W/session.pid"
fi
while :; do sleep 1; done
EOF
chmod +x "$W/ses/dropbear"
alive() { kill -0 "$1" 2>/dev/null && ! grep -q '^State:.Z' "/proc/$1/status" 2>/dev/null; }
# the SSH of the Wi-Fi, which the option does not touch
"$W/ses/dropbear" -2 -F -E -j -k -p 192.168.1.20:22 & wifi=$!

# turned off with the cable in and a session open, at the real rhythm
echo configured > "$W/udc/musb-hdrc.2.auto/state"
echo 'language = "pt"' > "$S"
rm -f "$EV"; : > "$LOG"
DROPBEAR="$W/ses/dropbear" RC_SERVICE="$W/bin/rc-service" POLL=1 POLL_IDLE=2 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 500 '[ -s "$W/session.pid" ]'
sleep 5
srv=$(cat "$W/run/dropbear.pid"); ses=$(cat "$W/session.pid"); mtp=$(cat "$W/run/umtprd.pid")
check "usb option: on without the key, with a session open" 'alive $srv && alive $ses && alive $mtp'
: > "$LOG"
echo 'usb_ssh = false' >> "$S"
t0=$(now_cs)
until_cs 800 '! alive $srv && ! alive $ses && ! alive $mtp'
dt=$(($(now_cs) - t0))
check "usb option off: server, session and MTP gone within 5 s (took ${dt} cs)" '[ $dt -le 500 ] && ! alive $srv && ! alive $ses && ! alive $mtp'
until_cs 500 'grep -q "^udhcpd " "$LOG"'
sleep 2
check "usb option off: the gadget is back with the network only" '[ ! -e $G/configs/c.1/ffs.mtp ] && [ ! -e $G/functions/ffs.mtp ] && [ -L $G/configs/c.1/ncm.usb0 ] && [ "$(cat $G/UDC)" = musb-hdrc.2.auto ]'
check "usb option off: address and udhcpd as before, no SSH" 'grep -qx "ip addr replace 10.55.26.141/30 dev usb0" "$LOG" && ! grep -q "^dropbear \|^umtprd " "$LOG" && [ ! -e "$W/run/dropbear.pid" ] && [ ! -e "$W/run/umtprd.pid" ]'
check "usb option off: logged, and what MTP copied is scanned" 'grep -q " usb OK usb option: turned off in the settings (no SSH, no file copy, no MTP)$" $EV && [ "$(grep -c "^rc-service lume-index restart$" "$LOG")" = 1 ]'
check "usb option off: the SSH of the Wi-Fi goes on" 'alive $wifi'

# on again, with the cable in
t0=$(now_cs)
echo 'usb_ssh = true' > "$S"
until_cs 1200 'grep -q "^dropbear -F" "$LOG"'
dt=$(($(now_cs) - t0))
check "usb option on again: SSH and MTP back within 10 s (took ${dt} cs)" '[ $dt -le 1000 ] && [ -L $G/configs/c.1/ffs.mtp ] && alive $(cat $W/run/umtprd.pid) && alive $(cat $W/run/dropbear.pid) && [ "$(cat $G/UDC)" = musb-hdrc.2.auto ]'
kill -TERM $RUN; wait $RUN; rc=$?
check "usb option: TERM still removes everything" '[ $rc = 0 ] && [ ! -e "$G" ] && [ ! -e "$W/run/wake" ]'
kill $(cat "$W/session.pid") 2>/dev/null

# faster rounds from here
gone() { [ ! -e "$G/configs/c.1/ffs.mtp" ] && [ -s "$G/UDC" ]; }
back() { [ -L "$G/configs/c.1/ffs.mtp" ] && [ -s "$G/UDC" ]; }
# started with it off (a reboot): neither SSH nor MTP at any moment, and a session that a
# crashed run left behind is cut
echo 'usb_ssh = false' > "$S"
"$W/ses/dropbear" -2 -F -p 10.55.26.141:22 & old=$!
sleep 0.2
rm -f "$EV"; : > "$LOG"
REPLUG=0.1 SLEEP_RUN="$W/sleep" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q "^udhcpd " "$LOG"'
sleep 0.5
check "usb option off at the start: the network only, no SSH and no MTP" 'gone && ! grep -q "^dropbear \|^umtprd \|functionfs" "$LOG" && grep -q "bound to musb-hdrc.2.auto (NCM only: the USB option is off)" $W/run.out'
check "usb option off at the start: an old session is cut" '! alive $old && alive $wifi'
# left unbound: bound again, with no umtprd to wait for
echo "not attached" > "$W/udc/musb-hdrc.2.auto/state"
sleep 0.5
echo "" > "$G/UDC"
until_cs 200 '[ "$(cat $G/UDC)" = musb-hdrc.2.auto ]'
check "usb option off: a gadget left unbound is bound again" '[ "$(cat $G/UDC)" = musb-hdrc.2.auto ]'
echo configured > "$W/udc/musb-hdrc.2.auto/state"
# the file goes away (or the card): on
rm -f "$S"
until_cs 300 back
check "usb option: on when the file goes away" back
# a file older than the last one (the clock of the console went back)
echo 'usb_ssh = false' > "$S.new"; touch -d "2001-01-01 00:00:00" "$S.new"; mv "$S.new" "$S"
until_cs 300 gone
check "usb option: a file with an older time is seen" gone
# two changes in the same second: the last one counts
echo 'usb_ssh = true' > "$S.new"; touch -d "2001-01-01 00:00:00" "$S.new"; mv "$S.new" "$S"
until_cs 300 back
check "usb option: a second change with the same time is seen" back
sleep 1
# another setting changes: nothing is taken down
: > "$LOG"; pid=$(cat "$W/run/umtprd.pid")
printf 'theme = "x"\nusb_ssh = true\n' > "$S"
sleep 1
check "usb option: another setting does not touch the gadget" 'alive $pid && ! grep -q "^rmdir\|flush" "$LOG"'
# lume-sleep holds the gadget: later
sleep_state "$(printf 'phase suspended\nseq 4\nmode freeze')"
echo 'usb_ssh = false' > "$S"
sleep 1
check "usb option: waits while lume-sleep has the console asleep" back
sleep_state "phase awake"
until_cs 300 gone
check "usb option: obeyed once awake" gone
kill -TERM $RUN; wait $RUN
kill $wifi 2>/dev/null
rm -f "$S" "$W/udc/musb-hdrc.2.auto/state"

### lume-link 3.1 (D2, D3, D4): lume-link runs only while a cable network is up
# a fake lume-link: logs its arguments, a TERM, and gives up by itself after ~0.5 s when
# link.giveup exists (what the real one does after 30 s with no centre: a PC on the cable)
L="$W/link.log"
cat > "$W/bin/lume-link" <<EOF
#!/bin/sh
echo "start \$*" >> "$L"
trap 'echo "term \$*" >> "$L"; exit 0' TERM
n=0
while :; do
	sleep 0.1
	n=\$((n + 1))
	if [ -e "$W/link.giveup" ] && [ \$n -ge 5 ]; then echo "gave up \$*" >> "$L"; exit 0; fi
done
EOF
chmod +x "$W/bin/lume-link"
export LUME_LINK="$W/bin/lume-link"
linkpid() { cat "$W/run/link.$1.pid" 2>/dev/null || echo 0; }

# device role: the console is the gadget, the other end brings the network up
echo 0 > "$W/net/usb0/carrier"
rm -f "$EV" "$L"; : > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 0.6
check "link device: no lume-link while the cable network is down" '[ ! -e "$L" ]'
echo 1 > "$W/net/usb0/carrier"
until_cs 300 '[ -s "$L" ]'
check "link device: lume-link as a member at the .1, the centre looked for at the .2" '[ "$(cat $L)" = "start member --center 10.55.26.142 --model ga36" ] && alive $(linkpid usb0)'
check "usb item (4.2): the console's address on the cable for the Settings, in the state" '[ "$(state)" = "$(sample $RUN no-host)" ] && [ "$(sed -n "s/^address //p" $W/run/state)" = 10.55.26.141 ]'
check "usb state: written whole (no temporary left)" '[ -z "$(ls -A $W/run | grep "^\.")" ]'
p=$(linkpid usb0)
# the lease udhcpd gave the PC (one address, for a day) must not outlive the cable
echo "lease of the PC" > "$W/run/udhcpd.leases"
echo 0 > "$W/net/usb0/carrier"
until_cs 300 'grep -q "^term" "$L"'
check "link device: cable pulled, lume-link gets a TERM" 'grep -qx "term member --center 10.55.26.142 --model ga36" "$L" && ! alive $p && [ ! -e "$W/run/link.usb0.pid" ]'

# the cable on a PC: nothing answers at the .2, lume-link gives up and is not started again
rm -f "$L"; touch "$W/link.giveup"
echo 1 > "$W/net/usb0/carrier"
until_cs 300 'grep -q "^gave up" "$L" 2>/dev/null'
sleep 1.5
check "link pc: lume-link gives up by itself and is not started again while the network stays" '[ "$(grep -c "^start" "$L")" = 1 ] && ! alive $(linkpid usb0)'
check "link pc: SSH goes on as before" 'alive $(cat $W/run/dropbear.pid)'
rm -f "$W/link.giveup" "$L" "$EV"
echo 0 > "$W/net/usb0/carrier"
until_cs 300 'grep -q " usb OK network: down on usb0$" "$EV"'
check "link pc: a lume-link that already gave up gets no TERM" '[ ! -e "$L" ]'
# up again with lume-link running: TERM of the service stops it
echo 1 > "$W/net/usb0/carrier"
until_cs 300 '[ -s "$L" ]'
check "lease: the next cable (another console after the PC) finds the lease file empty and udhcpd new" '[ ! -s "$W/run/udhcpd.leases" ] && alive $(cat $W/run/udhcpd.pid)'
p=$(linkpid usb0)
check "usb state: the address stays while the service runs" '[ "$(state)" = "$(sample $RUN no-host)" ]'
kill -TERM $RUN; wait $RUN
until_cs 200 'grep -q "^term" "$L"'
check "link device: TERM of the service stops lume-link" 'grep -q "^term member --center" "$L" && ! alive $p'
check "usb state: removed when the service stops" '[ ! -e "$W/run/state" ]'
echo 0 > "$W/net/usb0/carrier"

### lume-link 5.7: a new host on the cable while the UDC stays "configured". The GA36 came off
### the PC with its UDC configured (VBUS 0 there is a glitch); the R36S powered the cable and
### enumerated it again within one round: the carrier count moved, the network starts again
echo 1 > "$W/power/axp20x-usb/online"
echo 1 > "$W/net/usb0/carrier"
echo 4 > "$W/net/usb0/carrier_changes"
echo configured > "$W/udc/musb-hdrc.2.auto/state"
rm -f "$EV" "$L"; : > "$LOG"; touch "$W/link.giveup"
POWER_CLASS="$W/power" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
# the PC session: the member finds no centre and gives up
until_cs 300 'grep -q "^gave up" "$L" 2>/dev/null'
rm -f "$W/link.giveup"
# the PC cable out: VBUS 0, the UDC still configured, no disconnect seen: the network stays
echo 0 > "$W/power/axp20x-usb/online"
sleep 1
check "new host: a VBUS glitch with no disconnect keeps the network (the glitch rule)" '[ "$(grep -c " usb OK network: up on usb0" "$EV")" = 1 ] && ! grep -q " usb OK network: down on usb0$" "$EV" && [ "$(grep -c "^start" "$L")" = 1 ]'
# the R36S powers the cable: a disconnect and a new enumeration between two rounds; the carrier
# still off at one look starts nothing
echo 1 > "$W/power/axp20x-usb/online"
echo "lease of the PC" > "$W/run/udhcpd.leases"
echo 0 > "$W/net/usb0/carrier"
echo 5 > "$W/net/usb0/carrier_changes"
sleep 0.6
check "new host: the carrier off alone starts nothing" '[ "$(grep -c "^start" "$L")" = 1 ] && ! grep -q "a new host" "$EV"'
echo 1 > "$W/net/usb0/carrier"
echo 6 > "$W/net/usb0/carrier_changes"
until_cs 400 '[ "$(grep -c "^start" "$L")" = 2 ]'
check "new host: the network starts again with a fresh lease and a new lume-link member" 'grep -q " usb OK network: a new host on usb0, started again$" "$EV" && grep -q " usb OK network: down on usb0$" "$EV" && [ "$(grep -c " usb OK network: up on usb0" "$EV")" = 2 ] && [ ! -s "$W/run/udhcpd.leases" ] && [ "$(tail -n 1 $L)" = "start member --center 10.55.26.142 --model ga36" ] && alive $(linkpid usb0)'
check "new host: SSH and the gadget stay as they were (MTP kept, dropbear back)" '[ -L "$G/configs/c.1/ffs.mtp" ] && alive $(cat $W/run/dropbear.pid)'
sleep 1
check "new host: started once for one enumeration" '[ "$(grep -c "a new host on usb0" "$EV")" = 1 ] && [ "$(grep -c "^start" "$L")" = 2 ]'
p=$(linkpid usb0)
kill -TERM $RUN; wait $RUN
until_cs 200 'grep -q "^term" "$L"'
rm -f "$W/net/usb0/carrier_changes" "$W/udc/musb-hdrc.2.auto/state"
echo 0 > "$W/net/usb0/carrier"

# host role: another console on the port shows up as a cdc_ncm interface (udev: host-add).
# The other console publishes its serial; its /30 is 10.55.0.200/30 (see "another serial").
mkdir -p "$W/usbdev/1-1/1-1:1.0" "$W/usbdev/1-2/1-2:1.0"
echo "Lume Retro OS" > "$W/usbdev/1-1/manufacturer"
echo "Lume R36S" > "$W/usbdev/1-1/product"
echo 0123456789abcdef > "$W/usbdev/1-1/serial"
echo "Realtek" > "$W/usbdev/1-2/manufacturer"
echo 001122 > "$W/usbdev/1-2/serial"
plug() {  # interface usb-device
	mkdir -p "$W/net/$1"
	ln -s "$W/usbdev/$2/$2:1.0" "$W/net/$1/device"
}
out=$($GADGET_SH host-add usb1); rc=$?
check "link host: host-add without the run loop does nothing" '[ $rc = 0 ] && [ "$out" = "usb: host-add usb1: no run loop, nothing to do" ]'
out=$($GADGET_SH host-add "usb1;x" 2>&1); rc=$?
check "link host: an odd interface name is refused" '[ $rc = 2 ]'
rm -f "$EV" "$L"; : > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
plug usb1 1-1
$GADGET_SH host-add usb1
until_cs 300 '[ -s "$L" ]'
check "link host: this console is the centre at the .2 of the other console's /30" '[ "$(cat $L)" = "start center --listen 10.55.0.202 --search-ms 0 --model ga36" ] && alive $(linkpid usb1)'
check "link host: the address on the interface, and an event" 'grep -qx "ip link set usb1 up" "$LOG" && grep -qx "ip addr replace 10.55.0.202/30 dev usb1" "$LOG" && grep -q " usb OK link: host role, Lume R36S on usb1 (this console 10.55.0.202, the other 10.55.0.201)$" "$EV"'
check "link host: the device-role network is not touched" '! grep -q "addr .* dev usb0" "$LOG"'
$GADGET_SH host-add usb1
sleep 0.5
check "link host: a second add of the same interface starts nothing" '[ "$(grep -c "^start" "$L")" = 1 ]'
p=$(linkpid usb1)
rm -rf "$W/net/usb1"
$GADGET_SH host-remove usb1
until_cs 300 'grep -q "^term" "$L"'
check "link host: cable pulled, lume-link gets a TERM" 'grep -qx "term center --listen 10.55.0.202 --search-ms 0 --model ga36" "$L" && ! alive $p && [ ! -e "$W/run/host.usb1" ] && grep -q " usb OK link: host role, the other console left usb1$" "$EV"'
# a network adapter that is not a Lume console (a USB Ethernet of the same driver)
rm -f "$L"
plug usb2 1-2
$GADGET_SH host-add usb2
until_cs 300 'grep -q "link: usb2" "$EV"'
check "link host: an interface that is not a Lume console is left alone" '[ ! -e "$L" ] && ! grep -q "dev usb2" "$LOG" && grep -q " usb OK link: usb2 is not a Lume console (Realtek), left alone$" "$EV"'
$GADGET_SH host-remove usb2
$GADGET_SH host-remove wlan0
sleep 0.5
check "link host: a remove of an interface never added does nothing" '[ ! -e "$L" ] && ! grep -q "left usb2\|left wlan0" "$EV"'
kill -TERM $RUN; wait $RUN
rm -rf "$W/net/usb2"

# the other console was already on the port when the service started (udev came first)
plug usb1 1-1
rm -f "$EV" "$L"; : > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -s "$L" ]'
check "link host: a console already on the port is found when the loop starts" '[ "$(cat $L)" = "start center --listen 10.55.0.202 --search-ms 0 --model ga36" ]'
p=$(linkpid usb1)
kill -TERM $RUN; wait $RUN
until_cs 200 'grep -q "^term" "$L"'
check "link host: TERM of the service stops lume-link and clears the address" 'grep -qx "term center --listen 10.55.0.202 --search-ms 0 --model ga36" "$L" && ! alive $p && grep -qx "ip addr flush dev usb1" "$LOG" && [ ! -e "$W/run/host.usb1" ]'
rm -rf "$W/net/usb1"

# the GA36 as the host with no 5 V on the cable (3.3): said once after a while, taken back when
# the power or a device comes
rm -f "$EV" "$L"; : > "$LOG"
echo 0 > "$W/power/axp20x-usb/online"
printf 'USB=0\nUSB-HOST=1\n' > "$W/extcon/extcon0/state"
mkdir -p "$W/nodev"
echo N > "$W/hostnovbus"
POWER_CLASS="$W/power" USB_DEVICES="$W/nodev" NOPOWER_AFTER=1 HOST_NO_VBUS="$W/hostnovbus" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 500 '[ -s "$L" ]'
check "no power: lume-link says so for the launcher, with an event" '[ "$(cat $L)" = "start no-power --model ga36" ] && alive $(linkpid power) && grep -q " usb OK link: host role with no power on the cable (axp20x-usb:0)" "$EV"'
sleep 1
check "no power: said once" '[ "$(grep -c "^start" "$L")" = 1 ]'
p=$(linkpid power)
mkdir -p "$W/nodev/1-1"
until_cs 400 'grep -q "^term" "$L"'
check "no power: over when a device shows up (a powered hub)" 'grep -qx "term no-power --model ga36" "$L" && ! alive $p && grep -q " usb OK link: the host role without power is over$" "$EV"'
rmdir "$W/nodev/1-1"
echo Y > "$W/hostnovbus"
rm -f "$L"
sleep 2
check "no power: quiet while the host role without 5 V is on trial" '[ ! -e "$L" ]'
echo N > "$W/hostnovbus"
until_cs 500 '[ -s "$L" ]'
kill -TERM $RUN; wait $RUN
until_cs 200 'grep -q "^term" "$L"'
check "no power: TERM of the service stops lume-link" 'grep -qx "term no-power --model ga36" "$L"'
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"
rm -f "$L"
POWER_CLASS="$W/power" USB_DEVICES="$W/nodev" NOPOWER_AFTER=1 HOST_NO_VBUS="$W/hostnovbus" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 2.5
check "no power: nothing with no adapter on the port" '[ ! -e "$L" ]'
kill -TERM $RUN; wait $RUN
echo 1 > "$W/power/axp20x-usb/online"

# without the program (lume-link not installed): the network as before, nothing started
rm -f "$L"; : > "$LOG"
echo 1 > "$W/net/usb0/carrier"
LUME_LINK="$W/none" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q "^udhcpd " "$LOG"'
check "link: without lume-link installed the network comes up as before" '[ ! -e "$L" ] && [ ! -e "$W/run/link.usb0.pid" ]'
kill -TERM $RUN; wait $RUN
echo 0 > "$W/net/usb0/carrier"

### console-host (lume-link, USB-C to USB-C cable): the R36S becomes the host by request
RS="$W/role/ff300000.usb-role-switch/role"
REG="$W/reg/regulator.7/state"
rm -rf "$W/role/"* "$W/udc/"*
mkdir -p "$W/role/ff300000.usb-role-switch" "$W/reg/regulator.1" "$W/reg/regulator.7" "$W/udc/ff300000.usb"
echo device > "$RS"
echo "not attached" > "$W/udc/ff300000.usb/state"
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"
echo vcc_sys > "$W/reg/regulator.1/name"; echo enabled > "$W/reg/regulator.1/state"
echo otg_switch > "$W/reg/regulator.7/name"; echo disabled > "$REG"
# the kernel: the VBUS regulator follows the role switch
vbusd() {
	local r c s
	while :; do
		read -r r < "$RS"; read -r c < "$REG"
		if [ "$r" = host ]; then s=enabled; else s=disabled; fi
		[ "$s" = "$c" ] || echo $s > "$REG"
		sleep 0.05
	done
}
vbusd & VBUSD=$!
printf '#!/bin/sh\necho "modprobe $*" >> "%s"\n' "$LOG" > "$W/bin/modprobe"
chmod +x "$W/bin/modprobe"
export REGULATOR_CLASS="$W/reg" MODPROBE="$W/bin/modprobe" CONSOLE_HOST_WAIT=3 HOST_BACK_WAIT=0
# console-host is asked by the search from the game menu (lume-link 5.4): lume-run's flag with the
# game's pid, in the format of the sample both sides test (lume-core's signals.rs writes it)
SF="$W/link-search"
export LINK_SEARCH="$SF"
sleep 1000 & GAME=$!
ask() { sed "s/^4242\$/$GAME/" lume/lume-core/samples/link-flag > "$SF"; }
# the status of the last ask once the run loop took the flag (a refusal is at once)
asked() { until_cs 300 '[ ! -e "$SF" ]'; sleep 0.2; }

# lume-integration 3.1 (decision 3 of docs/SERVICOS.md section 20): the command and its answer
# file are gone; the search is the way in
out=$($GADGET_SH console-host on 2>&1); rc=$?
check "console-host: the command is gone (usage)" '[ $rc = 2 ] && ! printf "%s" "$out" | grep -q "console-host"'
check "console-host: no command left in the script" '! grep -q "cmd_console_host\|console-host on)\|console-host off)" aports/lume-usb/files/usr/libexec/lume/usb-gadget'
rm -f "$EV" "$L" "$SF"; : > "$LOG"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ] && [ -s "$G/UDC" ]'
check "console-host: never on, no host line in the state" '[ -z "$(chs)" ] && [ "$(state)" = "$(sample $RUN no-host)" ]'

# a PC on the cable: never (two VBUS sources). With the gadget network up the search only starts
# the member again (its own test below); here the PC has the gadget but no network yet
mv "$W/net/usb0" "$W/net/usb0.off"
echo configured > "$W/udc/ff300000.usb/state"
sleep 0.5
ask; asked
check "console-host: refused while a PC has the gadget configured" '[ "$(chs)" = "refused the port is in use (UDC configured, VBUS unknown): never the host while a PC or another console powers the cable" ] && [ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
check "console-host: the refusal is an event" 'grep -q " usb FAIL console-host: refused: the port is in use (UDC configured, VBUS unknown)" "$EV"'
echo "not attached" > "$W/udc/ff300000.usb/state"
mv "$W/net/usb0.off" "$W/net/usb0"
# an OTG adapter: the port is already host
printf 'USB=0\nUSB-HOST=1\n' > "$W/extcon/extcon0/state"
until_cs 300 '[ "$(cat $RS)" = host ]'
ask; asked
check "console-host: refused with an OTG adapter on the port" '[ "$(chs)" = "refused an OTG adapter is on the port: the port is already host" ]'
printf 'USB=0\nUSB-HOST=0\n' > "$W/extcon/extcon0/state"
until_cs 300 '[ "$(cat $RS)" = device ]'

# nobody comes within CONSOLE_HOST_WAIT: everything back
: > "$LOG"
t0=$(now_cs)
ask
until_cs 800 '[ "$(chs)" = "off no Lume console within 3 s" ]'
dt=$(($(now_cs) - t0))
check "console-host: no console within 3 s, off again (took ${dt} cs)" '[ "$(chs)" = "off no Lume console within 3 s" ] && [ $dt -le 600 ]'
check "console-host: back to the device role, VBUS off" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
check "console-host: each step logged" 'grep -q "usb: console-host: port role host" $W/run.out && grep -q "usb: console-host: VBUS on (otg_switch enabled)" $W/run.out && grep -qx "modprobe cdc_ncm" "$LOG" && grep -q "usb: console-host: VBUS off (otg_switch disabled)" $W/run.out && grep -q " usb OK console-host: off (no Lume console within 3 s), the port is a device again$" "$EV"'

# another console comes: this one is the centre
rm -f "$L"
ask
until_cs 300 '[ "$(cat $RS)" = host ] && [ "$(chs)" = waiting ]'
check "console-host: host role and VBUS on while waiting" '[ "$(cat $REG)" = enabled ]'
plug usb1 1-1
$GADGET_SH host-add usb1
until_cs 500 '[ "$(chs)" = "on usb1 10.55.0.202 10.55.0.201" ]'
check "console-host: on, the state names the interface and both addresses (the sample of both sides)" '[ "$(state)" = "$(sample $RUN)" ]'
check "console-host: lume-link is the centre on the address of the link" '[ "$(cat $L)" = "start center --listen 10.55.0.202 --search-ms 0 --model ga36" ] && alive $(linkpid usb1)'
sleep 0.8
check "console-host: the ID pin (high) does not take the role back while on" '[ "$(cat $RS)" = host ] && [ "$(cat $REG)" = enabled ]'
ask; asked
check "console-host: asked again while on, the same state, nothing restarted" '[ "$(state)" = "$(sample $RUN)" ] && [ "$(grep -c "^start" "$L")" = 1 ]'
# the other console leaves (cable pulled)
p=$(linkpid usb1)
rm -rf "$W/net/usb1"
$GADGET_SH host-remove usb1
until_cs 300 '[ "$(cat $RS)" = device ]'
sleep 0.3
check "console-host: the other console left, lume-link stopped, device role, VBUS off" 'grep -qx "term center --listen 10.55.0.202 --search-ms 0 --model ga36" "$L" && ! alive $p && [ "$(chs)" = "off the other console left" ] && [ "$(cat $REG)" = disabled ] && [ ! -e "$W/run/host.usb1" ]'
# the console already enumerated when asked
plug usb1 1-1
ask
until_cs 300 '[ "$(chs)" = "on usb1 10.55.0.202 10.55.0.201" ]'
check "console-host: on with the console already enumerated" '[ "$(chs)" = "on usb1 10.55.0.202 10.55.0.201" ]'
p=$(linkpid usb1)
rm -rf "$W/net/usb1"
$GADGET_SH host-remove usb1
until_cs 300 '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
# the gadget network comes back with a PC
: > "$LOG"
echo configured > "$W/udc/ff300000.usb/state"
until_cs 300 'grep -q "^udhcpd " "$LOG"'
check "console-host: after off, a PC gets the network as before" 'grep -q "ip addr replace .* dev usb0" "$LOG"'
echo "not attached" > "$W/udc/ff300000.usb/state"
until_cs 300 'grep -q " usb OK network: down on usb0$" "$EV"'
sleep 0.5
# on, then the service stops: the port is a device again and the state is gone
plug usb1 1-1
ask
until_cs 300 '[ "$(chs)" = "on usb1 10.55.0.202 10.55.0.201" ]'
p=$(linkpid usb1)
kill -TERM $RUN; wait $RUN
until_cs 200 '! alive $p'
check "console-host: TERM of the service turns it off" '[ "$(cat $RS)" = device ] && ! alive $p && grep -q " usb OK console-host: off (the USB service stopped), the port is a device again$" "$EV" && [ ! -e "$W/run/state" ]'
rm -rf "$W/net/usb1"
kill $GAME

### lume-link 5.4: the search asked from the game menu. lume-run (no root) writes LINK_SEARCH with
### the game's pid; the run loop reads it once, removes it, and on the R36S turns console-host on.
SF="$W/link-search"
export LINK_SEARCH="$SF"
rm -f "$EV" "$L" "$SF"; : > "$LOG"
echo "not attached" > "$W/udc/ff300000.usb/state"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ] && [ "$(cat $RS)" = device ]'
sleep 0.5
check "link search: no flag, nothing (no host role, no event)" '[ "$(cat $RS)" = device ] && ! grep -q "link search" "$EV" 2>/dev/null'
# a flag of a game that is gone, or not a pid: removed, nothing done
echo 999999 > "$SF"
until_cs 300 '[ ! -e "$SF" ]'
echo "1;x" > "$SF"
until_cs 300 '[ ! -e "$SF" ]'
sleep 0.5
check "link search: a flag of a game that is gone (or not a pid) is removed and does nothing" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ] && ! grep -q "link search" "$EV" 2>/dev/null'
# the game asks: console-host on with its whole wait and its logs
sleep 1000 & GAME=$!
echo $GAME > "$SF"
until_cs 300 '[ "$(cat $RS)" = host ] && [ "$(chs)" = waiting ]'
check "link search (R36S): the flag is read once and removed, console-host on" '[ ! -e "$SF" ] && grep -q " usb OK link search: asked from the game menu, console-host on$" "$EV" && grep -q " usb OK console-host: on, waiting 3 s for another console$" "$EV" && [ "$(cat $REG)" = enabled ]'
plug usb1 1-1
$GADGET_SH host-add usb1
until_cs 500 '[ -s "$L" ]'
check "link search (R36S): another console found, lume-link the centre on the link" '[ "$(cat $L)" = "start center --listen 10.55.0.202 --search-ms 0 --model ga36" ] && [ "$(chs)" = "on usb1 10.55.0.202 10.55.0.201" ]'
kill -TERM $RUN; wait $RUN
check "link search (R36S): TERM leaves the device role and VBUS off" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
kill $GAME
rm -rf "$W/net/usb1"
rm -f "$SF"

### lume-link 5.5: the automatic link of the direct cable. The R36S probes the cable (VBUS on for
### PROBE_WAIT, every PROBE_EVERY) only while a game that links by itself is open (lume-run's
### flag with the game's pid) and the port is free; it keeps the host role only for a Lume console.
AF="$W/link-auto"
# PROBE_JITTER=0: a fixed period here; the random part has its own test (lume-link 5.6)
# PROBE_IDLE_EVERY=0: only the games of the flag; the standby probes have their own test (5.11)
export LINK_AUTO="$AF" PROBE_IDLE_EVERY=0 PROBE_EVERY=1 PROBE_WAIT=0.5 PROBE_POLL=0.1 PROBE_JITTER=0 USB_DEVICES="$W/usbbus"
mkdir -p "$W/usbbus/usb1"   # the root hub of the port: not a device that answered
echo "not attached" > "$W/udc/ff300000.usb/state"
# every change of VBUS (the regulator), in order
vbuswatch() {
	local c p=""
	while :; do
		read -r c < "$REG"
		[ "$c" = "$p" ] || echo "$c" >> "$W/vbus.log"
		p=$c
		sleep 0.01
	done
}
vbus_on() {
	local n
	n=$(grep -c '^enabled$' "$W/vbus.log" 2>/dev/null)
	echo "${n:-0}"
}
# the other end of the cable: something enumerates once the port is host (VBUS on); a Lume
# console then shows its network
peer() {  # lume|other
	# the start of a probe, not the tail of one (a probe is quiet: not in the state; its tail
	# sets the role back first)
	while [ "$(cat "$RS")" != host ]; do sleep 0.02; done
	mkdir -p "$W/usbbus/1-1"
	[ "$1" = lume ] || return 0
	sleep 0.3
	plug usb1 1-1
	$GADGET_SH host-add usb1
}
rm -f "$EV" "$L" "$W/vbus.log" "$AF"; : > "$LOG"
vbuswatch & VW=$!
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ] && [ "$(cat $RS)" = device ]'
sleep 1.5
check "auto link: no game that links by itself, no probe: VBUS never on" '[ "$(vbus_on)" = 0 ] && ! grep -q "auto link" $W/run.out'
# a flag left by a game that is gone does not count
echo 999999 > "$AF"
sleep 1
check "auto link: a flag whose game is gone does not count" '[ "$(vbus_on)" = 0 ]'
# the game opens: probes, each one short and back to the device role
sleep 1000 & GAME=$!
echo $GAME > "$AF"
sleep 3.5
n=$(vbus_on)
check "auto link: a game open and the port free: a probe every second or so (saw $n)" '[ $n -ge 2 ] && [ $n -le 4 ]'
until_cs 200 '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
check "auto link: VBUS off and the device role between the probes, the state untouched by them" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ] && [ -z "$(chs)" ] && [ "$(state)" = "$(sample $RUN no-host)" ]'
check "auto link: probing said once, the probes themselves not logged" '[ "$(grep -c "auto link: probing for another console every 1 s" "$EV")" = 1 ] && ! grep -q "console-host: on, waiting" "$EV" && ! grep -q "console-host: port role host" $W/run.out'
check "auto link: cdc_ncm loaded once for every probe" '[ "$(grep -c "^modprobe cdc_ncm" "$LOG")" = 1 ]'
# a PC comes: never VBUS with the UDC in use
until_cs 300 '[ "$(cat $REG)" = disabled ] && [ "$(cat $RS)" = device ]'
echo configured > "$W/udc/ff300000.usb/state"
until_cs 300 'grep -q "auto link: stopped probing (a PC or another console powers the cable (UDC configured" "$EV"'
n=$(vbus_on)
sleep 2
check "auto link: a PC on the cable stops the probes, VBUS stays off" '[ "$(vbus_on)" = $n ] && [ "$(cat $REG)" = disabled ] && [ "$(cat $RS)" = device ]'
echo "not attached" > "$W/udc/ff300000.usb/state"
until_cs 300 '[ "$(grep -c "auto link: probing for another console" "$EV")" = 2 ]'
check "auto link: the PC gone, probing again (said once more)" '[ "$(grep -c "auto link: probing for another console" "$EV")" = 2 ]'
# the GA36 at the other end: it answers, its network shows, the link stays
rm -f "$L"
peer lume &
until_cs 500 '[ -s "$L" ] && grep -q "auto link: another console on usb1" $W/run.out'
check "auto link: another console found: lume-link the centre on the link" '[ "$(tail -n 1 $L)" = "start center --listen 10.55.0.202 --search-ms 0 --model ga36" ] && alive $(linkpid usb1) && grep -q "usb: auto link: another console on usb1, linked" $W/run.out'
sleep 1.5
check "auto link: the host role and VBUS stay with a console on the cable" '[ "$(cat $RS)" = host ] && [ "$(cat $REG)" = enabled ] && [ "$(chs)" = "on usb1 10.55.0.202 10.55.0.201" ] && [ "$(grep -c " usb OK console-host: another console on usb1" "$EV")" = 1 ]'
# the game closes: the link goes, VBUS off, no more probes
p=$(linkpid usb1)
kill $GAME
until_cs 300 '[ "$(cat $RS)" = device ]'
sleep 0.3
check "auto link: the game closed: lume-link stopped, device role, VBUS off" '! alive $p && [ "$(cat $REG)" = disabled ] && [ "$(chs)" = "off no game waits for a link" ] && grep -q " usb OK auto link: stopped probing (no game waits for a link)$" "$EV"'
n=$(vbus_on)
sleep 1.5
check "auto link: no probe after the game closed" '[ "$(vbus_on)" = $n ]'
rm -rf "$W/net/usb1" "$W/usbbus/1-1"
# something that is not a Lume console answers: the whole wait once, then no more probes
sleep 1000 & GAME=$!
echo $GAME > "$AF"
peer other &
until_cs 800 'grep -q "auto link: a USB device that is not a Lume console is on the cable" "$EV"'
check "auto link: a device that answers gets the whole wait, then the probes stop for this game" 'grep -q "usb: auto link: a USB device answered the probe, waiting up to 3 s" $W/run.out && [ "$(cat $REG)" = disabled ] && [ "$(cat $RS)" = device ]'
n=$(vbus_on)
sleep 2
check "auto link: no probe while that device stays" '[ "$(vbus_on)" = $n ]'
# 5.7: the game leaves its link menu (lume-run takes the flag away), the game goes on: no probes
rm -f "$AF"
until_cs 300 '[ "$(grep -c "auto link: stopped probing (no game waits for a link)" "$EV")" = 2 ]'
check "auto link: the flag gone with the game still open stops the probes" 'alive $GAME && [ "$(grep -c "auto link: stopped probing (no game waits for a link)" "$EV")" = 2 ]'
n=$(vbus_on)
sleep 1.5
check "auto link: no probe while the game is out of its link menu" '[ "$(vbus_on)" = $n ]'
kill $GAME
rm -rf "$W/usbbus/1-1"
# TERM with a probe going: the port a device again
sleep 1000 & GAME=$!
echo $GAME > "$AF"
until_cs 300 '[ "$(cat $RS)" = host ]'
kill -TERM $RUN; wait $RUN
check "auto link: TERM during a probe leaves the device role and VBUS off" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
### lume-link 5.11: with no game that links by itself the R36S still looks, less often, so an
### invitation from the GA36 (which cannot power the cable) finds it
kill $GAME 2>/dev/null
rm -f "$AF" "$EV" "$L"; rm -rf "$W/net/usb1" "$W/usbbus/1-1"
echo "not attached" > "$W/udc/ff300000.usb/state"
n=$(vbus_on)
PROBE_IDLE_EVERY=2 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
sleep 5
check "standby link: no game: probes at the slower period" '[ $(($(vbus_on) - n)) -ge 1 ] && [ $(($(vbus_on) - n)) -le 3 ]'
check "standby link: told once, never in the events" '[ "$(grep -c "standby link: the port is free" $W/run.out)" = 1 ] && ! grep -q "auto link" "$EV"'
peer lume &
until_cs 800 '[ -s "$L" ] && grep -q "another console on usb1" $W/run.out'
check "standby link: another console found: lume-link the centre" 'grep -q "start center" "$L" && alive $(linkpid usb1)'
# a game that links by itself comes and goes: the link stays, the same process
p=$(linkpid usb1)
sleep 1000 & GAME=$!
echo $GAME > "$AF"
sleep 1.5
kill $GAME
rm -f "$AF"
sleep 1.5
check "standby link: the link stays when such a game closes" 'alive $p && [ "$(linkpid usb1)" = "$p" ] && [ "$(cat $RS)" = host ] && [ "$(cat $REG)" = enabled ]'
kill -TERM $RUN; wait $RUN
check "standby link: TERM leaves the device role and VBUS off" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
rm -rf "$W/net/usb1" "$W/usbbus/1-1"
# a PC on the cable: never a probe
echo configured > "$W/udc/ff300000.usb/state"
n=$(vbus_on)
PROBE_IDLE_EVERY=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
sleep 3
check "standby link: a PC on the cable: VBUS never on" '[ "$(vbus_on)" = $n ] && [ "$(cat $REG)" = disabled ]'
kill -TERM $RUN; wait $RUN
# something that is not a console answers: left alone after one whole wait
echo "not attached" > "$W/udc/ff300000.usb/state"
PROBE_IDLE_EVERY=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
peer other &
until_cs 900 'grep -q "auto link: the device on the cable is not a Lume console" $W/run.out'
n=$(vbus_on)
sleep 3
check "standby link: a device that is not a console is left alone" 'grep -q "is not a Lume console" $W/run.out && [ "$(vbus_on)" = $n ] && [ "$(cat $REG)" = disabled ]'
kill -TERM $RUN; wait $RUN
rm -rf "$W/usbbus/1-1"
# the next tests have the game of the flag open
sleep 1000 & GAME=$!
echo $GAME > "$AF"
# the kernel after soft_connect with nobody on the cable: the UDC says "not attached"
nobody() {
	while [ "$(cat "$W/udc/ff300000.usb/soft_connect")" != disconnect ]; do sleep 0.02; done
	echo "not attached" > "$W/udc/ff300000.usb/state"
}
# the R36S PHY has no VBUS sensing: after the PC's cable comes out the UDC stays "configured"
# (seen on the device, 2026-12-21); the PMIC's VBUS going away lets the gadget go, and the UDC then
# frees the port
: > "$W/udc/ff300000.usb/soft_connect"
mkdir -p "$W/pw2/rk817-charger"
echo USB > "$W/pw2/rk817-charger/type"
echo 1 > "$W/pw2/rk817-charger/online"
echo configured > "$W/udc/ff300000.usb/state"
rm -f "$EV"
n=$(vbus_on)
POWER_CLASS="$W/pw2" PORT_FREE_AFTER=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
sleep 2
check "auto link: UDC configured and VBUS from the PC: no probe" '[ "$(vbus_on)" = $n ] && [ "$(cat $REG)" = disabled ]'
nobody &
echo 0 > "$W/power/../pw2/rk817-charger/online"
until_cs 500 'grep -q "auto link: probing for another console" "$EV" 2>/dev/null && [ "$(vbus_on)" -gt $n ]'
check "auto link: the PC cable out (UDC still configured, no VBUS for 1 s): probing" 'grep -q "auto link: probing for another console" "$EV" && [ "$(vbus_on)" -gt $n ]'
kill -TERM $RUN; wait $RUN
check "auto link: TERM after that leaves the device role and VBUS off" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'

### lume-link 5.12: the cable out with the UDC still "configured" (seen on the R36S, 2026-12-26):
### the gadget lets go once, a search from the menu then powers the cable; VBUS back: again.
U="$W/udc/ff300000.usb"
echo 1 > "$W/pw2/rk817-charger/online"
echo configured > "$U/state"; : > "$U/soft_connect"
echo 1 > "$W/net/usb0/carrier"
rm -f "$EV" "$AF" "$SF"
HOST_BACK_WAIT=4 PROBE_IDLE_EVERY=0 POWER_CLASS="$W/pw2" PORT_FREE_AFTER=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
sleep 2
check "stale UDC: a PC on the cable is left alone" '[ ! -s "$U/soft_connect" ]'
nobody &
echo 0 > "$W/pw2/rk817-charger/online"
echo $GAME > "$SF"
until_cs 500 'grep -q "let go of the old" "$EV"'
check "stale UDC: no power for 1 s: the old connection let go, said" 'grep -q " usb OK device: let go of the old connection (no power on the cable for 1 s)$" "$EV"'
check "stale UDC: the search asked meanwhile waits" '[ -e "$SF" ] && ! grep -q "link search" "$EV"'
sleep 2
check "stale UDC: once, not every round" '[ "$(grep -c "let go of the old" "$EV")" = 1 ]'
until_cs 700 '[ "$(cat $RS)" = host ]'
check "stale UDC: then the search powers the cable" '[ ! -e "$SF" ] && grep -q "link search: asked from the game menu, console-host on" "$EV" && ! grep -q "the member looks for the centre again" "$EV"'
kill -TERM $RUN; wait $RUN
: > "$U/soft_connect"
echo 1 > "$W/pw2/rk817-charger/online"
echo configured > "$U/state"
rm -f "$EV"
PROBE_IDLE_EVERY=0 POWER_CLASS="$W/pw2" PORT_FREE_AFTER=30 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
echo 0 > "$W/pw2/rk817-charger/online"
sleep 3
echo 1 > "$W/pw2/rk817-charger/online"
until_cs 500 '[ "$(cat "$U/soft_connect")" = connect ]'
check "stale UDC: the power back: connects to the PC again" 'grep -q "let go of the old connection (the power of the cable went and came back)$" "$EV"'
kill -TERM $RUN; wait $RUN

### second-card, seen on the R36S on 2026-12-30: the charger lost its power with the PC on the data
### cable. The PMIC read no VBUS, the PC was there all along and enumerated the gadget again 1 to 2 s
### after each release; the service released it about 30 times, with probes as the host in between.
# the kernel and the other end of the cable: soft_connect lets go and connects, and the PC (while $W/pc.on
# is there) configures the gadget 1 s later; every release is counted in $W/releases
: > "$U/soft_connect"; rm -f "$W/pc.on" "$W/releases"
pcd() {
	local c
	while :; do
		read -r c 2>/dev/null < "$U/soft_connect" || c=""
		if [ "$c" = disconnect ]; then
			echo "not attached" > "$U/state"
			while [ "$c" != connect ]; do sleep 0.02; read -r c 2>/dev/null < "$U/soft_connect"; done
			: > "$U/soft_connect"
			echo x >> "$W/releases"
			sleep 1
			[ -e "$W/pc.on" ] && echo configured > "$U/state"
		fi
		sleep 0.02
	done
}
releases() { if [ -e "$W/releases" ]; then wc -l < "$W/releases"; else echo 0; fi; }
pcd & PCD=$!
export HOST_BACK_WAIT=3
echo 1 > "$W/net/usb0/carrier"
echo $GAME > "$AF"   # a game that links by itself: the probes at their fastest
echo 1 > "$W/pw2/rk817-charger/online"
echo configured > "$U/state"; touch "$W/pc.on"
rm -f "$EV" "$SF"
n=$(vbus_on)
POWER_CLASS="$W/pw2" PORT_FREE_AFTER=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
sleep 1
echo 0 > "$W/pw2/rk817-charger/online"
sleep 12
check "live cable: the charger out with a PC on the cable: let go once, not in a loop (saw $(releases))" '[ "$(releases)" = 1 ]'
check "live cable: this console never powers the cable against the PC (saw $(($(vbus_on) - n)) times)" '[ "$(vbus_on)" = $n ] && [ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
echo 1 > "$W/pw2/rk817-charger/online"
sleep 4
check "live cable: the charger back: at most one more release, then still (saw $(releases))" '[ "$(releases)" -le 2 ] && [ "$(cat "$U/state")" = configured ] && [ "$(vbus_on)" = $n ]'
# a search asked right as the charger goes, the PC still there: one release answers both
rm -f "$W/releases"
echo 0 > "$W/pw2/rk817-charger/online"
echo $GAME > "$SF"
until_cs 900 '[ ! -e "$SF" ]'
sleep 3
check "live cable: a search while the charger goes: one release for both (saw $(releases))" '[ "$(releases)" = 1 ] && [ "$(vbus_on)" = $n ] && grep -q "the member looks for the centre again" "$EV"'
echo 1 > "$W/pw2/rk817-charger/online"
sleep 4
# the charger goes again, and this time the PC goes too,the UDC stuck in "configured"
rm -f "$W/pc.on" "$W/releases"
echo 0 > "$W/pw2/rk817-charger/online"
until_cs 500 '[ "$(releases)" = 1 ]'
t0=$(now_cs)
sleep 2
check "live cable: no probe while a PC would still be coming back" '[ "$(vbus_on)" = $n ]'
until_cs 800 '[ "$(vbus_on)" -gt $n ]'
dt=$(($(now_cs) - t0))
check "live cable: the cable really out: the probes start after the wait (took ${dt} cs)" '[ "$(vbus_on)" -gt $n ] && [ $dt -ge 250 ]'
peer lume &
until_cs 800 'grep -q "another console on usb1" $W/run.out'
check "live cable: then the other console is found and the link comes up" 'grep -q "another console on usb1" $W/run.out'
kill -TERM $RUN; wait $RUN
rm -rf "$W/net/usb1" "$W/usbbus/1-1" "$W/releases"

# on the battery from the start, a PC enumerates: alive, never let go by itself, never powered
echo configured > "$U/state"; touch "$W/pc.on"
rm -f "$EV"
n=$(vbus_on)
POWER_CLASS="$W/pw2" PORT_FREE_AFTER=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
sleep 6
check "live cable: a PC with no charger is left alone (saw $(releases) releases)" '[ "$(releases)" = 0 ] && [ "$(vbus_on)" = $n ]'
# the search of the menu asks: one release tells whether the PC is there; it is: the member looks
echo $GAME > "$SF"
until_cs 900 '[ ! -e "$SF" ]'
sleep 3
check "live cable: a search with the PC there: one release, the member looks, no power on the cable" '[ "$(releases)" = 1 ] && [ "$(vbus_on)" = $n ] && grep -q "the member looks for the centre again" "$EV"'
# the PC gone with nothing to tell: the search finds it out and powers the cable after the wait
rm -f "$W/pc.on" "$W/releases" "$AF"
echo $GAME > "$SF"
until_cs 300 '[ "$(releases)" = 1 ]'
sleep 1.5
check "live cable: a search after the PC left waits before it powers the cable" '[ -e "$SF" ] && [ "$(vbus_on)" = $n ]'
until_cs 800 '[ "$(vbus_on)" -gt $n ]'
check "live cable: then the search powers the cable" 'grep -q "link search: asked from the game menu, console-host on" "$EV" && [ "$(vbus_on)" -gt $n ] && [ ! -e "$SF" ]'
kill -TERM $RUN; wait $RUN
# the service starts with a PC that has not enumerated yet
echo "not attached" > "$U/state"
echo $GAME > "$AF"
n=$(vbus_on)
POWER_CLASS="$W/pw2" $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
sleep 1.5
check "live cable: no probe right after the service started" '[ "$(vbus_on)" = $n ]'
kill -TERM $RUN; wait $RUN
kill $PCD
export HOST_BACK_WAIT=0
rm -f "$W/pc.on" "$W/releases"
rm -f "$U/soft_connect" "$SF"
echo "not attached" > "$U/state"
echo 0 > "$W/net/usb0/carrier"
echo $GAME > "$AF"

### lume-link 5.6: two R36S on one C-C cable. The first to probe powers the cable and is the
### centre; the other one reads VBUS on the PMIC, never writes the host role, and is a device.
PW="$W/pw2/rk817-charger/online"
# the random part of the period: every gap between two probes within PROBE_EVERY +- PROBE_JITTER
# (1 +- 0.5 s here, plus the rounds of the loop), and not all the same
vbusts() {
	local c p=""
	while :; do
		read -r c < "$REG"
		[ "$c" = "$p" ] || echo "$(now_cs) $c" >> "$W/vbusts.log"
		p=$c
		sleep 0.01
	done
}
echo 0 > "$PW"
echo "not attached" > "$W/udc/ff300000.usb/state"
rm -f "$EV" "$W/vbusts.log"
vbusts & VT=$!
POWER_CLASS="$W/pw2" POLL=0.1 POLL_IDLE=0.1 PROBE_WAIT=0.2 PROBE_JITTER=0.5 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
sleep 9
kill -TERM $RUN; wait $RUN
kill $VT
gaps=$(awk '$2 == "enabled" { if (off) print $1 - off; on = 1 } $2 == "disabled" && on { off = $1 }' "$W/vbusts.log" | tr '\n' ' ')
ng=0 lo=100000 hi=0
for g in $gaps; do ng=$((ng + 1)); [ $g -lt $lo ] && lo=$g; [ $g -gt $hi ] && hi=$g; done
check "two R36S: the gap between probes is 1 s +- 0.5 s at random (gaps in cs: $gaps)" '[ $ng -ge 4 ] && [ $lo -ge 40 ] && [ $hi -le 200 ] && [ $((hi - lo)) -ge 15 ]'
# the other R36S starts powering the cable while this one gets ready for a probe (the read of
# VBUS right before the role is written): the probe is refused quietly, never the host role,
# the probing stops and the gadget comes up as a device for the other R36S (its centre)
cat > "$W/bin/ip-peer" <<EOF
#!/bin/sh
echo "ip \$*" >> "$LOG"
if [ "\$*" = "addr flush dev usb0" ] && [ -e "$W/peer.arm" ]; then
	rm -f "$W/peer.arm"
	echo 1 > "$PW"
fi
EOF
chmod +x "$W/bin/ip-peer"
echo configured > "$W/udc/ff300000.usb/state"
rm -f "$EV" "$L" "$W/peer.arm"; : > "$LOG"
n=$(vbus_on)
IP="$W/bin/ip-peer" POWER_CLASS="$W/pw2" PORT_FREE_AFTER=1 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
: > "$W/peer.arm"
echo "not attached" > "$W/udc/ff300000.usb/state"
until_cs 500 'grep -q "auto link: stopped probing" "$EV"'
echo configured > "$W/udc/ff300000.usb/state"
check "two R36S: VBUS read 1 right before the role is written refuses the probe" '[ ! -e "$W/peer.arm" ] && [ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ] && [ -z "$(chs)" ]'
check "two R36S: that refusal is quiet (no log line, no event)" '! grep -q "console-host: refused" $W/run.out && ! grep -q "usb FAIL console-host" "$EV"'
check "two R36S: the other R36S powering the cable stops the probing" 'grep -q " usb OK auto link: stopped probing (a PC or another console powers the cable (UDC not attached, VBUS rk817-charger:1))$" "$EV"'
until_cs 300 '[ "$(grep -c " usb OK network: up on usb0" "$EV")" = 2 ]'
check "two R36S: this console is a device for the other one (gadget network up again, lume-link member)" '[ "$(grep -c " usb OK network: up on usb0" "$EV")" = 2 ] && [ "$(grep -c "^start member" "$L")" = 2 ]'
sleep 2
check "two R36S: never the host role nor VBUS while the other one powers the cable" '[ "$(vbus_on)" = $n ] && [ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
kill -TERM $RUN; wait $RUN
# both switched to host at the same moment (both read no VBUS): where the PMIC does not see the
# own VBUS (learned on the first probe), VBUS 1 while waiting is the other R36S and this one
# leaves the host role at once, long before the end of its probe
echo 0 > "$PW"
echo "not attached" > "$W/udc/ff300000.usb/state"
rm -f "$EV"
POWER_CLASS="$W/pw2" PORT_FREE_AFTER=1 PROBE_WAIT=3 VBUS_SETTLE=0.3 $GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 800 'grep -q " usb OK console-host: own VBUS not seen by the PMIC (rk817-charger:0)" "$EV" 2>/dev/null'
check "two R36S: a probe with VBUS on and the PMIC at 0 learns that the own VBUS is not seen" 'grep -q " usb OK console-host: own VBUS not seen by the PMIC (rk817-charger:0), another console.s VBUS is told apart$" "$EV"'
until_cs 800 '[ "$(cat $RS)" = host ] && [ "$(cat $REG)" = enabled ]'
t0=$(now_cs)
echo 1 > "$PW"
until_cs 300 '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
dt=$(($(now_cs) - t0))
sleep 0.1
n=$(vbus_on)
check "two R36S: the other R36S powering too: this one leaves the host role within a round (took ${dt} cs)" '[ $dt -le 80 ]'
# a probe's own steps stay out of the state (quiet); the event says why it left
check "two R36S: leaving the host role for the other R36S is said and logged" '[ -z "$(chs)" ] && grep -q " usb OK console-host: another console powers the cable (rk817-charger:1), this one stays a device$" "$EV"'
until_cs 300 'grep -q "auto link: stopped probing (a PC or another console powers the cable" "$EV"'
sleep 2
check "two R36S: no probe while the other one powers the cable" '[ "$(vbus_on)" = $n ] && [ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
echo 0 > "$PW"
until_cs 500 '[ "$(grep -c "auto link: probing for another console" "$EV")" = 2 ]'
check "two R36S: the other one gone (no VBUS for 1 s): probing again" '[ "$(grep -c "auto link: probing for another console" "$EV")" = 2 ]'
kill -TERM $RUN; wait $RUN
check "two R36S: TERM leaves the device role and VBUS off" '[ "$(cat $RS)" = device ] && [ "$(cat $REG)" = disabled ]'
echo "not attached" > "$W/udc/ff300000.usb/state"
kill $VW $GAME
# the GA36: no role switch
kill $VBUSD
rm -rf "$W/role/"*
sleep 1000 & GAME=$!
echo $GAME > "$AF"
$GADGET_SH run > "$W/run.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/wake" ]'
sleep 1
check "auto link: the GA36 never probes (it cannot give VBUS)" '! grep -q "auto link" $W/run.out'
# lume-link 5.4 on the GA36: no role switch and nothing powers the cable: it only says so
rm -f "$EV"
echo $GAME > "$SF"
until_cs 300 '[ ! -e "$SF" ]'
sleep 0.3
check "link search (GA36): no cable network and no role switch: said, never a refused console-host" 'grep -q " usb OK link search: asked from the game menu, no cable network and no role switch (the other console powers the cable)$" "$EV" && ! grep -q "console-host" "$EV"'
# the other console powers the cable: the gadget network is up and lume-link the member gave up
touch "$W/link.giveup"; rm -f "$L"
echo configured > "$W/udc/ff300000.usb/state"
until_cs 500 'grep -q "^gave up" "$L" 2>/dev/null'
sleep 0.5
check "link search (GA36): the member that gave up is not started again by itself" '[ "$(grep -c "^start member" "$L")" = 1 ]'
rm -f "$W/link.giveup"
echo $GAME > "$SF"
until_cs 300 '[ "$(grep -c "^start member" "$L")" = 2 ]'
check "link search (GA36): asked from the menu, the member looks for the centre again" '[ "$(grep -c "^start member" "$L")" = 2 ] && grep -q " usb OK link search: asked from the game menu, the member looks for the centre again$" "$EV" && [ ! -e "$SF" ]'
echo "not attached" > "$W/udc/ff300000.usb/state"
kill -TERM $RUN; wait $RUN
kill $GAME
rm -f "$AF"
unset LUME_LINK REGULATOR_CLASS MODPROBE CONSOLE_HOST_WAIT LINK_AUTO PROBE_IDLE_EVERY PROBE_EVERY PROBE_WAIT PROBE_POLL PROBE_JITTER USB_DEVICES LINK_SEARCH
rm -rf "$W/udc/"*; mkdir -p "$W/udc/musb-hdrc.2.auto"

# processes: none per round with everything still (cable in, network up, VBUS read). PIDs are
# handed out one after the other inside the container's own PID namespace, so the PID of a
# probe before and after 10 rounds counts every process started in between.
if [ -f /run/.containerenv ] || [ -f /.dockerenv ]; then
	printf '#!/bin/sh\nsleep 0.3\ntouch "$FFS_DIR/ep0" "$FFS_DIR/ep1" "$FFS_DIR/ep2" "$FFS_DIR/ep3"\nexec sleep 100000\n' > "$W/bin/umtprd-quiet"
	printf '#!/bin/sh\nexec sleep 100000\n' > "$W/bin/serve-quiet"
	chmod +x "$W/bin/umtprd-quiet" "$W/bin/serve-quiet"
	echo configured > "$W/udc/musb-hdrc.2.auto/state"
	for set in "no settings file" "usb_ssh = true" "usb_ssh = false"; do
		case $set in usb_ssh*) echo "$set" > "$S" ;; esac
		rm -f "$EV"; : > "$LOG"
		UMTPRD="$W/bin/umtprd-quiet" UDHCPD="$W/bin/serve-quiet" DROPBEAR="$W/bin/serve-quiet" \
			POWER_CLASS="$W/power" $GADGET_SH run > "$W/run.out" 2>&1 &
		RUN=$!
		until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
		sleep 1.5   # past the fast rounds after the change
		: & p0=$!
		sleep 2.2   # 10 rounds of POLL_IDLE=0.2
		: & p1=$!
		n=$((p1 - p0 - 2))   # minus the sleep and the second probe
		check "processes: none started by 10 still rounds, $set (saw $n)" '[ $n = 0 ]'
		kill -TERM $RUN; wait $RUN
	done
	# the R36S (a role switch) with no game that links by itself: the probe of lume-link 5.5
	# costs no process either
	mkdir -p "$W/role/ff300000.usb-role-switch"
	echo device > "$W/role/ff300000.usb-role-switch/role"
	rm -f "$EV"; : > "$LOG"
	LINK_AUTO="$W/no-game" UMTPRD="$W/bin/umtprd-quiet" UDHCPD="$W/bin/serve-quiet" DROPBEAR="$W/bin/serve-quiet" \
		POWER_CLASS="$W/power" $GADGET_SH run > "$W/run.out" 2>&1 &
	RUN=$!
	until_cs 300 'grep -q " usb OK network: up on usb0" "$EV" 2>/dev/null'
	sleep 1.5
	: & p0=$!
	sleep 2.2
	: & p1=$!
	n=$((p1 - p0 - 2))
	check "processes: none started by 10 still rounds with a role switch and no game that links (saw $n)" '[ $n = 0 ]'
	kill -TERM $RUN; wait $RUN
	rm -rf "$W/role/"*
else
	echo "SKIP processes: needs the PID namespace of the builder container"
fi

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
