#!/bin/busybox sh
# Tests of the boot splash glue (launcher-adjustments 11.2, D9): lib/splash.sh of the initramfs
# and rc-tee of lume-core, on a fake /dev. The splash program itself is tested in
# tests/unit/test_lume_splash.py. Runs in the builder container:
# busybox sh tests/initramfs/test_splash.sh
set -u
cd "$(dirname "$0")"
export TMPDIR=$(mktemp -d)
W=$TMPDIR
FAILS=0
ok()   { echo "PASS $1"; }
fail() { echo "FAIL $1"; FAILS=$((FAILS + 1)); }
check() { if eval "$2"; then ok "$1"; else fail "$1"; fi; }

# the initramfs log: the splash glue must not write a line of its own (same boot log)
log() { echo "lume: $*" >> "$W/kmsg.log"; }
# the kernel lines the fallback writes on the panel
dmesg() { echo "[    0.000000] Booting Linux"; }
. ../../initramfs/lib/splash.sh

SPLASH_CMDLINE=$W/cmdline
SPLASH_TTY=$W/tty1
SPLASH_BIN=$W/lume-splash
: > "$SPLASH_TTY"
printf '#!/bin/sh\necho started > %s/started\n' "$W" > "$SPLASH_BIN"
chmod +x "$SPLASH_BIN"
waitfile() { i=0; while [ ! -e "$1" ] && [ $i -lt 50 ]; do sleep 0.02; i=$((i + 1)); done; }

### 1. who writes on the panel
echo "root=PARTUUID=4c554d32-01 rootwait console=ttyS1,115200 loglevel=6 printk.devkmsg=on" > "$W/cmdline"
check "serial console only: the panel is not a kernel console" '! panel_is_console'
echo "root=PARTUUID=4c554d33-01 rootwait console=ttyS0,115200 console=tty1 video=640x480" > "$W/cmdline"
check "console=tty1 (the vm): the panel is a kernel console" 'panel_is_console'
echo "console=tty0" > "$W/cmdline"
check "console=tty0 too" 'panel_is_console'
echo "console=ttyS2,1500000 console=ttyAML0" > "$W/cmdline"
check "serial names that start with tty are not the panel" '! panel_is_console'
rm -f "$W/cmdline"
check "no command line: the splash runs (the consoles' kernels)" '! panel_is_console'

### 2. splash_start
echo "console=ttyS1,115200 loglevel=6" > "$W/cmdline"
splash_start
waitfile "$W/started"
check "serial console: the splash starts in the background" '[ -e "$W/started" ]'
check "... and nothing goes to the panel from the init" '[ ! -s "$SPLASH_TTY" ]'
rm -f "$W/started"
echo "console=ttyS0,115200 console=tty1" > "$W/cmdline"
splash_start
sleep 0.2
check "panel as console: no splash (the text boot of before)" '[ ! -e "$W/started" ] && [ ! -s "$SPLASH_TTY" ]'
echo "console=ttyS1,115200" > "$W/cmdline"
SPLASH_BIN=$W/missing splash_start
check "no splash program: the kernel lines so far on the panel" 'grep -q "Booting Linux" "$SPLASH_TTY"'
check "splash_start returns 0 every time" 'SPLASH_BIN=$W/missing splash_start'

### 3. splash_shell
: > "$SPLASH_TTY"
splash_shell
check "no tty1 device: no shell on the panel, nothing written" '[ ! -s "$SPLASH_TTY" ]'
check "busybox setsid has -c (the panel's emergency shell)" 'busybox setsid --help 2>&1 | grep -q -- "-c"'
check "the glue never writes the kernel log" '[ ! -e "$W/kmsg.log" ]'

### 4. rc-tee: OpenRC on tty1 and the serial, a failed service in the kernel log
RCTEE=../../aports/lume-core/files/usr/libexec/lume/rc-tee
D=$W/dev
mkdir -p "$D"
echo ttyS1 > "$W/serial-tty"
cat > "$W/openrc" <<'EOF'
#!/bin/sh
echo "   OpenRC 0.55.1 is starting up Linux 6.12.20 (armv7l) [$1]"
echo " * Starting lume-persist ... [ ok ]"
echo " * Starting lume-savesync ... [ !! ]"
echo " * ERROR: lume-savesync failed to start" >&2
echo " * Starting frontend ... [ ok ]"
EOF
chmod +x "$W/openrc"
mkdir -p "$W/boot"
echo ga36 > "$W/board"
export RC_BOOT=$W/boot RC_BOARD_FILE=$W/board
runtee() {
	: > "$D/tty1"; : > "$D/kmsg"; : > "$D/ttyS1"; : > "$W/stdout"
	RC_OPENRC=$W/openrc RC_DEV=$D RC_SERIAL_FILE=$1 sh "$RCTEE" sysinit > "$W/stdout"
}
# the quiet serial (fast-boot D4), the default: the failures only
runtee "$W/serial-tty"
cp "$D/tty1" "$W/tty1.quiet"; cp "$D/kmsg" "$W/kmsg.quiet"
check "quiet: only the failures on the serial" \
	'[ "$(tr "\n" "|" < "$D/ttyS1")" = " * Starting lume-savesync ... [ !! ]| * ERROR: lume-savesync failed to start|" ]'
