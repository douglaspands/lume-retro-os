#!/bin/sh
# psp-n64-portmaster 2.5 (D3): lume-persist seeds the factory BIOS assets
# (/usr/share/lume/bios-seed/<core>/) into ROMS/bios/: only the missing files, never over a
# file of the card, and a second run changes nothing. Runs in busybox (builder container).
set -u
cd "$(dirname "$0")/../.."
LIBEXEC="$PWD/aports/lume-saves/files/usr/libexec/lume"
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

SEED="$W/seed"
BIOS="$W/bios"
mkdir -p "$SEED/PPSSPP/flash0/font" "$SEED/PPSSPP/lang" "$W/run" "$BIOS"
echo font1 > "$SEED/PPSSPP/flash0/font/jpn0.pgf"
echo font2 > "$SEED/PPSSPP/flash0/font/ltn0.pgf"
echo en > "$SEED/PPSSPP/lang/en_US.ini"
echo compat > "$SEED/PPSSPP/compat.ini"
echo atlas > "$SEED/PPSSPP/ppge_atlas.zim"
echo "x y" > "$SEED/PPSSPP/lang/name with space.ini"
# a file of the user already on the card, and one of another core folder
mkdir -p "$BIOS/PPSSPP" "$BIOS/other"
echo "user compat" > "$BIOS/PPSSPP/compat.ini"
echo keep > "$BIOS/other/keep.bin"

# /proc is always a mount point: the card counts as present
export PERSIST_LIBSH="$PWD/aports/lume-core/files/usr/libexec/lume/lib.sh" \
	PERSIST_LIBEXEC="$LIBEXEC" PERSIST_RAM="$W/ram" PERSIST_SYS="$W/sys" PERSIST_MOUNT=/proc \
	LUME_RUN="$W/run" PERSIST_BIOS="$BIOS" PERSIST_BIOS_SEED="$SEED" PERSIST_LIB=1
# shellcheck disable=SC1091
. "$LIBEXEC/persist"

# a card mounted read-only (lume-sleep): nothing is written
printf '/dev/x /proc exfat ro,relatime 0 0\n' > "$W/mounts.ro"
MOUNTS_FILE="$W/mounts.ro"
seed_bios > "$W/ro.out" 2>&1
unset MOUNTS_FILE
check "read-only card: nothing copied" '[ ! -e "$BIOS/PPSSPP/ppge_atlas.zim" ]'

# first run: every missing file, with its folders
seed_bios > "$W/run1.out" 2>&1
check "first run: missing files created" '[ "$(cat "$BIOS/PPSSPP/flash0/font/jpn0.pgf")" = font1 ] && [ "$(cat "$BIOS/PPSSPP/flash0/font/ltn0.pgf")" = font2 ] && [ "$(cat "$BIOS/PPSSPP/lang/en_US.ini")" = en ] && [ "$(cat "$BIOS/PPSSPP/ppge_atlas.zim")" = atlas ]'
check "first run: a name with a space" '[ "$(cat "$BIOS/PPSSPP/lang/name with space.ini")" = "x y" ]'
check "first run: the user's file is not overwritten" '[ "$(cat "$BIOS/PPSSPP/compat.ini")" = "user compat" ]'
check "first run: other folders of bios/ are kept" '[ "$(cat "$BIOS/other/keep.bin")" = keep ]'
check "first run: no temporary file left" '[ -z "$(find "$BIOS" -name "*.tmp.*")" ]'
check "first run: logs the count in English" 'grep -q "bios: 5 factory files copied to $BIOS" "$W/run1.out"'

# second run: nothing changes, nothing logged
# content and inode of every file: a rewrite (temporary file + mv) changes the inode
snapshot() { find "$BIOS" -type f | sort | while IFS= read -r f; do echo "$(stat -c %i "$f") $(md5sum < "$f") $f"; done; }
snapshot > "$W/sum1"
seed_bios > "$W/run2.out" 2>&1
snapshot > "$W/sum2"
check "second run: no file changed or rewritten" 'cmp -s "$W/sum1" "$W/sum2"'
check "second run: nothing logged" '[ ! -s "$W/run2.out" ]'

# a file the user deleted comes back; the user's changed file still stays
rm "$BIOS/PPSSPP/flash0/font/ltn0.pgf"
echo "user font" > "$BIOS/PPSSPP/flash0/font/jpn0.pgf"
seed_bios > "$W/run3.out" 2>&1
check "deleted file: copied again" '[ "$(cat "$BIOS/PPSSPP/flash0/font/ltn0.pgf")" = font2 ]'
check "changed file: kept" '[ "$(cat "$BIOS/PPSSPP/flash0/font/jpn0.pgf")" = "user font" ]'
check "deleted file: logs one copy" 'grep -q "bios: 1 factory files copied" "$W/run3.out"'

# no seed folder (an image without these cores): nothing happens
BIOS_SEED="$W/none"
seed_bios > "$W/run4.out" 2>&1
check "no seed folder: nothing logged" '[ ! -s "$W/run4.out" ]'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
