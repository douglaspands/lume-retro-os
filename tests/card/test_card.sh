#!/bin/sh
# device-fixes task 5.3, lume-integration 3.4: lume-card request handler. Runs in busybox (builder
# container) with a fake fstrim and a fake mountpoint; the handler is called the way the service
# calls it for each line of the FIFO /run/lume/card/cmd, and the service itself runs at the end.
# The state is the contract's (docs/SERVICOS.md, section 19): the same sample text is read by
# lume-core's cardreq.rs (cardreq::tests::the_state_the_shell_writes_is_read).
set -u
cd "$(dirname "$0")/../.."
LIB="$PWD/aports/lume-core/files/usr/libexec/lume"
EV="busybox sh aports/lume-saves/files/usr/libexec/lume/card-event"
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/card" "$W/storage" "$W/logs"
cat > "$W/fstrim" <<'EOF'
#!/bin/sh
echo "$*" >> "$FAKE_LOG"
case "$FAKE_MODE" in
ok) echo "/storage: 1.2 GiB (1288490188 bytes) trimmed on /dev/mmcblk0p3" ;;
busybox) echo "/storage: 4096 bytes trimmed" ;;
fail) echo "fstrim: /storage: the discard operation is not supported" >&2; exit 1 ;;
slow) sleep 3; echo "/storage: 10 bytes trimmed" ;;
esac
EOF
printf '#!/bin/sh\nexit 0\n' > "$W/mountpoint"
printf '#!/bin/sh\nexit 1\n' > "$W/nomount"
chmod +x "$W/fstrim" "$W/mountpoint" "$W/nomount"
# CARD_PID=1: the pid the state names (a root process that always lives, as the service)
export CARD_LIBDIR="$LIB" CARD_DIR="$W/card" CARD_PARTS="$W/parts" CARD_PID=1 CARD_STORAGE="$W/storage" \
	CARD_TRIM_PID="$W/trim.pid" FSTRIM="$W/fstrim" MOUNTPOINT="$W/mountpoint" LOGS_RAM="$W/logs" \
	FAKE_LOG="$W/fstrim.log" FAKE_MODE=ok
echo 150 > "$W/logs/boot-n"
: > "$FAKE_LOG"
events() { cat "$W/logs/events.pending" 2>/dev/null; }
request() { $EV request "$@"; }   # the service calls it for each line of the FIFO
state() { cat "$W/card/state"; }
key() { sed -n "s/^$1 //p" "$W/card/state" | head -n 1; }   # the value of a key of the state
wait_trim() {  # until the key trim is not "running" (up to 10 s)
	n=0
	while [ "$n" -lt 100 ] && { [ -z "$(key trim)" ] || [ "$(key trim)" = running ]; }; do
		sleep 0.1; n=$((n + 1))
	done
}
reset_trim() { rm -f "$W/parts/trim"; $EV publish; }

### the state is the contract's from the start: version 1 and the pid of the service
$EV publish
check "state: version 1 and the pid, nothing else before a request" '[ "$(state)" = "$(printf "version 1\npid 1")" ]'

### trim, success: trim running then ok <bytes>, last-trim with the boot, event
request trim
wait_trim
check "trim: the state is the frozen sample" '[ "$(state)" = "$(printf "version 1\ntrim ok 1288490188\npid 1")" ]'
check "trim: fstrim -v on the storage" '[ "$(cat "$FAKE_LOG")" = "-v $W/storage" ]'
check "trim: last-trim holds the boot number" '[ "$(cat "$W/storage/system/card/last-trim")" = 150 ]'
check "trim: event OK with the size" 'events | grep -q " 150 card OK trim: 1288490188 bytes trimmed$"'
check "trim: nothing left in the folder but the state" '[ "$(ls -A "$W/card")" = state ]'
check "trim: no temporary left in the parts" '[ "$(ls -A "$W/parts")" = trim ]'

### busybox fstrim output
export FAKE_MODE=busybox
reset_trim
request trim
wait_trim
check "trim: busybox output parsed" '[ "$(key trim)" = "ok 4096" ]'

### the state says "running" while it works; a second request is dropped
reset_trim
: > "$FAKE_LOG"
export FAKE_MODE=slow
request trim
sleep 0.5
check "double: trim is running" '[ "$(key trim)" = running ]'
request trim
check "double: dropped event" 'events | grep -q " card FAIL trim: busy, request dropped$"'
wait_trim
check "double: fstrim ran once" '[ "$(grep -c "" "$FAKE_LOG")" = 1 ]'
check "double: the first one finished ok" '[ "$(key trim)" = "ok 10" ]'
sleep 0.2
export FAKE_MODE=ok
reset_trim
request trim
wait_trim
check "double: a new request runs after the first ended" '[ "$(key trim)" = "ok 1288490188" ]'

