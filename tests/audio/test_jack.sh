#!/bin/sh
# r36s-single-card, task 6.6: the RK817 playback mux follows the headphone jack. Runs in
# busybox (builder container) with a fake amixer whose jack state comes from a file and a
# regular file in place of the jack input device (each 24-byte record is one event).
set -u
cd "$(dirname "$0")/../.."
JACK="busybox sh aports/lume-audio/files/usr/libexec/lume/jack"
command -v busybox >/dev/null 2>&1 || JACK="sh aports/lume-audio/files/usr/libexec/lume/jack"
# the scratch folder goes under $1 when given (a host run keeps it inside the repository)
W=$(mktemp -d "${1:-/tmp}/jack.XXXXXX")
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

# the jack is a CARD control (iface=CARD): asked as a MIXER control, amixer finds nothing
# ("Cannot find the given element", R36S 2026-11-17)
cat > "$W/amixer" <<'EOF'
#!/bin/sh
case "$*" in
*cget*iface=CARD*) echo "  : values=$(cat "$FAKE_STATE")" ;;
*cget*) echo "amixer: Cannot find the given element from control sysdefault:0" >&2; exit 1 ;;
*) echo "$*" >> "$FAKE_LOG" ;;
esac
exit 0
EOF
chmod +x "$W/amixer"
export AMIXER="$W/amixer" FAKE_LOG="$W/amixer.log" FAKE_STATE="$W/state" BOARD_FILE="$W/board"
# the state of the audio service (docs/SERVICOS.md, section 4) and the parts jack and btaudio publish it
# from; the same sample texts are read by lume-core's audio.rs and by lume-input
export AUDIO_DIR="$W/run/audio" AUDIO_PARTS="$W/run/audio-work" STATE_LIB="$PWD/aports/lume-core/files/usr/libexec/lume/state.sh"
STATE="$AUDIO_DIR/state"
out_of() { sed -n 's/^output //p' "$STATE" 2>/dev/null; }
events() { dd if=/dev/zero bs=24 count="$1" 2>/dev/null; }   # $1 events

### R36S without headphones: the speaker, set once, however many events come
echo r36s > "$W/board"
echo off > "$W/state"
events 4 > "$W/evdev"
: > "$FAKE_LOG"
out=$(JACK_EVDEV="$W/evdev" $JACK)
check "speaker: the mux is set to SPK" 'grep -qxF -e "-c rk817int -q sset Playback Mux SPK" "$FAKE_LOG"'
check "speaker: no level file, the default 70% (raw 186, R36S speaker curve of task 13.4) is applied" 'grep -qxF -e "-c rk817int -q sset Master 186" "$FAKE_LOG"'
check "speaker: the speaker amplifier is switched on" 'grep -qxF -e "-c rk817int -q sset Internal Speakers on" "$FAKE_LOG"'
check "speaker: set only once (amplifier, mux and level, no more writes per event)" '[ "$(grep -c "" "$FAKE_LOG")" = 3 ]'
check "speaker: logged in English" 'printf "%s\n" "$out" | grep -qx "jack: headphones off, playback mux SPK, speaker amplifier on"'
check "speaker: the active output is written for lume-input (7.2), the state is the frozen sample" '[ "$(cat "$STATE")" = "$(printf "version 1\noutput speaker\nwired speaker")" ] && [ -z "$(ls -A "$AUDIO_DIR" | grep tmp)" ]'

