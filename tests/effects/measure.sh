#!/bin/sh
# game-integrity-effects 1.1: play every game of a folder with the cores of the image and count the
# screen effects. Run inside the builder image; the results have no name, only an order number, and
# still are private (pictures of games): keep OUT under cache/.
#   podman run --rm --network=none -v "$PWD":/repo:ro,z -v <roms>:/roms:ro -v <cache folder>:/out:z \
#     localhost/lume-builder:3.25-x86_64 sh /repo/tests/effects/measure.sh
# A game that does not get into play by itself: its options player.* of effects_host in one line, in
# OUT/players/<system>-<number>. ONLY=001 measures one number.
# The filter of the dithering is off: what is counted is what the game draws.
# ROMs in /roms/{nes,snes,megadrive}/*.zip or loose. SYSTEMS, SEEDS, FRAMES and JOBS change the run.
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
ROMS=${ROMS:-/roms}
OUT=${OUT:-/out}
SYSTEMS=${SYSTEMS:-nes snes megadrive}
SEEDS=${SEEDS:-1 2}
FRAMES=${FRAMES:-28800}
JOBS=${JOBS:-3}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. "$REPO/tests/effects/build_cores.sh"

build_snes
build_host
build_nes
build_megadrive

: > "$work/jobs"
for system in $SYSTEMS; do
	mkdir -p "$OUT/$system" "$work/$system"
	eval "core=\$${system}_core"
	number=0
	for game in "$ROMS/$system"/*; do
		case "$game" in
		*.zip) ;;
		*.nes | *.sfc | *.smc | *.md | *.gen | *.bin | *.smd) ;;
		*) continue ;;
		esac
		number=$((number + 1))
		id=$(printf %03d $number)
		case " ${ONLY:-$id} " in *" $id "*) ;; *) continue ;; esac
		mkdir "$work/$system/$id"
		case "$game" in
		*.zip) unzip -q "$game" -d "$work/$system/$id" ;;
		*) cp "$game" "$work/$system/$id/" ;;
		esac
		file=$(find "$work/$system/$id" -type f | head -n 1)
		plain=$work/$system/$id/game.${file##*.}
		mv "$file" "$plain"
		player=$(cat "$OUT/players/$system-$id" 2>/dev/null || true)
		for seed in $SEEDS; do
			echo "$core $plain $OUT/$system/$id-s$seed $seed $FRAMES genesis_plus_gx_dither_blend=disabled${player:+ $player}" >> "$work/jobs"
			# the sprites over the limit of the console too: how much of the flicker is the limit
			[ "$system" != nes ] ||
				echo "$core $plain $OUT/$system/$id-n$seed $seed $FRAMES fceumm_nospritelimit=enabled${player:+ $player}" >> "$work/jobs"
		done
	done
	echo "$system: $number games"
done
xargs -P "$JOBS" -L 1 "$work/effects_host" < "$work/jobs" || echo "some games failed"
