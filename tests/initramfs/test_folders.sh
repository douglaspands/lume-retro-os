#!/bin/busybox sh
# Tests of make_folders of the initramfs: roms/ports/ comes ready for the games, with an
# empty gamelist.xml and images/ (game-experience-tuning 18.1), never over what the user has.
# Needs busybox and jq (the builder container): busybox sh tests/initramfs/test_folders.sh
set -u
cd "$(dirname "$0")"
. ../../initramfs/lib/storage.sh
export TMPDIR=$(mktemp -d)
W=$TMPDIR
FAILS=0
ok()   { echo "PASS $1"; }
fail() { echo "FAIL $1"; FAILS=$((FAILS + 1)); }
check() { if eval "$2"; then ok "$1"; else fail "$1"; fi; }

# EMPTY of lume-index (lume/lume-index/src/gamelist.rs), with a final "." to keep the newline
EMPTY_GL=$(printf '<?xml version="1.0"?>\n<gameList>\n</gameList>\n.')
GL=$W/storage/roms/ports/gamelist.xml
IMG=$W/storage/roms/ports/images

### 1. First boot: gamelist.xml and images/ in roms/ports/ only
S=$W/storage
make_folders "$S" nes ports
check "first boot: gamelist.xml created" '[ -f "$GL" ]'
check "first boot: gamelist.xml is the empty gamelist" '[ "$(cat "$GL"; echo .)" = "$EMPTY_GL" ]'
check "first boot: images/ created empty" '[ -d "$IMG" ] && [ -z "$(ls -A "$IMG")" ]'
check "first boot: other systems get no gamelist nor images/" '[ ! -e "$S/roms/nes/gamelist.xml" ] && [ ! -e "$S/roms/nes/images" ]'
check "first boot: ports holds only gamelist.xml and images" '[ "$(ls -A "$S/roms/ports" | tr "\n" " ")" = "gamelist.xml images " ]'

### 2. A later boot writes nothing (same inode, size and mtime of the folder and its items)
touch -d "2001-01-01 00:00:00" "$GL" "$IMG" "$S/roms/ports"
before=$(ls -lid --full-time "$S/roms/ports" "$GL" "$IMG")
make_folders "$S" nes ports
after=$(ls -lid --full-time "$S/roms/ports" "$GL" "$IMG")
check "later boot: nothing written" '[ "$before" = "$after" ]'

### 3. What the user has stays as it is
USER_GL='<gameList><game><path>./a.sh</path></game></gameList>'
echo "$USER_GL" > "$GL"
echo png > "$IMG/a.png"
make_folders "$S" nes ports
check "user: gamelist.xml untouched" '[ "$(cat "$GL")" = "$USER_GL" ]'
check "user: image untouched" '[ "$(cat "$IMG/a.png")" = png ]'

### 4. Deleted by the user: recreated, as the other folders
rm -r "$IMG" "$GL"
make_folders "$S" nes ports
check "deleted: recreated" '[ -d "$IMG" ] && [ "$(cat "$GL"; echo .)" = "$EMPTY_GL" ]'

### 5. Without the catalog (no ids) roms/ports/ is not made just for the gamelist
S=$W/nocatalog
make_folders "$S"
check "no catalog: no roms/ports" '[ ! -e "$S/roms/ports" ] && [ -d "$S/saves" ]'

### 6. Only ports gets it (the list is data, one place to extend)
check "list: ports only" '[ "$GAMELIST_SYSTEMS" = ports ]'

### 7. The system list of the build (fast-boot 2.1): read by the shell alone
printf 'nes\nn64\nports\n' > "$W/ids"
read_system_ids "$W/ids"
check "ids: read in order" '[ "$SYSTEM_IDS" = " nes n64 ports" ]'
printf 'nes\n\n../x\nA b\nsnes' > "$W/ids"
read_system_ids "$W/ids"
check "ids: blank and bad lines left out, last line without newline kept" '[ "$SYSTEM_IDS" = " nes snes" ]'
: > "$W/ids"
check "ids: an empty list fails" '! read_system_ids "$W/ids" && [ -z "$SYSTEM_IDS" ]'
check "ids: a missing list fails" '! read_system_ids "$W/none" && [ -z "$SYSTEM_IDS" ]'
# the package line that writes the list, run on the real catalog
jq -r '.systems[].id' ../../aports/lume-games/files/usr/share/lume/systems.json > "$W/ids"
read_system_ids "$W/ids"
check "ids: every system of the catalog is taken" '[ "$(echo $SYSTEM_IDS | wc -w)" = "$(jq ".systems | length" ../../aports/lume-games/files/usr/share/lume/systems.json)" ]'
check "ids: the package writes the list that way" 'grep -qF "jq -r '"'.systems[].id'"'" ../../aports/lume-games/APKBUILD'
# what waits for the kernel random numbers must not come back to the init
check "init: no jq" '! grep -v "^[[:space:]]*#" ../../initramfs/init | grep -qw jq'

rm -rf "$W"
echo "folders: $FAILS failure(s)"
[ "$FAILS" -eq 0 ]