### headphones plugged in: HP, with the level of that output (3.4 conversion)
echo on > "$W/state"
mkdir -p "$W/audio"
echo 100 > "$W/audio/level-headphones"
echo 50 > "$W/audio/level-speaker"
export LEVEL_DIR="$W/audio"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "headphones: the mux is set to HP" 'grep -qxF -e "-c rk817int -q sset Playback Mux HP" "$FAKE_LOG"'
check "headphones: the speaker amplifier is switched off (R36S J1: it played with headphones in)" 'grep -qxF -e "-c rk817int -q sset Internal Speakers off" "$FAKE_LOG"'
check "headphones: 100% is the headphones ref (raw 231, -9 dB, measured 2026-11-22 tasks 13.2, 13.4)" 'grep -qxF -e "-c rk817int -q sset Master 231" "$FAKE_LOG"'
check "headphones: the active output is written for lume-input (7.2), the state is the frozen sample" '[ "$(cat "$STATE")" = "$(printf "version 1\noutput headphones\nwired headphones")" ]'
echo off > "$W/state"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "speaker: 50% (-20 dB under the ref 215) is raw 161" 'grep -qxF -e "-c rk817int -q sset Master 161" "$FAKE_LOG"'
check "speaker: unplugged above 0% the amplifier comes on" 'grep -qxF -e "-c rk817int -q sset Internal Speakers on" "$FAKE_LOG"'
echo 0 > "$W/audio/level-speaker"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "speaker: 0% is the control minimum (mute)" 'grep -qxF -e "-c rk817int -q sset Master 0" "$FAKE_LOG"'
check "speaker: unplugged at 0% the amplifier stays off (no hiss, 2026-11-22)" 'grep -qxF -e "-c rk817int -q sset Internal Speakers off" "$FAKE_LOG" && ! grep -qxF -e "-c rk817int -q sset Internal Speakers on" "$FAKE_LOG"'
echo 5 > "$W/audio/level-speaker"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "speaker: 5% (-45 dB under the ref, -60 dB absolute) is raw 94" 'grep -qxF -e "-c rk817int -q sset Master 94" "$FAKE_LOG"'
echo 3 > "$W/audio/level-speaker"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "speaker: 1-4% hold the 5% gain" 'grep -qxF -e "-c rk817int -q sset Master 94" "$FAKE_LOG"'
echo 72 > "$W/audio/level-speaker"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "speaker: between two table points the curve is linear in dB (72% = -10.2 dB, raw 188)" 'grep -qxF -e "-c rk817int -q sset Master 188" "$FAKE_LOG"'
echo 250 > "$W/audio/level-speaker"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "speaker: a level above 100 is not valid, the default 70% (raw 186)" 'grep -qxF -e "-c rk817int -q sset Master 186" "$FAKE_LOG"'
echo on > "$W/state"
echo 5 > "$W/audio/level-headphones"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "headphones: 5% (-47 dB under the ref 231, -56 dB absolute) is raw 105, not the speaker's 94" 'grep -qxF -e "-c rk817int -q sset Master 105" "$FAKE_LOG"'
echo 70 > "$W/audio/level-headphones"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "headphones: 70% is raw 202 on the headphones curve (the speaker's is 186)" 'grep -qxF -e "-c rk817int -q sset Master 202" "$FAKE_LOG"'
echo 100 > "$W/audio/level-headphones"
echo 100 > "$W/audio/level-speaker"
echo off > "$W/state"
echo r36s > "$W/board"

### an event after the jack changed switches the mux again (a fake amixer that flips the
### state after the first read)
cat > "$W/amixer" <<'EOF'
#!/bin/sh
case "$*" in
*cget*)
	echo "  : values=$(cat "$FAKE_STATE")"
	echo off > "$FAKE_STATE"   # unplugged right after the first read
	;;
*) echo "$*" >> "$FAKE_LOG" ;;
esac
exit 0
EOF
echo on > "$W/state"
: > "$FAKE_LOG"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "change: HP then SPK on the next event, each with its amplifier state and level" '[ "$(cat "$FAKE_LOG" | tr "\n" "|")" = "-c rk817int -q sset Internal Speakers off|-c rk817int -q sset Playback Mux HP|-c rk817int -q sset Master 231|-c rk817int -q sset Internal Speakers on|-c rk817int -q sset Playback Mux SPK|-c rk817int -q sset Master 215|" ]'

### other boards: the service does nothing
for b in ga36 vm; do
	echo "$b" > "$W/board"
	: > "$FAKE_LOG"
	JACK_EVDEV="$W/evdev" $JACK >/dev/null
	rc=$?
	check "$b: exit 0 and no amixer call" '[ "$rc" = 0 ] && [ ! -s "$FAKE_LOG" ]'
