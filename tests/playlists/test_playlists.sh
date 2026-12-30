#!/bin/sh
# Task 6.2: lume-playlists with fixtures. Runs on busybox + jq (builder container).
# The expected cores come from the catalog itself (core_by_arch of the arch, else core, and the
# file of cores), so a core change in systems.json does not break the suite.
set -u
cd "$(dirname "$0")/../.."
CAT=aports/lume-games/files/usr/share/lume/systems.json
W=$(mktemp -d)
GEN="busybox sh aports/lume-games/files/usr/bin/lume-playlists -i /does-not-exist"
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

# want <catalog> <system id> <arch>: the core path the catalog gives
want() {
	jq -r --arg id "$2" --arg a "$3" '
		(.systems[] | select(.id == $id) | (.core_by_arch[$a] // .core)) as $c
		| "/usr/lib/libretro/" + .cores[$c].file' "$1"
}
# first <playlist>: the core of its first game
first() { jq -r ".items[0].core_path" "$1"; }

R=$W/roms
mkdir -p "$R/nes/sub" "$R/snes" "$R/gba" "$R/psx" "$R/arcade" \
	"$R/segacd" "$R/sega32x" "$R/cps1" "$R/cps2" "$R/neogeo" "$R/n64" "$R/psp" "$R/doom"
: > "$R/nes/Zelda Adventure.nes"
: > "$R/nes/sub/Other Game.NES"
: > "$R/nes/readme.txt"
: > "$R/nes/._Zelda Adventure.nes"
: > "$R/snes/cover.png"
: > "$R/gba/Race.gba"
: > "$R/arcade/game.zip"
: > "$R/segacd/Disc.cue"
: > "$R/segacd/Disc.bin"
: > "$R/sega32x/Game.32x"
: > "$R/cps1/ghouls.zip"
: > "$R/cps2/sf2.zip"
: > "$R/neogeo/neogeo.zip"
: > "$R/neogeo/mslug.zip"
# Nintendo 64 and PSP (psp-n64-portmaster 2.4): one file of each extension, plus one outside
for e in z64 n64 v64 zip sav; do : > "$R/n64/Game $e.$e"; done
for e in iso cso pbp chd txt; do : > "$R/psp/Game $e.$e"; done
# Doom (doom-core): an IWAD, a PWAD and a demo lump, which is not a game
: > "$R/doom/freedoom1.wad"
: > "$R/doom/MOD.WAD"
: > "$R/doom/demo1.lmp"

### x86_64, the image catalog
O=$W/out-x86
$GEN -c "$CAT" -r "$R" -o "$O" -a x86_64 >/dev/null
check "nes: playlist made" '[ -f "$O/NES.lpl" ]'
check "nes: 2 games (upper-case extension taken, .txt and ._ skipped)" '[ "$(jq ".items | length" "$O/NES.lpl")" = 2 ]'
check "nes: label without the extension" 'jq -e ".items[] | select(.label == \"Zelda Adventure\")" "$O/NES.lpl" >/dev/null'
check "nes: full path" 'jq -e ".items[] | select(.path == \"$R/nes/Zelda Adventure.nes\")" "$O/NES.lpl" >/dev/null'
check "nes: the catalog core" '[ "$(first "$O/NES.lpl")" = "$(want "$CAT" nes x86_64)" ]'
check "nes: alphabetical order" '[ "$(jq -r ".items[0].label" "$O/NES.lpl")" = "Other Game" ]'
check "snes: extension outside the catalog skipped, no playlist" '[ ! -e "$O/Super Nintendo.lpl" ]'
check "psx: empty system, no playlist" '[ ! -e "$O/PlayStation.lpl" ]'
check "gba: default_core_path from the catalog" '[ "$(jq -r ".default_core_path" "$O/Game Boy Advance.lpl")" = "$(want "$CAT" gba x86_64)" ]'
for s in arcade:Arcade segacd:"Sega CD" sega32x:"Sega 32X" cps1:CPS-1 cps2:CPS-2 neogeo:"Neo Geo"; do
	id=${s%%:*} name=${s#*:}
	check "$id: the catalog core" '[ "$(first "$O/$name.lpl")" = "$(want "$CAT" "$id" x86_64)" ]'
done
check "segacd: only the .cue goes in (the image .bin is skipped)" '[ "$(jq ".items | length" "$O/Sega CD.lpl")" = 1 ]'
check "neogeo: the folder's neogeo.zip BIOS is not a game" '[ "$(jq ".items | length" "$O/Neo Geo.lpl")" = 1 ] && [ "$(jq -r ".items[0].label" "$O/Neo Geo.lpl")" = mslug ]'
check "n64: the catalog core" '[ "$(first "$O/Nintendo 64.lpl")" = "$(want "$CAT" n64 x86_64)" ]'
check "n64: every game of the catalog extensions, the other file skipped" '[ "$(jq ".items | length" "$O/Nintendo 64.lpl")" = 4 ]'
check "n64: the _lume build of parallel_n64" '[ "$(first "$O/Nintendo 64.lpl")" = /usr/lib/libretro/parallel_n64_lume_libretro.so ]'
# the PSP runs on the PPSSPP standalone app (psp-n64-portmaster D9): no core, no RetroArch playlist
check "psp: no RetroArch playlist (no core)" '[ ! -e "$O/PlayStation Portable.lpl" ]'
check "doom: the catalog core, the LTO build of prboom (doom-core 4.8)" '[ "$(first "$O/Doom.lpl")" = "$(want "$CAT" doom x86_64)" ] && [ "$(first "$O/Doom.lpl")" = /usr/lib/libretro/prboom_lto_lume_libretro.so ]'
check "doom: the two WADs, the demo lump skipped" '[ "$(jq ".items | length" "$O/Doom.lpl")" = 2 ]'

### armv7: core_by_arch wins. The shipped catalog has one core per system (segacd is on
### genesis_plus_gx_lume everywhere), so a catalog copy puts segacd on another core of the
### catalog (picodrive_lume) for armv7 only, to prove the mechanism.
CAT7=$W/systems-arch.json
jq '(.systems[] | select(.id == "segacd") | .core_by_arch) = {"armv7": "picodrive_lume"}' "$CAT" > "$CAT7"
O7=$W/out-arm
$GEN -c "$CAT7" -r "$R" -o "$O7" -a armv7l >/dev/null
check "segacd armv7: core_by_arch picodrive_lume" '[ "$(first "$O7/Sega CD.lpl")" = /usr/lib/libretro/picodrive_lume_libretro.so ]'
check "segacd armv7: not the catalog core" '[ "$(first "$O7/Sega CD.lpl")" != "$(want "$CAT" segacd armv7)" ]'
O8=$W/out-x86-arch
$GEN -c "$CAT7" -r "$R" -o "$O8" -a x86_64 >/dev/null
check "segacd x86_64 with the same catalog: core, not the armv7 one" '[ "$(first "$O8/Sega CD.lpl")" = "$(want "$CAT" segacd x86_64)" ]'
for id in gba nes cps2 neogeo n64; do
	check "$id armv7: the catalog core" '[ "$(first "$O7/$(jq -r --arg id "$id" ".systems[] | select(.id == \$id) | .name" "$CAT").lpl")" = "$(want "$CAT7" "$id" armv7)" ]'
done
check "n64 armv7: parallel_n64 (the GA36)" '[ "$(first "$O7/Nintendo 64.lpl")" = /usr/lib/libretro/parallel_n64_lume_libretro.so ]'

### aarch64 (the R36S): the same N64 core (2026-12-03)
OA=$W/out-a64
$GEN -c "$CAT" -r "$R" -o "$OA" -a aarch64 >/dev/null
check "n64 aarch64: parallel_n64 (the R36S too, 2026-12-03)" '[ "$(first "$OA/Nintendo 64.lpl")" = /usr/lib/libretro/parallel_n64_lume_libretro.so ]'

### the playlist goes when the system empties; RetroArch's own playlists stay
: > "$O/content_history.lpl"
rm "$R/gba/Race.gba"
$GEN -c "$CAT" -r "$R" -o "$O" -a x86_64 >/dev/null
check "gba empty: old playlist removed" '[ ! -e "$O/Game Boy Advance.lpl" ]'
check "RetroArch history kept" '[ -e "$O/content_history.lpl" ]'

### the boot run (fast-boot 4.2): after the launcher's first frame, or at once with RetroArch
PB=aports/lume-games/files/usr/libexec/lume/playlists-boot
printf '#!/bin/sh\necho made >> "%s/made"\n' "$W" > "$W/gen"
chmod +x "$W/gen"
echo 'FRONTEND="lume"' > "$W/fe-lume"
echo 'FRONTEND="retroarch"' > "$W/fe-ra"
bootrun() {  # frontend.conf wait
	FRONTEND_CONF=$1 WAIT=$2 FIRST_FRAME=$W/ff PLAYLISTS=$W/gen LISTS_DIR=$W/none \
		DONE=$W/done busybox sh "$PB"
}
rm -f "$W/ff" "$W/made"
echo old > "$W/done"
bootrun "$W/fe-lume" 20 &
sleep 1.5
check "boot run: nothing is made before the first frame" '[ ! -e "$W/made" ] && [ ! -e "$W/done" ]'
echo 7.5 > "$W/ff"
wait
check "boot run: made once after the first frame, then done" '[ "$(cat "$W/made")" = made ] && [ -e "$W/done" ]'
rm -f "$W/ff" "$W/made" "$W/done"
bootrun "$W/fe-lume" 1
check "boot run: a launcher that never draws does not stop the lists" '[ -e "$W/made" ] && [ -e "$W/done" ]'
rm -f "$W/made" "$W/done"
bootrun "$W/fe-ra" 60 &
sleep 1
check "boot run: with RetroArch as the frontend it does not wait" '[ -e "$W/made" ] && [ -e "$W/done" ]'
wait

### a game is open (emulator-code-tuning 7.10): the lists wait for its lock, between two of them
L=$W/game-lock
rm -rf "$O" && mkdir -p "$O"
$GEN -c "$CAT" -r "$R" -o "$O" -a x86_64 >/dev/null
ls "$O" > "$W/all"
rm -f "$O"/*.lpl
: > "$L"
flock -s "$L" sleep 3 &
sleep 0.5
GAME_LOCK=$L $GEN -c "$CAT" -r "$R" -o "$O" -a x86_64 > "$W/out" &
gen=$!
sleep 1
check "game open: no list is made, nothing half made" '[ -z "$(ls "$O")" ] && kill -0 $gen'
wait $gen
check "game over: every list is made" '[ -s "$W/all" ] && [ "$(ls "$O")" = "$(cat "$W/all")" ] && grep -qx "lume: playlists wait: a game is open" "$W/out"'
wait
rm -f "$L" "$O"/*.lpl
GAME_LOCK=$L $GEN -c "$CAT" -r "$R" -o "$O" -a x86_64 > "$W/out"
check "no lock file: it does not wait and makes none" '[ "$(ls "$O")" = "$(cat "$W/all")" ] && [ ! -e "$L" ] && ! grep -q wait "$W/out"'

rm -rf "$W"
echo "failures: $FAILS"
[ $FAILS -eq 0 ]