### trim, failure: fail <reason>, no new last-trim, FAIL event
echo 151 > "$W/logs/boot-n"
export FAKE_MODE=fail
reset_trim
request trim
wait_trim
check "fail: trim has the reason" '[ "$(key trim)" = "fail fstrim: /storage: the discard operation is not supported" ]'
check "fail: last-trim untouched" '[ "$(cat "$W/storage/system/card/last-trim")" = 150 ]'
check "fail: failure event" 'events | grep -q " 151 card FAIL trim: fstrim: /storage: the discard operation is not supported$"'

### launcher-adjustments 5.2: the trim publishes its progress (indeterminate) when the folder
### exists; done or fail at the end; nothing without the folder (the runs above)
check "progress: nothing without the folder" '[ ! -e "$W/progress" ]'
mkdir -p "$W/progress"
export PROGRESS_DIR="$W/progress" FAKE_MODE=slow
reset_trim
request trim
sleep 0.5
check "progress: running trim is indeterminate with the title" \
	'[ "$(sed -n "2,7p" "$W/progress/trim" | tr "\n" " ")" = "state=run bar=indet step=0 total=0 text=ld_wait title=ld_ttrim " ]'
wait_trim
check "progress: done at the end" 'grep -qx "state=done" "$W/progress/trim"'
export FAKE_MODE=fail
reset_trim
request trim
wait_trim
check "progress: fail when fstrim fails" 'grep -qx "state=fail" "$W/progress/trim"'
check "progress: no temporary left" '[ "$(ls -A "$W/progress")" = trim ]'
unset PROGRESS_DIR

### no games partition
reset_trim
export MOUNTPOINT="$W/nomount"
request trim
wait_trim
export MOUNTPOINT="$W/mountpoint"
check "no storage: fail trim" '[ "$(key trim)" = "fail no games partition" ]'

### the check at the next boot is no request of the service any more (lume-integration 3.4,
### decision 1c): the launcher writes the marker on the card itself, so a verb of that name is
### refused and writes nothing
echo 152 > "$W/logs/boot-n"
request check-next-boot
check "check: refused as any other verb" 'events | grep -q " card FAIL refused request: check-next-boot$"'
check "check: no marker written" '[ ! -e "$W/storage/system/card/check-next-boot" ]'

### plan-expand (launcher-adjustments 15.11): the answer of lume-exfatgrow without the sectors
mkdir -p "$W/block/disk/mmcblk0p2"
echo 1000000 > "$W/block/disk/size"; echo 2000 > "$W/block/disk/mmcblk0p2/start"; echo 598000 > "$W/block/disk/mmcblk0p2/size"
ln -s disk/mmcblk0p2 "$W/block/mmcblk0p2"
printf '/dev/mmcblk0p1 /boot vfat ro 0 0\n/dev/mmcblk0p2 %s exfat rw 0 0\n' "$W/storage" > "$W/mounts"
cat > "$W/exfatgrow" <<'EOF'
#!/bin/sh
echo "$*" > "$GROW_LOG"
[ -z "${GROW_FAILS:-}" ] || { echo "refused: bad boot checksum" >&2; exit 1; }
echo "part 3758096384 900000"
EOF
chmod +x "$W/exfatgrow"
export CARD_MOUNTS="$W/mounts" CARD_BLOCK="$W/block" CARD_DEV="$W/dev" EXFATGROW="$W/exfatgrow" GROW_LOG="$W/grow.log"
before=$(key trim)
request plan-expand
check "plan: the answer" '[ "$(key plan)" = "part 3758096384" ]'
check "plan: the partition in use and the free sectors" '[ "$(cat "$W/grow.log")" = "--plan --mounted $W/dev/mmcblk0p2 400000" ]'
check "plan: the other keys untouched, no temporary" '[ "$(key trim)" = "$before" ] && [ -z "$(ls -A "$W/card" | grep tmp)" ]'
GROW_FAILS=1 request plan-expand
check "plan: refused by the program" '[ "$(key plan)" = "fail refused: bad boot checksum" ]'
rm "$W/grow.log"; mkdir "$W/block/disk/mmcblk0p3"
request plan-expand
check "plan: a partition after ROMS: none, nothing run" '[ "$(key plan)" = "none 0" ] && [ ! -e "$W/grow.log" ]'
rmdir "$W/block/disk/mmcblk0p3"; echo 998000 > "$W/block/disk/mmcblk0p2/size"
request plan-expand
check "plan: ROMS up to the end: none, nothing run" '[ "$(key plan)" = "none 0" ] && [ ! -e "$W/grow.log" ]'
: > "$W/mounts"; request plan-expand
check "plan: no games partition" '[ "$(key plan)" = "fail no games partition" ]'

