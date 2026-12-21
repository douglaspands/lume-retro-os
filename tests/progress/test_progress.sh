#!/bin/sh
# launcher-adjustments task 5.2: the shell publisher of the loading screens' progress
# (progress in lib.sh). Runs in busybox (builder container) with a fake clock (uptime_cs
# replaced). The format is the one of lume-core's progress.rs (format_is_frozen there).
set -u
cd "$(dirname "$0")/../.."
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

export LUME_RUN="$W/run" PROGRESS_DIR="$W/run/progress"
. aports/lume-core/files/usr/libexec/lume/lib.sh
# the fake clock
uptime_cs() { LUME_UP=$FAKE_UP; }
FAKE_UP=1234
NL='
'

### no folder: nothing written, nothing fails (no reader yet)
progress load steps 1 3 ld_l1
check "no folder: success and nothing created" '[ $? = 0 ] && [ ! -e "$PROGRESS_DIR" ]'

mkdir -p "$PROGRESS_DIR"

### a step: the frozen format, with the fake clock and our pid. The same text, with pid 345, is read
### by lume-core's progress.rs (progress::tests::the_text_the_shell_writes_is_read): v=1, key=value
### lines, the title and the step as translation keys. The tasks are the ones that have writers
### (lume-integration 3.4): the name of a task is only a file name to this function.
progress card2 steps 2 4 ld_c2 ld_tcard2
want="v=1${NL}state=run${NL}bar=steps${NL}step=2${NL}total=4${NL}text=ld_c2${NL}title=ld_tcard2${NL}t=1234${NL}pid=$$"
check "steps: the frozen format" '[ "$(cat "$PROGRESS_DIR/card2")" = "$want" ]'
check "steps: no temporary left" '[ "$(ls -A "$PROGRESS_DIR")" = card2 ]'

### bytes and a counted unit
FAKE_UP=1300
progress card2 bytes 1 3 ld_c1 ld_tcard2 270000000 540000000
check "bytes: done and total" 'grep -qx "bar=bytes" "$PROGRESS_DIR/card2" && grep -qx "bytes=270000000" "$PROGRESS_DIR/card2" && grep -qx "bytes_total=540000000" "$PROGRESS_DIR/card2" && grep -qx "t=1300" "$PROGRESS_DIR/card2"'
progress load steps 1 3 ld_l1
check "without a title: no title line" '! grep -q "^title=" "$PROGRESS_DIR/load"'
progress trim steps 2 3 unit:ld_part ld_ttrim
check "unit: unit= instead of text=" 'grep -qx "unit=ld_part" "$PROGRESS_DIR/trim" && ! grep -q "^text=" "$PROGRESS_DIR/trim"'
check "no bytes: lines left out" '! grep -q "^bytes" "$PROGRESS_DIR/trim"'

### the end: the last write again with the state; another task's end does nothing
FAKE_UP=1400
progress_end trim done
check "end: done keeps the step and moves the clock" '[ "$(sed -n "2p;4p" "$PROGRESS_DIR/trim" | tr "\n" " ")" = "state=done step=2 " ] && grep -qx "t=1400" "$PROGRESS_DIR/trim"'
progress trim steps 3 3 unit:ld_part ld_ttrim
progress_end card2 fail
check "end: the end of a task not current is ignored" 'grep -qx "state=run" "$PROGRESS_DIR/card2"'
progress_end trim fail
check "end: fail" 'grep -qx "state=fail" "$PROGRESS_DIR/trim"'

### clear
progress_clear trim
check "clear: the file is gone" '[ ! -e "$PROGRESS_DIR/trim" ]'
progress_clear trim
check "clear: twice is harmless" '[ $? = 0 ]'

