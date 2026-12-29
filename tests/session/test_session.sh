#!/bin/sh
# lume-launcher task 6.1: the games cgroup handed to the game user (lume_cgroup in lib.sh)
# and the events buffer the launcher can append to (event in logs.sh). Runs in busybox
# (builder container, as root) on a fake cgroup tree: plain directories and files.
set -u
cd "$(dirname "$0")/../.."
W=$(mktemp -d)
chmod 755 "$W"   # like /run/lume: the game user walks through it
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

export CGROUP_ROOT="$W/cg" LOGS_RAM="$W/logs"
. aports/lume-core/files/usr/libexec/lume/lib.sh
. aports/lume-core/files/usr/libexec/lume/logs.sh
owner() { stat -c %U "$1"; }

### no cgroup v2 mounted: nothing is created and the session falls back
mkdir -p "$W/cg"
out=$(lume_cgroup nobody 2>"$W/err"); rc=$?
check "no cgroup v2: fails, prints nothing, creates nothing" '[ $rc = 1 ] && [ -z "$out" ] && [ ! -e "$W/cg/lume" ]'
check "no cgroup v2: the reason is on stderr" 'grep -q "^no cgroup v2 at $W/cg$" "$W/err"'

### cgroup v2: the kernel creates the interface files of a new cgroup; the fake does it here
: > "$W/cg/cgroup.controllers"
mkdir -p "$W/cg/lume/session"
: > "$W/cg/lume/cgroup.procs"; : > "$W/cg/lume/cgroup.subtree_control"
: > "$W/cg/lume/session/cgroup.procs"
out=$(lume_cgroup nobody); rc=$?
check "cgroup v2: prints the session leaf" '[ $rc = 0 ] && [ "$out" = "$W/cg/lume/session/cgroup.procs" ]'
check "cgroup v2: lume/ and its procs and subtree_control belong to the user" '[ "$(owner $W/cg/lume)" = nobody ] && [ "$(owner $W/cg/lume/cgroup.procs)" = nobody ] && [ "$(owner $W/cg/lume/cgroup.subtree_control)" = nobody ]'
check "cgroup v2: the session leaf belongs to the user" '[ "$(owner $W/cg/lume/session)" = nobody ] && [ "$(owner $W/cg/lume/session/cgroup.procs)" = nobody ]'
check "cgroup v2: the root stays root" '[ "$(owner $W/cg)" = root ]'
out=$(lume_cgroup nobody); rc=$?
check "cgroup v2: a second call (frontend restart) is harmless" '[ $rc = 0 ]'

### events buffer: created writable by the launcher user, kept writable by root
event frontend OK "started: lume"
check "events: created with mode 666" '[ "$(stat -c %a $LOGS_RAM/events.pending)" = 666 ]'
su -s /bin/sh -c "echo 'x 0 game OK snes retroarch snes9x start' >> $LOGS_RAM/events.pending" nobody
check "events: the game user appends" 'grep -q " game OK snes retroarch snes9x start$" $LOGS_RAM/events.pending'
event frontend OK "closed"
check "events: root still appends after it" '[ "$(wc -l < $LOGS_RAM/events.pending)" = 3 ]'
# a flush moves the buffer to the card: the game user must not lose the lines it writes
# right after (test-vm, 2026-11-14)
events_shared nobody
check "events: the RAM directory is sticky and writable by the group" '[ "$(stat -c %a $LOGS_RAM)" = 1775 ] && [ "$(stat -c %G $LOGS_RAM)" = nobody ]'
export LOGS_DIR="$W/card" LOGS_MOUNT=/
_drain "$LOGS_RAM/events.pending" "$LOGS_DIR/events.log"
su -s /bin/sh -c "echo 'x 0 game OK snes retroarch snes9x exit=0 end=normal secs=1' >> $LOGS_RAM/events.pending" nobody
check "events: the game user creates the buffer again after a flush" 'grep -q "end=normal secs=1$" $LOGS_RAM/events.pending'
rm -f "$LOGS_RAM/events.pending"
events_file
check "events: the flush leaves an empty buffer with mode 666" '[ "$(stat -c %a $LOGS_RAM/events.pending)" = 666 ] && [ ! -s $LOGS_RAM/events.pending ]'
rm -f "$LOGS_RAM/events.pending"
( umask 077; chmod() { :; }; events_file )
check "events: born with mode 666, before any chmod" '[ "$(stat -c %a $LOGS_RAM/events.pending)" = 666 ]'
check "logs_flush: recreates the buffer after the drain" 'grep -A1 "_drain \"\$LOGS_RAM/events.pending\"" aports/lume-core/files/usr/libexec/lume/logs.sh | grep -q events_file'
check "session: shares the events buffer with the game user" 'grep -q "events_shared game" aports/lume-core/files/usr/libexec/lume/session'

