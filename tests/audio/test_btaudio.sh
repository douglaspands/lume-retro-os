#!/bin/sh
# launcher-adjustments 7.2: the default ALSA output follows a Bluetooth headset of bluez-alsa
# (btaudio). Runs in busybox (builder container) with a fake bluealsactl (bluez-alsa 5.0:
# list-pcms prints a file, monitor first says the service is running, as 5.0 does, then plays
# an event file and takes a snapshot of the state before each event) and a fake amixer that
# logs its arguments.
set -u
cd "$(dirname "$0")/../.."
BTAUDIO="busybox sh aports/lume-audio/files/usr/libexec/lume/btaudio"
command -v busybox >/dev/null 2>&1 || BTAUDIO="sh aports/lume-audio/files/usr/libexec/lume/btaudio"
# the scratch folder goes under $1 when given (a host run keeps it inside the repository)
W=$(mktemp -d "${1:-/tmp}/btaudio.XXXXXX")
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

cat > "$W/amixer" <<'EOF'
#!/bin/sh
echo "$*" >> "$FAKE_LOG"
exit 0
EOF
# monitor: before each event, wait for the service to settle and copy the state (snap-<n>
# is the state after the first n-1 events); the end of the file is bluealsad going away
cat > "$W/bluealsactl" <<'EOF'
#!/bin/sh
snap() {
	mkdir -p "$FAKE_SNAP/$1"
	for f in output output-wired bluetooth asound-route.conf; do
		[ -f "$AUDIO_DIR/$f" ] && cp "$AUDIO_DIR/$f" "$FAKE_SNAP/$1/$f"
	done
	[ -f "$FAKE_LOG" ] && cp "$FAKE_LOG" "$FAKE_SNAP/$1/amixer.log"
	return 0
}
case "$1" in
list-pcms) cat "$FAKE_PCMS" 2>/dev/null ;;
monitor)
	echo "ServiceRunning org.bluealsa"
	n=0
	while IFS= read -r line; do
		sleep 1
		n=$((n + 1))
		snap "$n"
		echo "$line"
	done < "$FAKE_EVENTS"
	sleep 1
	snap end
	;;
esac
exit 0
EOF
chmod +x "$W/amixer" "$W/bluealsactl"
export AMIXER="$W/amixer" BLUEALSACTL="$W/bluealsactl" FAKE_LOG="$W/amixer.log"
export FAKE_PCMS="$W/pcms" FAKE_EVENTS="$W/events" FAKE_SNAP="$W/snap"
export AUDIO_DIR="$W/run/audio" LEVEL_DIR="$W/card/audio" KMSG="$W/kmsg"
HS=/org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink
HS2=/org/bluealsa/hci0/dev_11_22_33_44_55_66/a2dpsrc/sink
S="$W/snap"
reset() { rm -rf "$AUDIO_DIR" "$S" "$FAKE_LOG" "$LEVEL_DIR"; : > "$FAKE_PCMS"; : > "$W/kmsg"; }

### a headset connects, then drops, while the service runs (speaker as the wired output)
reset
mkdir -p "$AUDIO_DIR"
echo speaker > "$AUDIO_DIR/output"
printf 'PCMAdded %s\nPCMAdded /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/source\nPCMRemoved %s\n' "$HS" "$HS" > "$FAKE_EVENTS"
out=$($BTAUDIO)
rc=$?
check "start: the route file exists and routes nothing (comments only)" \
	'[ -f "$S/1/asound-route.conf" ] && ! grep -qv "^#" "$S/1/asound-route.conf"'
check "start: the active output is still the speaker" '[ "$(cat "$S/1/output")" = speaker ]'
check "connect: the default device is the headset through plug and bluealsa" \
	'grep -qx "pcm.!default {" "$S/2/asound-route.conf" && grep -qx "	type plug" "$S/2/asound-route.conf" &&
	 grep -qx "		type bluealsa" "$S/2/asound-route.conf" &&
	 grep -qx "		device \"AA:BB:CC:DD:EE:FF\"" "$S/2/asound-route.conf" &&
	 grep -qx "		profile \"a2dp\"" "$S/2/asound-route.conf"'
