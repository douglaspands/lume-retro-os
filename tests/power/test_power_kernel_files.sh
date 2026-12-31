#!/bin/sh
# emulator-code-tuning 7.17: the kernel files lume-power reads, with the shell of the console. busybox's
# `read` asks for a byte at a time, and a number of /proc/sys ends after the first read: on the R36S
# (2026-12-31) 1024 was kept as 1, to be written back after the game. Neither a plain file nor bash shows
# it, so this runs in busybox (builder container) on a real file, only read here.
set -u
cd "$(dirname "$0")/../.."
SERVICE=aports/lume-power/files/usr/bin/lume-power
REAL=/proc/sys/kernel/pid_max
FAILS=0
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; else echo "FAIL $1: $2, expected $3"; FAILS=$((FAILS + 1)); fi; }

WHOLE=$(cat "$REAL")
[ "${#WHOLE}" -gt 1 ] || { echo "FAIL $REAL has one digit: it shows nothing"; exit 1; }
# only the functions of the service
eval "$(sed -n -e '/^pw_read() {/,/^}/p' -e '/^pw_write() {/,/^}/p' -e '/^sched_rt() {/,/^}/p' -e '/^sched_rt_back() {/,/^}/p' "$SERVICE")"
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
PP_SYS=$W/sys PW_PROC=$W/proc PW_TRACE=$W/trace
mkdir -p "$PW_PROC/sys/kernel"
F=$PW_PROC/sys/kernel/sched_util_clamp_min_rt_default
ln -s "$REAL" "$F"
: >"$PW_TRACE"
# the kernel's number is above 1024, which the service would replace: only the read is under test
SAVED=
sched_save() { SAVED="$*"; }
pw_event() { :; }

pw_read "$F"
check "the whole number is read" "$PW_V" "$WHOLE"
pw_write "$F" "$WHOLE"
check "the value already there is not written" "$(cat "$PW_TRACE")" ""
sched_rt "$WHOLE"
check "nothing to save when it is already the one asked for" "$SAVED" ""
# the write itself never reaches the kernel
pw_write() { :; }
sched_rt 0
check "a number no version of the key writes goes back to 1024" "$SAVED" "rt min 1024"
SAVED=
sched_rt_back() { PW_V=$1; }
sched_rt 0
check "the whole number is kept for the way back" "$SAVED" "rt min $WHOLE"
echo 1024 >"$W/plain"
pw_read "$W/plain"
check "a plain file" "$PW_V" 1024
pw_read "$W/none"
check "no file" "$PW_V" ""
[ "$FAILS" = 0 ]
