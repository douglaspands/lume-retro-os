#!/bin/sh
# game-governor 7.2 (D20): savesync waits on inotifyd with no process while nothing changes,
# and syncs every save and save state written, also in directories created later. Runs in
# busybox (builder container).
set -u
cd "$(dirname "$0")/../.."
LIBEXEC="$PWD/aports/lume-saves/files/usr/libexec/lume"
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }
now_cs() { read -r u _ </proc/uptime; echo $((${u%.*} * 100 + 1${u#*.} - 100)); }
until_cs() {
	local end=$(($(now_cs) + $1))
	while ! eval "$2"; do
		[ "$(now_cs)" -ge "$end" ] && return 1
		sleep 0.1
	done
}

mkdir -p "$W/storage" "$W/run"
export SAVESYNC_LIBSH="$PWD/aports/lume-core/files/usr/libexec/lume/lib.sh" \
	SAVESYNC_LIBEXEC="$LIBEXEC" SAVESYNC_STORAGE="$W/storage" SAVESYNC_MOUNT=/proc \
	SAVESYNC_STORAGE2="$W/storage2" SAVESYNC_MOUNTINFO="$W/mountinfo" SAVESYNC_BLOCKS="$W/blocks" \
	LUME_RUN="$W/run" WATCH_IDLE=0.2
# as sync of busybox: 0 also when the write was lost
cat > "$W/sync" <<EOF
#!/bin/busybox sh
busybox sync "\$@"
exit 0
EOF
# lume-cardid --sync, for card 2: hangs while $W/hang is there, and tells of a lost write
cat > "$W/sync2" <<EOF
#!/bin/busybox sh
case \$1 in "$W/storage2") echo x >> "$W/hangs.all"; [ ! -e "$W/hang" ] && [ ! -e "$W/hangs" ] || echo x >> "$W/hangs" ;; esac
while [ "\$1" = "$W/storage2" ] && [ -e "$W/hang" ]; do sleep 0.1; done
[ ! -e "$W/fails" ] || { cat "$W/fails" >&2; exit 1; }
exec busybox sync -f "\$@"
EOF
chmod +x "$W/sync" "$W/sync2"; export SAVESYNC_SYNC="$W/sync" SAVESYNC_SYNC2="$W/sync2"
# card 2 in the kernel: its mount ($1 the id) and its block device
mounted() {
	mkdir -p "$W/blocks/179:98"
	printf '22 1 179:2 / %s rw - exfat /dev/a rw\n%s 1 179:98 / %s rw - exfat /dev/b rw\n' "$W/storage" "$1" "$W/storage2" > "$W/mountinfo"
}
# lume-card: $1 is the value of slot2, $2 its pid (this shell, the service that lives)
slot2() {
	printf 'version 1\nslot2 %s\npid %s\n' "$1" "${2:-$$}" > "$W/run/card/state.tmp"
	mv "$W/run/card/state.tmp" "$W/run/card/state"
}
# is $1 in the list of the inotifyd that runs? (inotifyd cuts its arguments at the ":")
watched() { tr '\0' '\n' < "/proc/$(pgrep -P $RUN -f inotifyd | head -n 1)/cmdline" 2>/dev/null | grep -q "^$1\(:.*\)\{0,1\}$"; }
synced() { grep -q " $1$" "$SYNCED" 2>/dev/null; }
SYNCED="$W/run/savesync.log"

busybox sh "$LIBEXEC/savesync" > "$W/watch.out" 2>&1 &
RUN=$!
until_cs 300 '[ -p "$W/run/watch.savesync" ]'
check "watch: makes saves/ and states/ and waits on its FIFO" '[ -d "$W/storage/saves" ] && [ -d "$W/storage/states" ] && [ -p "$W/run/watch.savesync" ]'

# the FIFO comes before inotifyd: a save written in between would not be seen
until_cs 300 'watched "$W/storage/saves"'
check "watch: inotifyd has saves/" 'watched "$W/storage/saves"'
sleep 0.2
echo sram > "$W/storage/saves/game.srm"
until_cs 200 'grep -q " $W/storage/saves/game.srm$" "$SYNCED" 2>/dev/null'
check "save: synced once written" 'grep -q " $W/storage/saves/game.srm$" "$SYNCED" 2>/dev/null'

echo state > "$W/storage/states/game.state.tmp"
mv "$W/storage/states/game.state.tmp" "$W/storage/states/game.state"
until_cs 200 'grep -q " $W/storage/states/game.state$" "$SYNCED" 2>/dev/null'
check "state: synced when moved in" 'grep -q " $W/storage/states/game.state$" "$SYNCED" 2>/dev/null'

# a directory created later (a core with its own folder): watched again
mkdir -p "$W/storage/saves/snes"
sleep 0.5
echo sram > "$W/storage/saves/snes/other.srm"
until_cs 300 'grep -q " $W/storage/saves/snes/other.srm$" "$SYNCED" 2>/dev/null'
check "new directory: its saves are synced too" 'grep -q " $W/storage/saves/snes/other.srm$" "$SYNCED" 2>/dev/null'

# second-card 2.4: card 2, only while lume-card says it is in use
check "card 2: no folder of an absent card" '[ ! -e "$W/storage2" ] && [ -d "$W/run/card" ]'
mkdir -p "$W/storage2/saves"
mounted 41
slot2 checking
until_cs 100 'watched "$W/storage2/saves"'
check "card 2: not watched before it is ready" '! watched "$W/storage2/saves"'
slot2 ready
until_cs 300 'watched "$W/storage2/saves"'
echo sram > "$W/storage2/saves/two.srm"
until_cs 300 'synced "$W/storage2/saves/two.srm"'
check "card 2: its save is synced once ready" 'synced "$W/storage2/saves/two.srm"'
check "card 2: savesync makes no folder on it" '[ ! -e "$W/storage2/states" ]'
mkdir "$W/storage2/states"
until_cs 300 'watched "$W/storage2/states"'
echo state > "$W/storage2/states/two.state"
until_cs 300 'synced "$W/storage2/states/two.state"'
check "card 2: a states/ made later is synced too" 'synced "$W/storage2/states/two.state"'
# a sync that fails: lume-card is asked to look at the card, and only then
mkfifo "$W/run/card/cmd"; exec 7<> "$W/run/card/cmd"
echo state > "$W/storage2/states/good.state"
until_cs 300 'synced "$W/storage2/states/good.state"'
asked=; read -r -t 1 asked <&7
check "card 2: a sync that works asks for nothing" '[ -z "$asked" ] && [ ! -e "$W/run/card-slot2/unsaved" ]'
mkdir -p "$W/run/card-slot2"; UNSAVED=$W/run/card-slot2/unsaved
echo "0123456789abcdef 4" > "$W/run/card-slot2/id"
echo "sync: I/O error" > "$W/fails"
echo state > "$W/storage2/states/lost.state"
asked=; read -r -t 5 asked <&7
check "card 2: a sync that fails has the card checked" '[ "$asked" = check-card2 ] && [ "$(cat "$UNSAVED")" = "io 0123456789abcdef 4" ]'
echo "sync: No space left on device" > "$W/fails"
echo state > "$W/storage2/states/full.state"
asked=; read -r -t 5 asked <&7
check "card 2: full after a failure: the failure is what is told" '[ "$asked" = check-card2 ] && [ "$(cat "$UNSAVED")" = "io 0123456789abcdef 4" ]'
rm "$UNSAVED"
echo state > "$W/storage2/states/full2.state"
asked=; read -r -t 5 asked <&7
check "card 2: full: told as full" '[ "$asked" = check-card2 ] && [ "$(cat "$UNSAVED")" = "full 0123456789abcdef 4" ]'
# what is left of another card is no word about this one
echo "io 00000000000000aa 4" > "$UNSAVED"
echo state > "$W/storage2/states/full3.state"
asked=; read -r -t 5 asked <&7
check "card 2: full, with a failure of another card left: told as full" '[ "$asked" = check-card2 ] && [ "$(cat "$UNSAVED")" = "full 0123456789abcdef 4" ]'
rm "$UNSAVED"
echo sram > "$W/storage/saves/one-card.srm"
until_cs 300 'synced "$W/storage/saves/one-card.srm"'
asked=; read -r -t 1 asked <&7
check "card 1: a sync that fails asks for no check of card 2" '[ -z "$asked" ] && [ ! -e "$UNSAVED" ]'
rm "$W/fails"; exec 7>&-; rm "$W/run/card/cmd"
echo sram > "$W/storage/saves/one.srm"
until_cs 300 'synced "$W/storage/saves/one.srm"'
check "card 2: card 1 goes on being synced" 'synced "$W/storage/saves/one.srm"'
# card 2 stops answering: the saves of card 1 go on, and at most one sync of it runs and one waits
: > "$W/hang"
for n in 1 2 3 4; do echo sram > "$W/storage2/saves/hung$n.srm"; done
until_cs 300 '[ -e "$W/hangs" ]'
echo sram > "$W/storage/saves/meanwhile.srm"
until_cs 300 'synced "$W/storage/saves/meanwhile.srm"'
check "card 2 hangs: the saves of card 1 are synced all the same" 'synced "$W/storage/saves/meanwhile.srm" && ! synced "$W/storage2/saves/hung1.srm"'
rm "$W/hang"
until_cs 300 '[ "$(wc -l < "$W/hangs")" = 2 ]'
sleep 0.3
check "card 2 answers again: two syncs of the whole card for four saves" '[ "$(wc -l < "$W/hangs")" = 2 ] && synced "$W/storage2/saves/hung1.srm"'
# the card is changed while one waits: the answer of the new card is not for it
rm -f "$W/hangs" "$UNSAVED"; : > "$W/hang"
echo sram > "$W/storage2/saves/old1.srm"
until_cs 300 '[ -e "$W/hangs" ]'
echo sram > "$W/storage2/saves/old2.srm"
sleep 0.5
echo "fedcba9876543210 1" > "$W/run/card-slot2/id"
echo "io fedcba9876543210 1" > "$UNSAVED"
echo "sync: I/O error" > "$W/fails"
rm "$W/hang"
sleep 0.8
check "card 2 changed meanwhile: one sync, and the word kept of the new card stays" '[ "$(wc -l < "$W/hangs")" = 1 ] && [ "$(cat "$UNSAVED")" = "io fedcba9876543210 1" ]'
rm "$W/fails" "$UNSAVED"
# lume-card stops with the card there (its state gone, or left by a dead one): a game goes on
: & dead=$!
wait $dead
for how in stopped killed; do
	if [ $how = stopped ]; then rm "$W/run/card/state"; else slot2 ready $dead; fi
	sleep 1   # 5 rounds of WATCH_IDLE: time to let the card go, if it would
	# a new folder makes the list again, still with card 2
	mkdir "$W/storage/saves/$how"
	until_cs 300 'watched "$W/storage/saves/$how"'
	echo sram > "$W/storage2/saves/$how.srm"
	until_cs 300 'synced "$W/storage2/saves/$how.srm"'
	check "card 2: lume-card $how, the card there: still synced" 'synced "$W/storage2/saves/$how.srm" && watched "$W/storage2/saves"'
done
slot2 ejecting $dead
until_cs 300 '! watched "$W/storage2/saves" && watched "$W/storage/saves"'
check "card 2: let go on the last word of a dead lume-card" '! watched "$W/storage2/saves" && watched "$W/storage/saves"'
rm "$W/run/card/state"
sleep 1
check "card 2: not taken back while lume-card says nothing" '! watched "$W/storage2/saves"'
for how in mount device; do
	mounted 41
	slot2 ready
	until_cs 300 'watched "$W/storage2/saves"'
	check "card 2: back with lume-card ($how)" 'watched "$W/storage2/saves"'
	rm "$W/run/card/state"
	if [ $how = mount ]; then mounted 57; else rmdir "$W/blocks/179:98"; fi
	until_cs 300 '! watched "$W/storage2/saves" && watched "$W/storage/saves"'
	check "card 2: lume-card stopped and the $how another or gone: let go" '! watched "$W/storage2/saves" && watched "$W/storage/saves"'
done
mounted 41
slot2 ready
until_cs 300 'watched "$W/storage2/saves"'
slot2 ejecting
t0=$(now_cs)
until_cs 300 '! watched "$W/storage2/saves" && watched "$W/storage/saves"'
check "card 2: let go on ejecting (took $(($(now_cs) - t0)) cs)" '! watched "$W/storage2" && ! watched "$W/storage2/saves" && ! watched "$W/storage2/states" && watched "$W/storage/saves"'
rm -r "$W/storage2"
slot2 gone
echo sram > "$W/storage/saves/last.srm"
until_cs 300 'synced "$W/storage/saves/last.srm"'
check "card 2: out, and nothing made in its place" 'synced "$W/storage/saves/last.srm" && [ ! -e "$W/storage2" ]'

if [ -f /run/.containerenv ] || [ -f /.dockerenv ]; then
	sleep 0.5
	: & p0=$!
	sleep 2.2   # 10 idle rounds of WATCH_IDLE=0.2
	: & p1=$!
	n=$((p1 - p0 - 2))
	check "still: no process started in 10 rounds (saw $n)" '[ $n = 0 ]'
	mkdir -p "$W/storage2/saves"
	mounted 41
	slot2 ready
	until_cs 300 'watched "$W/storage2/saves"'
	rm "$W/run/card/state"
	sleep 1
	: & p0=$!
	sleep 2.2
	: & p1=$!
	n=$((p1 - p0 - 2))
	check "still: nor with lume-card stopped and card 2 there (saw $n)" '[ $n = 0 ] && watched "$W/storage2/saves"'
else
	echo "SKIP still: needs the PID namespace of the builder container"
fi

t0=$(now_cs)
kill -TERM $RUN; wait $RUN
dt=$(($(now_cs) - t0))
check "TERM: stops at once and removes its FIFO (took ${dt} cs)" '[ $dt -lt 100 ] && [ ! -e "$W/run/watch.savesync" ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
