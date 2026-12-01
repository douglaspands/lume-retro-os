#!/bin/sh
# launcher-adjustments 3.2: the launcher's manual time set request (clock-request) and the mark
# "set by a real source" of lume-clock. Runs in busybox (builder container). The system time
# and the RTC are variables, never the real clock: the handler is loaded as a library and its
# hooks replaced; the daemon run below only ever sees requests that are refused.
set -u
cd "$(dirname "$0")/../.."
REQ=aports/lume-core/files/usr/libexec/lume/clock-request
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/run/clock" "$W/logs" "$W/card/system"
echo 160 > "$W/logs/boot-n"
ME=$(id -un)
export LUME_RUN="$W/run" LOGS_RAM="$W/logs" CLOCK_LIBDIR="$PWD/aports/lume-core/files/usr/libexec/lume" \
	CLOCK_BIN="$PWD/aports/lume-core/files/usr/bin/lume-clock" CLOCK_REQ_DIR="$W/run/clock" \
	CLOCK_REQ_WORK="$W/run/clock-work" CLOCK_REQ_USER="$ME" CLOCK_REQ_GROUP="$(id -gn)" \
	CLOCK_FILE="$W/card/system/clock" VERSION_FILE="$W/VERSION" RTC_EPOCH_FILE="$W/rtc"
printf 'date: 2026-11-09T21:42:33\n' > "$VERSION_FILE"
export LUME_CLOCK_REQ_LIB=1
. "$REQ"
MARK=$CLOCK_MARK_FILE

# Fakes: SYS is the system time, RTC_NOW the hardware clock.
SYS=0; RTC_NOW=""
now() { echo "$SYS"; }
set_system() { SYS=$1; }
rtc_write() { RTC_NOW=$SYS; }
BUILD=$(build_epoch)
check "the mark lives next to the saved clock" '[ "$MARK" = "$W/card/system/clock-set" ]'

events() { cat "$W/logs/events.pending" 2>/dev/null; }
status() { cat "$W/run/clock/status" 2>/dev/null; }
# the launcher: a hidden temporary renamed to "set"; inotifyd then calls the handler with y
request() { printf '%b' "$1" >"$W/run/clock/.set.tmp"; mv "$W/run/clock/.set.tmp" "$W/run/clock/set"; req_handle y "$W/run/clock" set; }
reset() { rm -f "$CLOCK_FILE" "$MARK" "$W/logs/events.pending" "$W/run/clock/status"; SYS=$((BUILD + 50)); RTC_NOW=""; }

### a valid request sets the system, the RTC, the card and the mark
reset
T=$((BUILD + 86400))
request "$T\n"
check "valid: system time set" '[ "$SYS" = "$T" ]'
check "valid: RTC written" '[ "$RTC_NOW" = "$T" ]'
check "valid: saved on the card" '[ "$(cat "$CLOCK_FILE")" = "$T" ]'
check "valid: mark is \"manual <epoch>\"" '[ "$(cat "$MARK")" = "manual $T" ]'
check "valid: status ok with the epoch" '[ "$(status)" = "ok $T" ]'
check "valid: event set by manual" 'events | grep -q " 160 clock OK set by manual$"'
check "valid: request consumed, work folder empty" '[ ! -e "$W/run/clock/set" ] && [ -z "$(ls -A "$W/run/clock-work")" ]'

### manual is a real source: it can move the time backwards
reset; SYS=$((BUILD + 999999)); echo "$SYS" > "$CLOCK_FILE"
request "$((BUILD + 10))"
check "valid: backwards, without a newline" '[ "$SYS" = $((BUILD + 10)) ] && [ "$(cat "$CLOCK_FILE")" = "$SYS" ]'

### invalid requests: refused, logged, nothing set, no mark
refused() {  # <label> <content> <reason>
	reset
	R=$3
	request "$2"
	check "invalid ($1): system time untouched" '[ "$SYS" = $((BUILD + 50)) ] && [ -z "$RTC_NOW" ]'
	check "invalid ($1): no mark, card untouched" '[ ! -e "$MARK" ] && [ ! -e "$CLOCK_FILE" ]'
	check "invalid ($1): status fail $R" '[ "$(status)" = "fail $R" ]'
	check "invalid ($1): logged" 'events | grep -q " clock FAIL request refused: $R$"'
	check "invalid ($1): request removed" '[ ! -e "$W/run/clock/set" ] && [ -z "$(ls -A "$W/run/clock-work")" ]'
}
refused "text" 'abc\n' "not an epoch"
refused "empty" '' "not an epoch"
refused "negative" '-5\n' "not an epoch"
refused "spaces" ' 1800000000\n' "not an epoch"
refused "two lines" '1\n2\n' "more than one line"
refused "too large" '00000000000000001800000000\n' "too large"
refused "before the build" '12345\n' "before the build date"
refused "past 2100" '4102444801\n' "out of range"
refused "12 digits" '999999999999\n' "out of range"