done

### the jack input device is found by name in sysfs
echo r36s > "$W/board"
mkdir -p "$W/sys/event3/device" "$W/sys/event5/device"
echo "gpio-keys" > "$W/sys/event3/device/name"
echo "rk817_int Headphones" > "$W/sys/event5/device/name"
out=$(INPUT_SYSFS="$W/sys" $JACK 2>/dev/null)
check "sysfs: the jack device is found by name (event5)" \
	'printf "%s\n" "$out" | grep -qx "jack: watching /dev/input/event5"'
rm -r "$W/sys/event5"
out=$(INPUT_SYSFS="$W/sys" $JACK 2>/dev/null)
rc=$?
check "sysfs: no jack device is an error, named in the output" \
	'[ "$rc" = 1 ] && printf "%s\n" "$out" | grep -q "no input device named \"rk817_int Headphones\""'
### the service blocks on the device with no CPU (a fifo with a silent writer stands for the
### evdev; the real run is 60 s, here a few seconds of CPU time are measured)
mkfifo "$W/fifo"
sleep 8 > "$W/fifo" &
holder=$!
echo off > "$W/state"
JACK_EVDEV="$W/fifo" $JACK >/dev/null 2>&1 &
pid=$!
sleep 4
cpu() { awk '{print $14 + $15}' "/proc/$pid/stat" 2>/dev/null; }
check "alive: the service is still running after 4 s without events" 'kill -0 "$pid" 2>/dev/null'
c1=$(cpu)
sleep 3
c2=$(cpu)
check "alive: no busy loop (under 0.1 s of CPU in 3 s)" '[ -n "$c1" ] && [ $((c2 - c1)) -le 10 ]'
kill "$pid" 2>/dev/null
kill "$holder" 2>/dev/null
wait 2>/dev/null

### a short read or an empty device ends the service with an error (no spin)
: > "$W/empty"
JACK_EVDEV="$W/empty" $JACK >/dev/null 2>&1
check "empty device: the service stops with 1" '[ "$?" = 1 ]'
echo ga36 > "$W/board"
JACK_EVDEV="$W/fifo" $JACK >/dev/null 2>&1
check "ga36: mechanical switch, no detection: returns at once without reading the device" '[ "$?" = 0 ]'
echo r36s > "$W/board"

check "service: enabled only on the R36S" 'grep -q "r36s) add lume-jack default[;]" rootfs/configure.sh'

### a Bluetooth headset is the output (launcher-adjustments 7.2): the jack keeps the wired
### output in the key wired for btaudio's way back and leaves the active output "bluetooth"
cat > "$W/amixer" <<'EOF'
#!/bin/sh
case "$*" in
*cget*iface=CARD*) echo "  : values=$(cat "$FAKE_STATE")" ;;
*) echo "$*" >> "$FAKE_LOG" ;;
esac
exit 0
EOF
HS="AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink"
echo bluetooth > "$AUDIO_PARTS/output"
echo "$HS" > "$AUDIO_PARTS/bluetooth"
echo on > "$W/state"
events 1 > "$W/evdev"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "bluetooth: the active output stays bluetooth while the headset is the output" '[ "$(out_of)" = bluetooth ]'
check "bluetooth: the wired output (headphones) goes to the key wired, the state is the frozen sample" '[ "$(cat "$STATE")" = "$(printf "version 1\nbluetooth %s\noutput bluetooth\nwired headphones" "$HS")" ] && [ -z "$(ls -A "$AUDIO_PARTS" | grep tmp)" ]'
rm "$AUDIO_PARTS/bluetooth"
echo off > "$W/state"
JACK_EVDEV="$W/evdev" $JACK >/dev/null
check "no bluetooth: the active output and the wired one are the wired one again" '[ "$(cat "$STATE")" = "$(printf "version 1\noutput speaker\nwired speaker")" ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