check "quiet: every line on tty1" '[ "$(grep -c "" "$D/tty1")" = 5 ]'
echo vm > "$W/board"
runtee "$W/serial-tty"
check "the vm: every line on the serial" '[ "$(grep -c "" "$D/ttyS1")" = 5 ]'
rm "$W/board"
runtee "$W/serial-tty"
check "no board file: quiet, no message of its own" '[ "$(grep -c "" "$D/ttyS1")" = 2 ]'
echo ga36 > "$W/board"
: > "$W/boot/verbose"
runtee "$W/serial-tty"
check "verbose: tty1 and the kernel log as in the quiet mode" 'cmp -s "$D/tty1" "$W/tty1.quiet" && cmp -s "$D/kmsg" "$W/kmsg.quiet"'
check "verbose: every line on the serial, in order, plain" '[ "$(cat "$D/ttyS1")" = "$("$W/openrc" sysinit 2>&1)" ]'
check "the runlevel reaches openrc" 'grep -q "(armv7l) \[sysinit\]" "$D/ttyS1"'
check "tty1: every line" '[ "$(grep -c "" "$D/tty1")" = 5 ] && grep -q "Starting frontend" "$D/tty1"'
check "tty1: the failure highlighted white on red" 'grep -q "$(printf "\033")\[1;37;41m \* ERROR: lume-savesync failed to start$(printf "\033")\[K" "$D/tty1"'
check "kernel log: the failed service, level 3" '[ "$(cat "$D/kmsg")" = "<3>lume: ERROR: lume-savesync failed to start" ]'
# 16.8: the tty1 copy gets OpenRC's colors back (the pipe has none); the serial stays plain
E=$(printf "\033")
check "tty1: the bullet green and [ ok ] blue and green" 'grep -qF " ${E}[1;32m*${E}[0m Starting lume-persist ... ${E}[1;34m[ ${E}[1;32mok${E}[1;34m ]${E}[0m" "$D/tty1"'
check "tty1: [ !! ] blue and red" 'grep -qF "${E}[1;34m[ ${E}[1;31m!!${E}[1;34m ]${E}[0m" "$D/tty1"'
check "tty1: the OpenRC banner without colors" 'grep -qx "   OpenRC 0.55.1 is starting up Linux 6.12.20 (armv7l) \[sysinit\]" "$D/tty1"'
check "serial: no color codes" '! grep -q "$E" "$D/ttyS1"'
check "nothing on /dev/console with a serial" '[ ! -s "$W/stdout" ]'
sed -i '/ERROR/d; /!!/d' "$W/openrc"
runtee "$W/serial-tty"
check "no failure: only the services mark in the kernel log (fast-boot 1.1)" '[ "$(cat "$D/kmsg")" = "<5>lume: services starting (OpenRC)" ]'
: > "$D/kmsg"
RC_OPENRC=$W/openrc RC_DEV=$D RC_SERIAL_FILE=$W/serial-tty sh "$RCTEE" default
check "the services mark: only at the first runlevel" '[ ! -s "$D/kmsg" ]'
sed -i 's/^echo " \* Starting frontend/echo " * ERROR: lume-usb failed to start" >\&2\necho " * Starting frontend/' "$W/openrc"
runtee "$W/no-serial"
check "no serial: the output stays on /dev/console" '[ "$(grep -c "" "$W/stdout")" = 4 ] && [ ! -s "$D/tty1" ]'
check "no serial: a failure still reaches the kernel log" '[ "$(cat "$D/kmsg")" = "<3>lume: ERROR: lume-usb failed to start" ]'

### 5. the init
INIT=../../initramfs/init
line_of() { grep -n "$1" "$INIT" | head -n1 | cut -d: -f1; }
check "init: sources splash.sh" 'grep -qx "\. /lib/splash.sh" "$INIT"'
check "init: the splash after the battery guard, before the first step line" '[ "$(line_of "^splash_start$")" -gt "$(line_of "^battery_guard$")" ] && [ "$(line_of "^splash_start$")" -lt "$(line_of "log \"console: ")" ]'
check "init: one start" '[ "$(grep -c "^splash_start$" "$INIT")" = 1 ]'
check "init: the panel's shell before the serial one" '[ "$(line_of "	splash_shell$")" -lt "$(line_of "exec setsid cttyhack sh")" ] && [ "$(line_of "	splash_shell$")" -gt "$(line_of "opening emergency shell on console")" ]'
check "lib: no log line, no sleep, no wait" '! grep -v "^[[:space:]]*#" ../../initramfs/lib/splash.sh | grep -Eq "(^|[^_])log |sleep|wait|udevadm|settle"'

rm -rf "$W"
echo "splash: $FAILS failure(s)"
[ "$FAILS" -eq 0 ]