### the session uses both
S=aports/lume-core/files/usr/libexec/lume/session
check "session: delegates before the loop and moves the frontend subshell" 'grep -q "CG_PROCS=\$(lume_cgroup game 2>" $S && grep -q "echo 0 > \"\$CG_PROCS\"" $S'
check "session: the reason of a missing cgroup goes to the log" 'grep -q "no cgroup v2 for the games (\$(cat" $S'
check "rc.conf: cgroup v2 only" 'grep -q "rc_cgroup_mode=\"unified\"" rootfs/configure.sh'

### fast-boot D4: the session writes the kernel log only; the priority decides what the kernel
### copies to the serial (loglevel=5: 3 and 4 always, 5 in the verbose mode)
sed -n '/^kmsg() {/,/^}/p' $S > "$W/kmsg-fn.sh"
klevel() {
	(
		KMSG=$W/kline
		logger() { :; }
		. "$W/kmsg-fn.sh"
		: > "$KMSG"
		kmsg "$1"
		cat "$KMSG"
	)
}
check "session: a normal line is a notice" '[ "$(klevel "frontend started: lume")" = "<5>lume: frontend started: lume" ]'
check "session: an ERROR line is an error" '[ "$(klevel "ERROR: storage: x")" = "<3>lume: ERROR: storage: x" ]'
check "session: the frontend given up is an error" '[ "$(klevel "frontend stopped after 3 failures in 60s (x)")" = "<3>lume: frontend stopped after 3 failures in 60s (x)" ]'
check "session: a frontend that failed is a warning" 'klevel "frontend terminated with error (code 1): failure 1 of 3 in 60s" | grep -q "^<4>lume: "'
check "session: nothing by hand on the serial" '! grep -Eq "SERIAL|serial-tty|ttyS" $S'
(
	mkdir -p "$W/vb"
	BOOT_DIR=$W/vb BOARD_FILE=$W/vboard
	echo ga36 > "$BOARD_FILE"
	serial_verbose && exit 1
	: > "$BOOT_DIR/verbose"
	serial_verbose || exit 2
	rm "$BOOT_DIR/verbose"
	echo vm > "$BOARD_FILE"
	serial_verbose || exit 3
)
VRC=$?
check "serial_verbose: BOOT/verbose or the vm" '[ $VRC = 0 ]'

