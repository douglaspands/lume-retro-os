#!/bin/busybox sh
# Tests of find_disk (initramfs/lib/storage.sh, P-119): the system card is found by its MBR
# signature, and the card in slot 1 (mmcblk0) wins over a Lume card in slot 2 with the same
# signature, even when slot 2 shows up first. Fake /sys/block and signatures.
# Runs in the builder container: busybox sh tests/initramfs/test_find_disk.sh
set -u
cd "$(dirname "$0")"
. ../../initramfs/lib/storage.sh
W=$(mktemp -d)
FAILS=0
ok()   { echo "PASS $1"; }
fail() { echo "FAIL $1"; FAILS=$((FAILS + 1)); }
check() { if eval "$2"; then ok "$1"; else fail "$1"; fi; }

SYS_BLOCK=$W/block
# A disk of the fake system: a folder under SYS_BLOCK and its signature in a file.
disk_present() { [ -f "$W/sig.$1" ]; }
disk_sig() { cat "$W/sig.$1"; }
reset() { rm -rf "$SYS_BLOCK" "$W"/sig.*; mkdir -p "$SYS_BLOCK"; }
add() { mkdir -p "$SYS_BLOCK/$1"; echo "$2" > "$W/sig.$1"; }

SIG=4c554d32

reset
add mmcblk0 "$SIG"
check "slot 1 only: found" '[ "$(find_disk "$SIG" 0)" = /dev/mmcblk0 ]'

reset
add mmcblk0 "$SIG"; add mmcblk1 "$SIG"
check "same signature in both slots: slot 1" '[ "$(find_disk "$SIG" 0)" = /dev/mmcblk0 ]'

reset
add mmcblk1 "$SIG"
check "slot 2 first, slot 1 not there yet: wait" '! find_disk "$SIG" 0 >/dev/null'
check "slot 2 first, still waiting at try 29" '! find_disk "$SIG" 29 >/dev/null'
check "slot 2 only, after the wait: slot 2" '[ "$(find_disk "$SIG" 30)" = /dev/mmcblk1 ]'
add mmcblk0 "$SIG"
check "slot 1 shows up during the wait: slot 1" '[ "$(find_disk "$SIG" 5)" = /dev/mmcblk0 ]'

reset
add mmcblk0 0badcafe; add mmcblk1 "$SIG"
check "another card in slot 1: slot 2 at once" '[ "$(find_disk "$SIG" 0)" = /dev/mmcblk1 ]'

reset
add vda "$SIG"
check "vm disk: at once" '[ "$(find_disk "$SIG" 0)" = /dev/vda ]'

reset
add loop0 "$SIG"; add zram0 "$SIG"; add mmcblk0boot0 "$SIG"
check "loop, zram and boot areas skipped" '! find_disk "$SIG" 99 >/dev/null'

reset
add mmcblk0 0badcafe
check "no card with the signature" '! find_disk "$SIG" 99 >/dev/null'

rm -rf "$W"
[ "$FAILS" -eq 0 ] || { echo "$FAILS failure(s)"; exit 1; }
echo "all passed"