### unknown verb: refused and logged (name sanitized), nothing run, the state untouched
: > "$FAKE_LOG"
before=$(state)
request reboot
request 'a b;rm'
request 'x$(id)'
request trim now
check "unknown: logged as refused" 'events | grep -q " card FAIL refused request: reboot$"'
check "unknown: name sanitized" 'events | grep -q " card FAIL refused request: x??id?$"'
check "unknown: a verb with arguments is refused" 'events | grep -q " card FAIL refused request: trim with arguments$"'
check "unknown: fstrim not run, state untouched" '[ ! -s "$FAKE_LOG" ] && [ "$(state)" = "$before" ]'
request ''
check "blank line: nothing" '[ "$(state)" = "$before" ]'

### the message of a program never breaks the state: control characters and non-ASCII are cut
$EV publish
. "$LIB/state.sh"
state_part "$W/parts" trim "$(printf 'fail  one\ttwo \303\251 ')"
$EV publish
check "state: a value is printable ASCII without edge spaces" '[ "$(key trim)" = "fail  one?two ??" ]'

### state.sh: processes that set their own parts at the same time never leave an older state
P="$W/race-parts"
S="$W/race-state"
( n=0; while [ "$n" -lt 30 ]; do state_part "$P" a "a$n"; state_publish "$S" 1 "$P" 7; n=$((n + 1)); done ) &
( n=0; while [ "$n" -lt 30 ]; do state_part "$P" b "b$n"; state_publish "$S" 1 "$P" 7; n=$((n + 1)); done ) &
wait
check "state.sh: two writers, the last state has both last parts" '[ "$(cat "$S")" = "$(printf "version 1\na a29\nb b29\npid 7")" ]'
check "state.sh: no lock and no temporary left" '[ "$(ls -A "$P" | tr "\n" " ")" = "a b " ] && [ -z "$(ls -A "$W" | grep "tmp")" ]'

### the service: folder, FIFO, stale state, and a request through the FIFO; the read blocks in the
### kernel, so it runs in the background and is stopped at the end
rm -rf "$W/run" "$W/run-parts"
mkdir -p "$W/run/card"
printf 'version 1\ntrim running\npid 999999\n' > "$W/run/card/state"
echo 999999 > "$W/run/card-trim.pid"
mkdir -p "$W/run-parts"; echo running > "$W/run-parts/trim"
unset CARD_PID
export FAKE_MODE=ok
: > "$W/logs/events.pending"
LUME_RUN="$W/run" CARD_DIR="$W/run/card" CARD_PARTS="$W/run-parts" CARD_GROUP=root \
	CARD_HANDLER="$PWD/aports/lume-saves/files/usr/libexec/lume/card-event" \
	busybox sh aports/lume-saves/files/usr/libexec/lume/card > /dev/null 2>&1 &
svc=$!
n=0
while [ "$n" -lt 50 ] && [ ! -p "$W/run/card/cmd" ]; do sleep 0.1; n=$((n + 1)); done
check "service: the request FIFO exists" '[ -p "$W/run/card/cmd" ]'
check "service: the stale running trim is gone, the state names the service" \
	'[ "$(cat "$W/run/card/state")" = "$(printf "version 1\npid %s" "$svc")" ]'
check "service: stale trim pid file removed" '[ ! -e "$W/run/card-trim.pid" ]'
check "service: folder is readable by all, the FIFO is for the group only" '[ "$(stat -c %a "$W/run/card")" = 755 ] && [ "$(stat -c %a "$W/run/card/cmd")" = 620 ]'
check "service: the parts are root only" '[ "$(stat -c %a "$W/run-parts")" = 700 ]'
printf 'bogus\n' > "$W/run/card/cmd"
n=0
while [ "$n" -lt 50 ] && ! grep -q " card FAIL refused request: bogus$" "$W/logs/events.pending" 2>/dev/null; do sleep 0.1; n=$((n + 1)); done
check "service: a line on the FIFO reaches the handler" 'grep -q " card FAIL refused request: bogus$" "$W/logs/events.pending"'
printf 'trim\n' > "$W/run/card/cmd"
n=0
while [ "$n" -lt 50 ] && ! grep -q "^trim ok" "$W/run/card/state" 2>/dev/null; do sleep 0.1; n=$((n + 1)); done
check "service: a trim through the FIFO ends in the state" '[ "$(sed -n "s/^trim //p" "$W/run/card/state")" = "ok 1288490188" ]'
check "service: the process sleeps in the read (no loop)" '[ "$(sed -n "s/^State:[[:space:]]*\(.\).*/\1/p" /proc/$svc/status)" = S ]'
kill "$svc" 2>/dev/null
wait "$svc" 2>/dev/null

check "service: in the default runlevel" 'grep -q "^for s in .* lume-card" rootfs/configure.sh'
check "service: after the frontend" 'grep -q "after lume-persist frontend" aports/lume-saves/files/etc/init.d/lume-card'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
