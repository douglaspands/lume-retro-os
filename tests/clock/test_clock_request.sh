#!/bin/sh
# launcher-adjustments 3.2, lume-integration 3.4: the launcher's manual time set request
# (clock-request) and the mark "set by a real source" of lume-clock. Runs in busybox (builder
# container). The system time and the RTC are variables, never the real clock: the handler is
# loaded as a library and its hooks replaced; the daemon run below only ever sees requests that
# are refused. The answer is the key result of the state (docs/SERVICOS.md, section 10); the same
# sample text is read by lume-core's clock.rs (clock::tests::the_state_the_shell_writes_is_read).
set -u
cd "$(dirname "$0")/../.."
REQ=aports/lume-core/files/usr/libexec/lume/clock-request
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/run/clock" "$W/logs" "$W/card/system"
echo 160 > "$W/logs/boot-n"
# CLOCK_PID=1: the pid the state names (a root process that always lives, as the service)
export LUME_RUN="$W/run" LOGS_RAM="$W/logs" CLOCK_LIBDIR="$PWD/aports/lume-core/files/usr/libexec/lume" \
	CLOCK_BIN="$PWD/aports/lume-core/files/usr/bin/lume-clock" CLOCK_REQ_DIR="$W/run/clock" \
	CLOCK_REQ_GROUP="$(id -gn)" CLOCK_PID=1 \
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
state() { cat "$W/run/clock/state" 2>/dev/null; }
answer() { sed -n 's/^result //p' "$W/run/clock/state" 2>/dev/null; }   # the key result of the state
# the launcher writes a line to the FIFO; the service splits it and calls the handler
request() { req_handle set "$1" "${2:-}"; }
reset() { rm -f "$CLOCK_FILE" "$MARK" "$W/logs/events.pending" "$W/run/clock/state"; SYS=$((BUILD + 50)); RTC_NOW=""; }

### a valid request sets the system, the RTC, the card and the mark
reset
T=$((BUILD + 86400))
request "$T"
check "valid: system time set" '[ "$SYS" = "$T" ]'
check "valid: RTC written" '[ "$RTC_NOW" = "$T" ]'
check "valid: saved on the card" '[ "$(cat "$CLOCK_FILE")" = "$T" ]'
check "valid: mark is \"manual <epoch>\"" '[ "$(cat "$MARK")" = "manual $T" ]'
check "valid: the answer names the request and says ok" '[ "$(answer)" = "$T ok" ]'
check "valid: the state is the frozen sample (contract version 1, the pid of the service)" '[ "$(state)" = "$(printf "version 1\nresult %s ok\npid 1" "$T")" ]'
check "valid: event set by manual" 'events | grep -q " 160 clock OK set by manual$"'
check "valid: nothing else in the folder" '[ "$(ls -A "$W/run/clock")" = state ]'

### manual is a real source: it can move the time backwards
reset; SYS=$((BUILD + 999999)); echo "$SYS" > "$CLOCK_FILE"
request "$((BUILD + 10))"
check "valid: backwards" '[ "$SYS" = $((BUILD + 10)) ] && [ "$(cat "$CLOCK_FILE")" = "$SYS" ]'

### the answer is to the last request, and says which: an earlier one is not this one's
request "$((BUILD + 20))"
check "answers: only the last request's, by its epoch" '[ "$(answer)" = "$((BUILD + 20)) ok" ] && [ "$(state | grep -c "^result")" = 1 ]'

### invalid requests: refused, logged, nothing set, no mark
refused() {  # <label> <word> <reason> <token> [<more>]
	reset
	R=$3 TOK=$4
	request "$2" "${5:-}"
	check "invalid ($1): system time untouched" '[ "$SYS" = $((BUILD + 50)) ] && [ -z "$RTC_NOW" ]'
	check "invalid ($1): no mark, card untouched" '[ ! -e "$MARK" ] && [ ! -e "$CLOCK_FILE" ]'
	check "invalid ($1): the answer names the request and says fail $R" '[ "$(answer)" = "$TOK fail $R" ]'
	check "invalid ($1): logged" 'events | grep -q " clock FAIL request refused: $R$"'
}
refused "text" 'abc' "not an epoch" -
refused "empty" '' "not an epoch" -
refused "negative" '-5' "not an epoch" -
refused "a second word" "$((BUILD + 1))" "not an epoch" "$((BUILD + 1))" 2
refused "long run of digits" '00000000000000001800000000' "out of range" -
refused "before the build" '12345' "before the build date" 12345
refused "past 2100" '4102444801' "out of range" 4102444801
refused "12 digits" '999999999999' "out of range" -
check "invalid: the state still is whole after a refusal" '[ "$(sed -n 1p "$W/run/clock/state")" = "version 1" ] && [ "$(sed -n "\$p" "$W/run/clock/state")" = "pid 1" ]'