### a planted temporary (a link to another file) is never written through
echo keep > "$W/target"
ln -s "$W/target" "$PROGRESS_DIR/.index.tmp.$$"
progress index steps 1 18 unit:ld_folder ld_tindex
check "planted link: the target is untouched" '[ "$(cat "$W/target")" = keep ]'
check "planted link: no file published, no failure" '[ ! -e "$PROGRESS_DIR/index" ]'
rm -f "$PROGRESS_DIR/.index.tmp.$$"
check "noclobber is off again after a write" 'case $- in *C*) false ;; *) true ;; esac'

### a folder that cannot be written: the caller goes on
chmod 555 "$PROGRESS_DIR"
if [ "$(id -u)" != 0 ]; then
	progress load steps 2 3 ld_l2
	check "read-only folder: success" '[ $? = 0 ]'
fi
chmod 755 "$PROGRESS_DIR"

### launcher-adjustments 16.7: the learned step times (power off and restart)
mkdir -p "$W/card"
STEP_TIMES="$W/card/step-times"
FAKE_UP=1000
progress power steps 1 3 ld_p1 off1
check "learning: nothing before progress_learn" '! grep -q "^expect=" "$PROGRESS_DIR/power"'
printf '# comment\npower reboot 1 80\npower reboot 2 garbage\nload retroarch/snes9x 1 231\nbad line\n' > "$STEP_TIMES"
progress_learn power reboot
progress power steps 1 3 ld_p1 reboot1
check "learning: expect= is the learned time" 'grep -qx "expect=80" "$PROGRESS_DIR/power" && [ "$(sed -n "/^expect=/{n;p}" "$PROGRESS_DIR/power")" = "t=1000" ]'
FAKE_UP=1150
progress power steps 2 3 ld_e2 reboot1
check "learning: nothing learned, no expect= (the screen takes the default)" '! grep -q "^expect=" "$PROGRESS_DIR/power"'
check "learning: no card write before the save" '[ "$(grep -c "^power reboot" "$STEP_TIMES")" = 2 ]'
FAKE_UP=1400
progress power steps 3 3 ld_p3 reboot1
progress_save power
check "learning: step 1 averaged (0.7 x 80 + 0.3 x 150)" 'grep -qx "power reboot 1 101" "$STEP_TIMES"'
check "learning: step 2 learned from its first measure" 'grep -qx "power reboot 2 250" "$STEP_TIMES"'
check "learning: step 3 is not measured (the card goes read-only in it)" '! grep -q "^power reboot 3 " "$STEP_TIMES"'
check "learning: other lines kept, garbage dropped, header written" 'grep -qx "load retroarch/snes9x 1 231" "$STEP_TIMES" && ! grep -q "garbage\|bad line" "$STEP_TIMES" && head -n 1 "$STEP_TIMES" | grep -q "^# Lume"'
check "learning: no temporary left on the card" '[ "$(ls -A "$W/card")" = step-times ]'
progress_save power
check "learning: a second save writes nothing" '[ "$(grep -c "^power reboot" "$STEP_TIMES")" = 2 ]'
FAKE_UP=2000
progress_learn power poweroff
progress power steps 1 3 ld_p1 off1
FAKE_UP=2000000
progress power steps 2 3 ld_e2 off1
progress_save power
check "learning: clamped to 60000 cs" 'grep -qx "power poweroff 1 60000" "$STEP_TIMES"'
STEP_TIMES="$W/nocard/step-times"
progress_learn power poweroff
progress power steps 1 3 ld_p1 off1
progress power steps 2 3 ld_e2 off1
progress_save power
check "learning: no card folder, no write and no failure" '[ $? = 0 ] && [ ! -e "$W/nocard" ]'

### the boot path stays as it was: no progress call in the initramfs nor in the boot services
check "initramfs: no progress call" '! grep -rq "progress" initramfs/init initramfs/lib'
check "boot services: no progress call" '! grep -q "progress" aports/lume-core/files/usr/libexec/lume/bootlog aports/lume-core/files/usr/libexec/lume/rc-tee aports/lume-core/files/usr/libexec/lume/logd'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