# a symlink to a root file: moved away and refused, its target never read nor touched
reset; echo secret > "$W/target"
ln -s "$W/target" "$W/run/clock/set"
req_handle y "$W/run/clock" set
check "symlink: refused" '[ "$(status)" = "fail not a regular file" ] && [ "$(cat "$W/target")" = secret ] && [ ! -L "$W/run/clock/set" ]'
check "symlink: nothing set" '[ "$SYS" = $((BUILD + 50)) ] && [ ! -e "$MARK" ]'

# a folder named set
reset; mkdir "$W/run/clock/set"
req_handle w "$W/run/clock" set
check "folder: refused and removed" '[ "$(status)" = "fail not a regular file" ] && [ ! -e "$W/run/clock/set" ]'

# owned by another user (only as root: chown needs it)
if [ "$(id -u)" = 0 ]; then
	reset; echo "$((BUILD + 300))" > "$W/run/clock/set"; chown 12345 "$W/run/clock/set"
	req_handle w "$W/run/clock" set
	check "owner: a file of another user is refused" '[ "$(status)" = "fail not owned by $ME" ] && [ "$SYS" = $((BUILD + 50)) ]'
else
	echo "SKIP owner: needs root"
fi

# a time that cannot be set
reset; set_system() { return 1; }
request "$((BUILD + 400))\n"
check "set fails: status and log" '[ "$(status)" = "fail could not set the time" ] && events | grep -q " clock FAIL request refused: could not set the time$"'
set_system() { SYS=$1; }

# other names: deleted and logged, sanitized
reset
: > "$W/run/clock/reboot"; req_handle w "$W/run/clock" reboot
: > "$W/run/clock/a b;rm"; req_handle w "$W/run/clock" 'a b;rm'
check "unknown name: deleted" '[ ! -e "$W/run/clock/reboot" ] && [ ! -e "$W/run/clock/a b;rm" ]'
check "unknown name: logged" 'events | grep -q " clock FAIL refused request: reboot$" && events | grep -q " clock FAIL refused request: a?b?rm$"'
check "unknown name: nothing set" '[ "$SYS" = $((BUILD + 50)) ]'

# own files and temporaries are not requests; a repeated event finds nothing
reset; echo ok > "$W/run/clock/status"
req_handle y "$W/run/clock" status
req_handle w "$W/run/clock" .set.tmp
req_handle y "$W/run/clock" set
req_handle d "$W/run/clock" set
check "own files and a second event: nothing happens" '[ "$(status)" = ok ] && [ ! -s "$W/logs/events.pending" ]'

### the mark of the other real sources and of restore
reset; clock_set $((BUILD + 700)) pc
check "mark: set by pc" '[ "$(cat "$MARK")" = "pc $((BUILD + 700))" ]'
reset; have_ntpd() { return 0; }; run_ntpd() { SYS=$((BUILD + 800)); }
clock_ntp
check "mark: set by ntp" '[ "$(cat "$MARK")" = "ntp $((BUILD + 800))" ]'
clock_set $((BUILD + 900)) 'x y' 2>/dev/null; rc=$?
check "mark: a source that is not one lowercase word is refused" '[ $rc = 2 ] && [ "$(cat "$MARK")" = "ntp $((BUILD + 800))" ]'
# restore from the saved time keeps the mark; falling back to the build date removes it
SYS=0; echo $((BUILD + 5000)) > "$CLOCK_FILE"
clock_restore
check "mark: kept by a restore from the saved time" '[ -e "$MARK" ]'
rm -f "$CLOCK_FILE"; SYS=0; echo 100 > "$W/rtc"
clock_restore
check "mark: removed by a restore that falls back to the build date" '[ ! -e "$MARK" ] && [ "$SYS" = "$BUILD" ]'
reset; mkdir -p "$MARK"; clock_set $((BUILD + 1000)) pc
check "mark: not writable is logged, the time is still set" 'events | grep -q " clock FAIL set by pc: could not write the mark$" && [ "$SYS" = $((BUILD + 1000)) ]'
rm -rf "$MARK"

### the daemon: folder 0770, stale status gone, a pending (bad) request served; 1 s of inotifyd
rm -rf "$W/run/clock" "$W/run/clock-work"
mkdir -p "$W/run/clock"
echo "ok 1" > "$W/run/clock/status"
printf 'nope\n' > "$W/run/clock/set"
LUME_CLOCK_REQ_LIB= timeout 1 busybox sh "$REQ" run > /dev/null 2>&1
check "daemon: folder is 0770" '[ "$(stat -c %a "$W/run/clock")" = 770 ]'
check "daemon: the pending request was served (refused)" '[ "$(status)" = "fail not an epoch" ] && [ ! -e "$W/run/clock/set" ]'

### wiring
S=aports/lume-core/files/etc/init.d/lume-clock
check "service: runs the request daemon after the restore" 'grep -q "command=/usr/libexec/lume/clock-request" $S && grep -q "lume-clock restore" $S'
check "service: after the frontend, not in the boot path" 'grep -q "after frontend" $S'
check "clock-request: executable script" '[ -x "$REQ" ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