check "connect: the active output is bluetooth (the volume keys move the headset)" '[ "$(cat "$S/2/output")" = bluetooth ]'
check "connect: the headset is recorded with its PCM" '[ "$(cat "$S/2/bluetooth")" = "AA:BB:CC:DD:EE:FF $HS" ]'
check "connect: the wired output (speaker) is kept for the way back" '[ "$(cat "$S/2/output-wired")" = speaker ]'
check "connect: no level file, 70% (-10 dB) on the headset control in dB" \
	'grep -qxF -e "-D bluealsa:DEV=AA:BB:CC:DD:EE:FF -q -- sset A2DP -10.00dB" "$S/2/amixer.log"'
check "connect: no control of the board is touched" '[ "$(grep -c "" "$S/2/amixer.log")" = 1 ]'
check "a PCM that is not an A2DP sink of a headset changes nothing" \
	'[ "$(cat "$S/3/output")" = bluetooth ] && cmp -s "$S/2/asound-route.conf" "$S/3/asound-route.conf"'
check "drop: the default device is the board's own again" '! grep -qv "^#" "$S/end/asound-route.conf"'
check "drop: the active output is the wired one (speaker)" '[ "$(cat "$S/end/output")" = speaker ]'
check "drop: no headset recorded" '[ ! -e "$S/end/bluetooth" ]'
# (a regular file stands for /dev/kmsg: each message replaces the one before)
check "logs: connect and drop in English, in the kernel log too" \
	'printf "%s\n" "$out" | grep -qx "btaudio: headset AA:BB:CC:DD:EE:FF connected, default output bluetooth" &&
	 printf "%s\n" "$out" | grep -qx "btaudio: headset level 70%, volume control -10.00dB" &&
	 printf "%s\n" "$out" | grep -qx "btaudio: headset disconnected, default output speaker" &&
	 grep -qx "lume-btaudio: bluealsactl monitor ended, stopping" "$W/kmsg"'
check "bluealsad gone: the service ends with 1 (supervise-daemon restarts it)" '[ "$rc" = 1 ]'
check "no temporary file left" '[ -z "$(ls -A "$AUDIO_DIR" | grep "^\.")" ]'

### headphones were the wired output (R36S): the way back is the headphones; the saved
### headset level is applied on connect
reset
mkdir -p "$AUDIO_DIR" "$LEVEL_DIR"
echo headphones > "$AUDIO_DIR/output"
echo headphones > "$AUDIO_DIR/output-wired"
echo 72 > "$LEVEL_DIR/level-bluetooth"
printf 'PCMAdded %s\nPCMRemoved %s\n' "$HS" "$HS" > "$FAKE_EVENTS"
$BTAUDIO >/dev/null
check "level: 72% is -9.2 dB on the default curve" \
	'grep -qxF -e "-D bluealsa:DEV=AA:BB:CC:DD:EE:FF -q -- sset A2DP -9.20dB" "$S/2/amixer.log"'
check "drop: back to the headphones the jack service found" '[ "$(cat "$S/end/output")" = headphones ]'

### a headset already connected when the service starts (bluealsad was up first)
reset
echo "$HS" > "$FAKE_PCMS"
: > "$FAKE_EVENTS"
$BTAUDIO >/dev/null
check "start: a connected headset is the output at once" \
	'[ "$(cat "$S/end/output")" = bluetooth ] && grep -q "AA:BB:CC:DD:EE:FF" "$S/end/asound-route.conf"'
check "end of the monitor: back to the speaker" \
	'[ "$(cat "$AUDIO_DIR/output")" = speaker ] && ! grep -qv "^#" "$AUDIO_DIR/asound-route.conf"'