### device-fixes 5.2 (D2): the power off of the session leaves ROMS clean. The session is
### loaded with its functions only, with fake sync, mount, umount, mountpoint, poweroff,
### rc-service and persist that write each call to $CALLS
L=$W/libexec
mkdir -p "$L" "$W/bin" "$W/card"
ln -s "$PWD/aports/lume-core/files/usr/libexec/lume/lib.sh" "$L/lib.sh"
ln -s "$PWD/aports/lume-core/files/usr/libexec/lume/logs.sh" "$L/logs.sh"
printf '#!/bin/sh\necho "persist $*" >> "$CALLS"\n' > "$L/persist"
printf '#!/bin/sh\necho "rc-service $*" >> "$CALLS"\n' > "$W/bin/rc-service"
chmod +x "$L/persist" "$W/bin/rc-service"
export CALLS="$W/calls"
run_off() {  # $1: what fails ("", remount, both) or "unmounted" -> $CALLS, kernel log in $W/kmsg
	: > "$CALLS"; : > "$W/kmsg"
	rm -f "$LOGS_RAM"/*.pending "$LOGS_DIR"/events*.log
	(
		PATH="$W/bin:$PATH"
		SESSION_LIB=1
		SESSION_LIBDIR=$L
		STORAGE=$W/storage
		. aports/lume-core/files/usr/libexec/lume/session
		FAILING=$1
		kmsg() { echo "$*" >> "$W/kmsg"; }
		sync() { echo "sync $*" >> "$CALLS"; }
		mountpoint() { echo "mountpoint $*" >> "$CALLS"; [ "$FAILING" != unmounted ]; }
		mount() { echo "mount $*" >> "$CALLS"; [ -z "$FAILING" ]; }
		umount() { echo "umount $*" >> "$CALLS"; [ "$FAILING" != both ]; }
		poweroff() { echo "poweroff${*:+ $*}" >> "$CALLS"; }
		power_off
	)
}
calls() { tr '\n' '|' < "$CALLS"; }
run_off ""
check "power off: persist, sync of card 1, logd stopped, sync again, remount read-only, poweroff" \
	'[ "$(calls)" = "persist flush|sync -f $W/storage|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage|poweroff|" ]'
check "power off: the remount in the kernel log" 'grep -qx "storage: remounted read-only" "$W/kmsg"'
check "power off: the closing event reaches the buffer before logd stops" 'grep -q " frontend OK retroarch closed by user: shutting down" "$LOGS_RAM/events.pending"'
check "power off: no storage event when it worked" '! grep -q " shutdown " "$LOGS_RAM/events.pending"'
run_off remount
check "remount fails: unmounted instead, then poweroff" \
	'[ "$(calls)" = "persist flush|sync -f $W/storage|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage|umount $W/storage|poweroff|" ]'
check "remount fails: the unmount in the kernel log" 'grep -qx "storage: unmounted (remount read-only failed)" "$W/kmsg"'
run_off both
check "both fail: poweroff still called, last" '[ "$(tail -n 1 "$CALLS")" = poweroff ] && grep -qx "umount $W/storage" "$CALLS"'
check "both fail: ERROR in the kernel log" 'grep -qx "ERROR: storage: remount read-only and unmount failed; ROMS stays marked dirty" "$W/kmsg"'
check "both fail: the shutdown failure event written to the card" \
	'grep -q " shutdown FAIL storage: remount read-only and unmount failed; ROMS stays marked dirty and is checked at the next boot$" "$LOGS_DIR/events.log"'
### device-fixes 9.1 (D15): the clock is saved before the card goes read-only
printf '#!/bin/sh\necho "lume-clock $*" >> "$CALLS"\n' > "$W/bin/lume-clock"
chmod +x "$W/bin/lume-clock"
run_off ""
check "power off: lume-clock save comes before the remount read-only" \
	'[ "$(calls)" = "persist flush|lume-clock save|sync -f $W/storage|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage|poweroff|" ]'
rm -f "$W/bin/lume-clock"
run_off unmounted
check "no ROMS: nothing to release, poweroff" '[ "$(calls)" = "persist flush|sync -f $W/storage|mountpoint -q $W/storage|poweroff|" ]'
### second-card 2.2 (D11): a card 2 in use is released before card 1
printf '#!/bin/sh\necho "slot2 $*" >> "$CALLS"\n' > "$L/slot2"
chmod +x "$L/slot2"
run_off ""
check "power off: card 2 unmounted before card 1" \
	'[ "$(calls)" = "persist flush|sync -f $W/storage|mountpoint -q /storage2|slot2 stop|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage|poweroff|" ]'
run_off unmounted
check "power off: without a card 2 nothing runs for it" '[ "$(calls)" = "persist flush|sync -f $W/storage|mountpoint -q /storage2|mountpoint -q $W/storage|poweroff|" ]'
# a card 2 that takes long: the screen says it, then goes on
printf '#!/bin/sh\nsleep 1\ncp "%s/power" "%s/during"\n' "$W/progress2" "$W" > "$L/slot2"
mkdir -p "$W/progress2"
export PROGRESS_DIR="$W/progress2" C2_NOTICE=0.2
run_off ""
check "power off, a slow card 2: the screen says that it is being written" 'grep -qx "text=ld_p2" "$W/during" && grep -qx "bar=indet" "$W/during" && grep -qx "title=off1" "$W/during"'
check "power off, a slow card 2: the last step again, then done" 'grep -qx "text=ld_p3" "$W/progress2/power" && grep -qx "state=done" "$W/progress2/power" && grep -qx "bar=steps" "$W/progress2/power"'
check "power off, a slow card 2: in both logs" 'grep -q "^card 2 is still being written" "$W/kmsg" && grep -q " shutdown OK waiting for card 2 to be written$" "$LOGS_RAM/events.pending"'
export C2_NOTICE=30
T0=$(date +%s); run_off ""
check "power off, a quick card 2: no notice, and nobody waits for it" 'grep -qx "text=ld_p3" "$W/during" && ! grep -q "being written" "$W/kmsg" && [ $(($(date +%s) - T0)) -le 5 ]'
unset PROGRESS_DIR C2_NOTICE
# a card 2 that hangs (mounted or not): card 1 is left clean, and the end syncs nothing more
printf '#!/bin/sh\necho "slot2 $*" >> "$CALLS"\nexit 124\n' > "$L/slot2"
HUNG="persist flush|sync -f $W/storage|mountpoint -q /storage2|slot2 stop|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage"
run_off ""
check "power off, card 2 hangs: asked of the kernel with no sync, once card 1 is clean" '[ "$(calls)" = "$HUNG|poweroff -n -f|poweroff|" ]'
check "power off, card 2 hangs: said in the kernel log" 'grep -qx "card 2 does not answer: poweroff without waiting for it" "$W/kmsg"'
export LUME_RUN="$W/run"
mkdir -p "$LUME_RUN/card-slot2"; :> "$LUME_RUN/card-slot2/late"
run_off unmounted
check "power off, an umount of card 2 that did not return: slot2 is asked though it is not mounted" 'grep -qx "slot2 stop" "$CALLS" && grep -qx "poweroff -n -f" "$CALLS"'
unset LUME_RUN
# card 1 still being written: never cut. Its writers are ended first, and only then
HOLD=$W/storage; mkdir -p "$HOLD"
end_case() {  # <what a remount does to the mount table>: what end_direct did, in $CALLS
	: > "$CALLS"
	echo "/dev/a $HOLD exfat rw 0 0" > "$W/mounts"
	( exec 4> "$HOLD/save"; exec sleep 60 ) & HP=$!
	( sleep 60 ) & OP=$!
	sleep 0.2
	(
		. "$L/lib.sh"
		MOUNTS_FILE=$W/mounts
		sleep() { command sleep 0.1; }
		sync() { echo "sync $*" >> "$CALLS"; }
		eval "mount() { echo \"mount \$*\" >> \"$CALLS\"; $1; }"
		end_direct "$HOLD" echo ended >> "$CALLS"
		echo "code $?" >> "$CALLS"
	)
}
end_case 'kill -0 $HP 2>/dev/null || echo "/dev/a $HOLD exfat ro 0 0" > "$W/mounts"'
wait $HP 2>/dev/null
check "end_direct: who writes on card 1 is ended, then read-only, then the end" '[ "$(sed -n "\$p" "$CALLS")" = "code 0" ] && grep -qx ended "$CALLS" && grep -qx "mount -o remount,ro $HOLD" "$CALLS" && ! kill -0 $HP 2>/dev/null && kill -0 $OP'
kill $OP; wait $OP 2>/dev/null
end_case false
check "end_direct: card 1 that stays writable: the power is never cut" '! grep -qx ended "$CALLS" && [ "$(tail -n 1 "$CALLS")" = "code 1" ]'
kill $HP $OP 2>/dev/null; wait $HP $OP 2>/dev/null
rm "$W/mounts"
check "no sync of everything on the way to the end: session, persist, logd" '! grep -nE "(^|[;&[:space:]])sync *(;|$)" $S aports/lume-saves/files/usr/libexec/lume/persist aports/lume-core/files/usr/libexec/lume/logd'
rm -f "$L/slot2"
check "session: exit 0 of the frontend goes through power_off" \
	'grep -A 2 "if \[ \"\$rc\" -eq 0 \] || \[ -n \"\$closed_by\" \]; then" $S | grep -q "^		power_off$" && [ "$(grep -c "^[[:space:]]*poweroff$" $S)" = 1 ]'

### device-fixes 8.3 (D11): the power button held. lume-sleep sends SIGUSR1 to the session;
### the session ends the frontend (SIGTERM), waits until it is gone (a game still saving),
### then runs the same power_off as exit 0
cat >"$W/usr1.sh" <<EOF
PATH="$W/bin:\$PATH"
SESSION_LIB=1
SESSION_LIBDIR=$L
STORAGE=$W/storage
. $PWD/aports/lume-core/files/usr/libexec/lume/session
kmsg() { echo "\$*" >> "$W/kmsg"; }
sync() { echo "sync \$*" >> "\$CALLS"; }
mountpoint() { return 1; }
poweroff() { echo poweroff >> "\$CALLS"; }
# the frontend: on SIGTERM it takes a while to end (lume-run closing the game)
( trap 'sleep 0.4; echo "frontend ended" >> "\$CALLS"; exit 0' TERM; while :; do sleep 0.05; done ) &
child=\$!
( sleep 0.2; kill -USR1 \$\$ ) &
wait_frontend
[ -n "\$closed_by" ] && power_off
EOF
: > "$CALLS"; : > "$W/kmsg"
rm -f "$LOGS_RAM"/*.pending
busybox sh "$W/usr1.sh"
check "power button: the frontend ends before the power off, then persist, sync, poweroff" \
	'[ "$(calls)" = "frontend ended|persist flush|sync -f $W/storage|poweroff|" ]'
check "power button: the closing event names the power button" \
	'grep -q " frontend OK retroarch closed by the power button: shutting down" "$LOGS_RAM/events.pending" && grep -qx "frontend closed by the power button: saving and powering off" "$W/kmsg"'
check "session: SIGUSR1 trapped and checked between two runs of the frontend" \
	'grep -q "^trap .closed_by=\"the power button\"" $S && grep -B1 -A3 "if \[ -n \"\$closed_by\" \]; then" $S | grep -q "power_off"'

### device-fixes 9.12 (D19): what the session does with each exit code of the frontend
### (frontend_ended, the body of the loop): 0 powers off, 66 reboots after the same clean
### steps, any other code counts a failure. Fake poweroff and reboot in PATH.
printf '#!/bin/sh\necho poweroff >> "$CALLS"\n' > "$W/bin/poweroff"
printf '#!/bin/sh\necho reboot >> "$CALLS"\n' > "$W/bin/reboot"
printf '#!/bin/sh\necho "lume-clock $*" >> "$CALLS"\n' > "$W/bin/lume-clock"
chmod +x "$W/bin/poweroff" "$W/bin/reboot" "$W/bin/lume-clock"
run_end() {  # $1: exit code of the frontend, $2: closed_by -> $CALLS, kernel log in $W/kmsg
	: > "$CALLS"; : > "$W/kmsg"; : > "$W/frontend.log"
	rm -f "$LOGS_RAM"/*.pending
	(
		PATH="$W/bin:$PATH"
		SESSION_LIB=1
		SESSION_LIBDIR=$L
		STORAGE=$W/storage
		. aports/lume-core/files/usr/libexec/lume/session
		LOG=$W/frontend.log
		kmsg() { echo "$*" >> "$W/kmsg"; }
		sync() { echo "sync $*" >> "$CALLS"; }
		mountpoint() { echo "mountpoint $*" >> "$CALLS"; }
		mount() { echo "mount $*" >> "$CALLS"; }
		rc=$1
		closed_by=$2
		fail_times=""
		frontend_ended
		echo "returned n=$n" >> "$CALLS"
	)
}
CLEAN="persist flush|lume-clock save|sync -f $W/storage|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage"
run_end 0 ""
check "exit 0: the clean steps, then poweroff, and the session ends" '[ "$(calls)" = "$CLEAN|poweroff|" ]'
run_end 66 ""
check "exit 66: the same clean steps, then reboot, and the session ends" '[ "$(calls)" = "$CLEAN|reboot|" ]'
check "exit 66: rebooting in the kernel log and in the events" \
	'grep -qx "frontend closed by user: saving and rebooting" "$W/kmsg" && grep -q " frontend OK retroarch closed by user: rebooting$" "$LOGS_RAM/events.pending"'
check "exit 66: no failure counted" '! grep -q " frontend FAIL " "$LOGS_RAM/events.pending" && [ ! -s "$W/frontend.log" ]'
run_end 66 "the power button"
check "exit 66 with the power button held: the button wins, poweroff" '[ "$(calls)" = "$CLEAN|poweroff|" ]'
run_end 1 ""
check "exit 1: no power off nor reboot, one failure counted, the loop goes on" '[ "$(calls)" = "returned n=1|" ]'
check "exit 1: the failure in the events and in the frontend log" \
	'grep -q " frontend FAIL retroarch terminated with error (code 1): failure 1 of 3 in 60s$" "$LOGS_RAM/events.pending" && grep -q "terminated with error (code 1), failure 1 of 3$" "$W/frontend.log"'
### lume-hud-actions 3.5: a frontend that ended with an error left a stopped game in the
### lume/ subtree; it is woken up and killed before the restart (a fake subtree, no cgroup.kill)
mkdir -p "$W/cgl/lume/session" "$W/cgl/lume/game1"
sleep 300 &
LEFT=$!
kill -STOP $LEFT
echo $LEFT > "$W/cgl/lume/game1/cgroup.procs"
: > "$W/cgl/lume/session/cgroup.procs"
: > "$W/kmsg"
rm -f "$LOGS_RAM"/*.pending
(
	SESSION_LIB=1
	SESSION_LIBDIR=$L
	STORAGE=$W/storage
	. aports/lume-core/files/usr/libexec/lume/session
	kmsg() { echo "$*" >> "$W/kmsg"; }
	CG_PROCS=$W/cgl/lume/session/cgroup.procs
	end_leftovers
)
sleep 0.2
st=$(sed -n 's/.*) \(.\).*/\1/p' /proc/$LEFT/stat 2>/dev/null)
check "leftovers: the stopped game is killed (gone or a zombie)" '[ -z "$st" ] || [ "$st" = Z ]'
check "leftovers: counted in the kernel log and the events" \
	'grep -qx "frontend left 1 process(es) running: ended before the restart" "$W/kmsg" && grep -q " frontend OK retroarch left 1 process(es) running: ended before the restart$" "$LOGS_RAM/events.pending"'
wait $LEFT 2>/dev/null
: > "$W/kmsg"
(
	SESSION_LIB=1
	SESSION_LIBDIR=$L
	STORAGE=$W/storage
	. aports/lume-core/files/usr/libexec/lume/session
	kmsg() { echo "$*" >> "$W/kmsg"; }
	CG_PROCS=$W/cgl/lume/session/cgroup.procs
	: > "$W/cgl/lume/game1/cgroup.procs"
	end_leftovers
)
check "leftovers: an empty subtree logs nothing" '[ ! -s "$W/kmsg" ]'
check "session: a failed frontend ends its leftovers before the restart" \
	'grep -q "^	end_leftovers$" $S'

### launcher-adjustments 5.2: the power screen's progress, step by step with a fake clock;
### each step is recorded with the calls, so its place among them is checked
mkdir -p "$W/progress"
run_power() {  # $1: exit code of the frontend -> $CALLS with "progress <step> <title>" lines
	: > "$CALLS"; : > "$W/kmsg"
	rm -f "$LOGS_RAM"/*.pending "$W/progress/power"
	(
		PATH="$W/bin:$PATH"
		SESSION_LIB=1
		SESSION_LIBDIR=$L
		STORAGE=$W/storage
		PROGRESS_DIR=$W/progress
		. aports/lume-core/files/usr/libexec/lume/session
		uptime_cs() { LUME_UP=777; }
		kmsg() { echo "$*" >> "$W/kmsg"; }
		sync() { echo "sync $*" >> "$CALLS"; }
		sleep() { echo "sleep $*" >> "$CALLS"; }
		mountpoint() { echo "mountpoint $*" >> "$CALLS"; }
		mount() { echo "mount $*" >> "$CALLS"; }
		# lib.sh's progress, recording each call among the others
		progress() {
			echo "progress $3 ${6:-}" >> "$CALLS"
			_pg_task=$1 _pg_bar=$2 _pg_step=$3 _pg_total=$4 _pg_label=$5 _pg_title=${6:-} \
				_pg_bytes= _pg_bytes_total=
			_progress_write run
		}
		rc=$1
		closed_by=""
		fail_times=""
		frontend_ended
	)
}
run_power 0
check "power progress: closing, writing, unmounting around the clean steps" \
	'[ "$(calls)" = "progress 1 off1|progress 2 off1|persist flush|lume-clock save|sync -f $W/storage|progress 3 off1|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage|sleep 0.3|poweroff|" ]'
check "power off: after done, the bar's last run (0.25 s) and a panel frame, 0.3 s at most (16.9)" \
	'grep -A4 "^	progress_end power done$" $S | grep -qx "	sleep 0.3"'
check "power progress: the last step on file, done (the full bar, 16.7), with the fake clock" \
	'[ "$(tr "\n" " " < "$W/progress/power")" = "v=1 state=done bar=steps step=3 total=3 text=ld_p3 title=off1 t=777 pid=$(sed -n "s/^pid=//p" "$W/progress/power") " ]'
run_power 66
check "reboot progress: the title is reboot1" \
	'[ "$(calls)" = "progress 1 reboot1|progress 2 reboot1|persist flush|lume-clock save|sync -f $W/storage|progress 3 reboot1|mountpoint -q $W/storage|rc-service lume-logd stop|sync -f $W/storage|mount -o remount,ro $W/storage|sleep 0.3|reboot|" ]'
check "session: the progress folder rides on the existing mkdir and chown" \
	'grep -qx "mkdir -p /run/user/1000 \"\$PROGRESS_DIR\" \"\$UI_DIR\"" $S && grep -qx "chown game:game /run/user/1000 \"\$PROGRESS_DIR\" \"\$UI_DIR\"" $S'
# no new process before the frontend: the lines that run before the loop, frozen
# (16 since lume-integration 4.3: UI_DIR=, an assignment, no process)
check "session: the start before the loop has the same commands (no new fork on the boot path)" \
	'[ "$(sed -n "/^\[ -n \"\${SESSION_LIB:-}\" \] && return 0/,/^while :; do/p" $S | grep -cv "^[[:space:]]*\(#\|$\)")" = 16 ]'

rm -f "$W/bin/poweroff" "$W/bin/reboot" "$W/bin/lume-clock"
check "session: the loop hands every end to frontend_ended, reboot called once" \
	'grep -q "^	frontend_ended$" $S && [ "$(grep -c "^[[:space:]]*reboot$" $S)" = 1 ] && grep -q "^EXIT_RESTART=66$" $S'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
