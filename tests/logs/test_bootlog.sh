#!/bin/sh
# Step times of the boot (fast-boot 1.1, format frozen in docs/LOGS.md, "Tempos do boot"):
# bootlog of lume-core with the kernel log, the clock and the paths replaced. Any sh:
#   busybox sh tests/logs/test_bootlog.sh
set -u
cd "$(dirname "$0")/../.."
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

export BOOTLOG_LIBDIR=$PWD/aports/lume-core/files/usr/libexec/lume
export LUME_RUN=$W/run LOGS_DIR=$W/storage/logs LOGS_CONF=$W/logs.conf BOARD_FILE=$W/board
export LOGS_MOUNT=/storage MOUNTS_FILE=$W/mounts FRONTEND_LOG=$W/frontend.log
export RC_LOG=$W/rc.log FIRST_FRAME=$W/game/boot-first-frame BOOT_DIR=$W/boot
EVENTS=$LOGS_DIR/events.log
LOG=$LOGS_DIR/boot/boot-7.log

# a boot of the GA36 up to the launcher, as dmesg prints it
fresh() {
	rm -rf "$W/run" "$W/storage" "$W/game" "$W/boot" "$W/sleeps"
	mkdir -p "$W/run/logs" "$W/storage/logs" "$W/game" "$W/boot"
	echo 7 > "$W/run/logs/boot-n"
	echo ga36 > "$W/board"
	echo "/dev/mmcblk0p2 /storage exfat rw,noatime 0 0" > "$W/mounts"
	echo " * Starting seatd ... [ ok ]" > "$W/rc.log"
	cat > "$W/dmesg" <<'EOF'
[    0.000000] Booting Linux on physical CPU 0x0
[    1.240001] Run /init as init process
[    1.300000] lume: console: GA36
[    2.070000] lume: slots: ga36/SLOTS (build 20261223-182842)
[    3.030002] lume: root: ga36/SLOTS (lume, runtime, base; read-only) + 32 MiB RAM layer
[    8.160003] lume: ROMS mounted at /storage
[    8.900004] lume: services starting (OpenRC)
[   14.130005] lume: frontend started: lume
EOF
}

# runs bootlog; each second it waits, tick <n> (a scenario may change it) can move the boot on
tick() { :; }
run_bootlog() {
	(
		dmesg() { cat "$W/dmesg"; }
		sleep() {
			[ "$1" = 1 ] || return 0      # the flush's own short wait
			echo x >> "$W/sleeps"
			tick "$(grep -c "" "$W/sleeps")"
		}
		mountpoint() { return 0; }
		mount() { return 0; }
		. "$BOOTLOG_LIBDIR/bootlog"
	) > "$W/out" 2>&1
}
waited() { if [ -f "$W/sleeps" ]; then grep -c "" "$W/sleeps"; else echo 0; fi; }
event_line() { sed -n 's/^[^ ]* 7 boot //p' "$EVENTS"; }
steps_of() { sed -n '/^== boot steps/,/^$/p' "$1"; }

### the launcher already drew
fresh
echo 16.874312 > "$FIRST_FRAME"
run_bootlog
check "event: the frontend's text as before, then the first frame" \
	'[ "$(event_line)" = "OK completed: frontend in 14.130005s from kernel, first frame in 16.874312s" ]'
check "drawn before the script: no wait" '[ "$(waited)" = 0 ]'
cat > "$W/want" <<'EOF'
== boot steps (seconds from the kernel start)
initramfs 1.240001
root 3.030002
roms 8.160003
services 8.900004
frontend 14.130005
first-frame 16.874312

EOF
steps_of "$LOG" > "$W/got"
check "log: the six steps, in order" 'cmp -s "$W/want" "$W/got"'
check "log: the other sections stay" \
	'grep -qx "== console: ga36" "$LOG" && grep -qx "== kernel (dmesg)" "$LOG" && grep -q "Booting Linux" "$LOG" && grep -q "seatd" "$LOG" && grep -qx "== hardware summary" "$LOG"'
check "the path of the log is left for the self-test" '[ "$(cat "$W/run/bootlog")" = "$LOG" ]'

### the launcher draws while the script waits; a line without its end is not taken
fresh
tick() {
	case "$1" in
	1) printf 16.8 > "$FIRST_FRAME" ;;
	2) echo 16.874312 > "$FIRST_FRAME" ;;
	esac
}
run_bootlog
check "drawn after the script: waited for, and only the whole line counts" \
	'[ "$(waited)" = 2 ] && event_line | grep -q ", first frame in 16.874312s$"'
tick() { :; }

### the launcher never draws
fresh
run_bootlog
check "no first frame: the event says so, with no time" \
	'[ "$(event_line)" = "OK completed: frontend in 14.130005s from kernel, no first frame" ]'