### one headset at a time: a second one replaces the first; only the removal of the current
### one goes back to the wired output
reset
printf 'PCMAdded %s\nPCMAdded %s\nPCMRemoved %s\nPCMRemoved %s\n' "$HS" "$HS2" "$HS" "$HS2" > "$FAKE_EVENTS"
$BTAUDIO >/dev/null
check "second headset: it becomes the output" 'grep -q "11:22:33:44:55:66" "$S/3/asound-route.conf"'
check "the first one leaving changes nothing" \
	'[ "$(cat "$S/4/output")" = bluetooth ] && grep -q "11:22:33:44:55:66" "$S/4/asound-route.conf"'
check "the current one leaving: back to the speaker" '[ "$(cat "$S/end/output")" = speaker ]'

### a stale headset of a former run is undone at start (the service restarted)
reset
mkdir -p "$AUDIO_DIR"
echo bluetooth > "$AUDIO_DIR/output"
echo speaker > "$AUDIO_DIR/output-wired"
echo "AA:BB:CC:DD:EE:FF $HS" > "$AUDIO_DIR/bluetooth"
: > "$FAKE_EVENTS"
$BTAUDIO >/dev/null
check "restart: a headset that is gone is no longer the output" \
	'[ "$(cat "$S/end/output")" = speaker ] && [ ! -e "$S/end/bluetooth" ]'

### "btaudio volume": the level of the user scale on the headset control
reset
mkdir -p "$AUDIO_DIR"
echo "AA:BB:CC:DD:EE:FF $HS" > "$AUDIO_DIR/bluetooth"
for pv in "100 0.00dB" "95 -1.50dB" "50 -18.00dB" "5 -39.00dB" "3 -39.00dB" "0 0" "250 0.00dB"; do
	pct=${pv% *} want=${pv#* }
	: > "$FAKE_LOG"
	$BTAUDIO volume "$pct" >/dev/null
	check "volume $pct%: $want" 'grep -qxF -e "-D bluealsa:DEV=AA:BB:CC:DD:EE:FF -q -- sset A2DP $want" "$FAKE_LOG"'
done
rm "$AUDIO_DIR/bluetooth"
: > "$FAKE_LOG"
$BTAUDIO volume 50 >/dev/null
rc=$?
check "volume without a headset: error, no amixer call" '[ "$rc" = 1 ] && [ ! -s "$FAKE_LOG" ]'
$BTAUDIO volume abc >/dev/null 2>&1
check "volume: a word that is not a number is refused" '[ "$?" = 2 ]'

### "btaudio stop" (the init script's stop_post): back to the wired output
reset
mkdir -p "$AUDIO_DIR"
echo bluetooth > "$AUDIO_DIR/output"
echo headphones > "$AUDIO_DIR/output-wired"
echo "AA:BB:CC:DD:EE:FF $HS" > "$AUDIO_DIR/bluetooth"
$BTAUDIO stop >/dev/null
check "stop: the wired output and a route of nothing" \
	'[ "$(cat "$AUDIO_DIR/output")" = headphones ] && [ ! -e "$AUDIO_DIR/bluetooth" ] && ! grep -qv "^#" "$AUDIO_DIR/asound-route.conf"'

### on demand only: no runlevel has it (boot speed); the init needs bluealsa, the OpenRC
### service of bluez-alsa-openrc 5.0 (Alpine 3.25), which runs /usr/bin/bluealsad
check "service: in no runlevel (started with Bluetooth, 7.3)" '! grep -q "lume-btaudio" rootfs/configure.sh'
check "service: needs bluealsa and puts the wired output back when stopped" \
	'grep -qx "	need bluealsa" aports/lume-audio/files/etc/init.d/lume-btaudio &&
	 grep -q "btaudio stop" aports/lume-audio/files/etc/init.d/lume-btaudio'
check "bluez-alsa 5.0 names: bluealsactl by default, for list-pcms and monitor" \
	'grep -qxF "BLUEALSACTL=\${BLUEALSACTL:-bluealsactl}" aports/lume-audio/files/usr/libexec/lume/btaudio &&
	 grep -qF "\"\$BLUEALSACTL\" list-pcms" aports/lume-audio/files/usr/libexec/lume/btaudio &&
	 grep -qF "\"\$BLUEALSACTL\" monitor" aports/lume-audio/files/usr/libexec/lume/btaudio'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