# a time that cannot be set
reset; set_system() { return 1; }
request "$((BUILD + 400))"
check "set fails: answer and log" '[ "$(answer)" = "$((BUILD + 400)) fail could not set the time" ] && events | grep -q " clock FAIL request refused: could not set the time$"'
set_system() { SYS=$1; }

# other verbs: refused and logged, sanitized, nothing set, the state untouched
reset
req_handle reboot "" ""
req_handle 'a b;rm' "" ""
req_handle 'x$(id)' "" ""
check "unknown verb: logged" 'events | grep -q " clock FAIL refused request: reboot$" && events | grep -q " clock FAIL refused request: a?b?rm$"'
check "unknown verb: sanitized" 'events | grep -q " clock FAIL refused request: x??id?$"'
check "unknown verb: nothing set, no state written" '[ "$SYS" = $((BUILD + 50)) ] && [ ! -e "$W/run/clock/state" ]'
reset
req_handle "" "" ""
check "blank line: nothing happens" '[ ! -s "$W/logs/events.pending" ] && [ ! -e "$W/run/clock/state" ]'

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

### the service: folder, FIFO, stale state, and requests through the FIFO (refused ones: the time is
### never set); the read blocks in the kernel, so it runs in the background and is stopped at the end
rm -rf "$W/run/clock"
mkdir -p "$W/run/clock"
printf 'version 1\nresult 1 ok\npid 999999\n' > "$W/run/clock/state"
: > "$W/logs/events.pending"
unset CLOCK_PID LUME_CLOCK_REQ_LIB
busybox sh "$REQ" run > /dev/null 2>&1 &
svc=$!
n=0
while [ "$n" -lt 50 ] && [ ! -p "$W/run/clock/cmd" ]; do sleep 0.1; n=$((n + 1)); done
check "service: the request FIFO exists" '[ -p "$W/run/clock/cmd" ]'
check "service: the stale answer is gone, the state names the service" '[ "$(cat "$W/run/clock/state")" = "$(printf "version 1\npid %s" "$svc")" ]'
check "service: folder is readable by all, the FIFO is for the group only" '[ "$(stat -c %a "$W/run/clock")" = 755 ] && [ "$(stat -c %a "$W/run/clock/cmd")" = 620 ]'
printf 'set nope\n' > "$W/run/clock/cmd"
n=0
while [ "$n" -lt 50 ] && [ "$(sed -n 's/^result //p' "$W/run/clock/state")" != "- fail not an epoch" ]; do sleep 0.1; n=$((n + 1)); done
check "service: a line on the FIFO is served (refused)" '[ "$(sed -n "s/^result //p" "$W/run/clock/state")" = "- fail not an epoch" ]'
printf 'bogus 1\n' > "$W/run/clock/cmd"
n=0
while [ "$n" -lt 50 ] && ! grep -q " clock FAIL refused request: bogus$" "$W/logs/events.pending" 2>/dev/null; do sleep 0.1; n=$((n + 1)); done
check "service: another verb is refused" 'grep -q " clock FAIL refused request: bogus$" "$W/logs/events.pending"'
check "service: the process sleeps in the read (no loop)" '[ "$(sed -n "s/^State:[[:space:]]*\(.\).*/\1/p" /proc/$svc/status)" = S ]'
kill "$svc" 2>/dev/null
wait "$svc" 2>/dev/null

### wiring
S=aports/lume-core/files/etc/init.d/lume-clock
check "service: runs the request daemon after the restore" 'grep -q "command=/usr/libexec/lume/clock-request" $S && grep -q "lume-clock restore" $S'
check "service: after the frontend, not in the boot path" 'grep -q "after frontend" $S'
check "clock-request: executable script" '[ -x "$REQ" ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