check "no first frame: the wait has an end" '[ "$(waited)" = 20 ]'
check "no first frame: none in the log" 'steps_of "$LOG" | grep -qx "first-frame none"'

### the session gives the launcher up
fresh
tick() { [ "$1" = 4 ] && echo "[   18.000000] lume: frontend stopped after 3 failures in 60s (last exit code: 1); log at x" >> "$W/dmesg"; return 0; }
run_bootlog
check "frontend given up: no first frame, without the whole wait" \
	'[ "$(waited)" = 4 ] && event_line | grep -q ", no first frame$"'
tick() { :; }

### a launcher started again after a failure: the first start of the frontend counts
fresh
echo "[   17.500000] lume: frontend started: lume" >> "$W/dmesg"
echo 19.500000 > "$FIRST_FRAME"
run_bootlog
check "started again: the first start and the first frame" \
	'[ "$(event_line)" = "OK completed: frontend in 14.130005s from kernel, first frame in 19.500000s" ]'

### another frontend does not say when it draws: the old event, no wait
fresh
sed -i 's/frontend started: lume/frontend started: retroarch/' "$W/dmesg"
run_bootlog
check "another frontend: the event as before, no wait" \
	'[ "$(event_line)" = "OK completed: frontend in 14.130005s from kernel" ] && [ "$(waited)" = 0 ]'
check "another frontend: the first frame is unknown, not missing" 'steps_of "$LOG" | grep -qx "first-frame -"'

### no frontend, no ROMS
fresh
sed -i '/ROMS mounted/d; /frontend started/d' "$W/dmesg"
echo " * ERROR: frontend failed to start" >> "$W/rc.log"
run_bootlog
check "no frontend: the failure event of before, no wait" \
	'[ "$(event_line)" = "FAIL completed without frontend starting" ] && [ "$(waited)" = 0 ]'
check "a service that failed: its event" 'grep -q " 7 service FAIL frontend failed to start (see boot/boot-7.log)$" "$EVENTS"'
check "steps with no mark: -" \
	'steps_of "$LOG" | grep -qx "roms -" && steps_of "$LOG" | grep -qx "frontend -" && [ "$(steps_of "$LOG" | grep -c "")" = 8 ]'

fresh
: > "$W/mounts"
echo 16.874312 > "$FIRST_FRAME"
run_bootlog
check "without ROMS: the log on BOOT has the steps" 'steps_of "$W/boot/logs/boot-1.log" | grep -qx "first-frame 16.874312"'

### the first random seed of the card (fast-boot 2.2)
export SEED_PROG=$W/seedrng SEED_BLOCK=$W/block SEED_KMSG=$W/kmsg LOGS_MOUNT=$W/storage
SEEDS=$W/storage/system/random/ab12
mkdir -p "$W/sys/mmcblk0/mmcblk0p2" "$W/sys/mmcblk0/device" "$W/block"
echo ab12 > "$W/sys/mmcblk0/device/cid"
ln -s ../sys/mmcblk0/mmcblk0p2 "$W/block/mmcblk0p2"
seed_boot() {  # what seedrng leaves
	printf '#!/bin/sh\necho run >> %s/seedruns\nmkdir "$2"\necho new > "$2/%s"\n' "$W" "$1" > "$SEED_PROG"
	chmod +x "$SEED_PROG"
	: > "$W/kmsg"; : > "$W/seedruns"
	echo "/dev/mmcblk0p2 $W/storage exfat rw,noatime 0 0" > "$W/mounts"
	echo 16.874312 > "$FIRST_FRAME"
	run_bootlog
}
fresh
seed_boot seed.credit
check "no seed: saved once the launcher is up" \
	'[ -s "$SEEDS/seed.credit" ] && [ "$(cat "$W/kmsg")" = "<5>lume: random seed: first one of this card saved for the next boot" ]'
echo old > "$SEEDS/seed.credit"
seed_boot seed.credit
check "a good seed there: not touched, no line" \
	'[ "$(cat "$SEEDS/seed.credit")" = old ] && [ ! -s "$W/seedruns" ] && [ ! -s "$W/kmsg" ]'
fresh
seed_boot seed.no-credit
check "random numbers still not ready: said, and the log is written" \
	'[ "$(cat "$W/kmsg")" = "<5>lume: random seed: first one of this card not saved" ] && [ -s "$LOG" ]'
fresh
rm -f "$SEED_PROG"
: > "$W/kmsg"
echo "/dev/mmcblk0p2 $W/storage exfat rw,noatime 0 0" > "$W/mounts"
echo 16.874312 > "$FIRST_FRAME"
run_bootlog
check "no seedrng: said, and the log is written" 'grep -q "not saved$" "$W/kmsg" && [ -s "$LOG" ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" -eq 0 ]
