#!/bin/sh
# game-integrity-effects 1.1: chosen games of the systems whose core already has the effect, with it
# off and on in the same play (player.effect of effects_host). Run inside the builder image:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z -v <roms>:/roms:ro -v <cache folder>:/out:z \
#     -v <list of names>:/list:ro localhost/lume-builder:3.25-x86_64 sh /repo/tests/effects/measure_effects.sh
# /list has the name of one game a line, without the extension. The results have an order number, and
# OUT/names.tsv says which game it is: private, keep OUT under cache/.
# The WonderSwan runs twice: its 75 frames a second, and the 60 of wswan_60hz_mode (-60).
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
ROMS=${ROMS:-/roms}
OUT=${OUT:-/out}
LIST=${LIST:-/list}
SYSTEMS=${SYSTEMS:-gamegear ngp ngpc wonderswan msx}
SEEDS=${SEEDS:-1 2}
FRAMES=${FRAMES:-36000}
JOBS=${JOBS:-2}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. "$REPO/tests/effects/build_cores.sh"

build_snes	# for its libretro.h
build_host
for system in $SYSTEMS; do
	case $system in
	ngpc) [ -n "${ngpc_core:-}" ] || build_ngp ;;
	*) build_"$system" ;;
	esac
done

: > "$work/jobs"
[ -n "${ONLY:-}" ] || : > "$OUT/names.tsv"
for system in $SYSTEMS; do
	mkdir -p "$OUT/$system" "$work/$system"
	eval "core=\$${system}_core"
	case $system in
	gamegear) options="player.effect=genesis_plus_gx_lcd_filter:disabled:blend:enabled:steady" ;;
	ngp | ngpc) options="player.effect=ngp_lcd_ghosting:disabled:enabled:steady" ;;
	wonderswan) options="player.effect=wswan_lcd_ghosting:disabled:enabled:steady" ;;
	msx) options="player.effect=bluemsx_tv_persistence:disabled:enabled:steady player.system=$msx_system" ;;
	esac
	number=0
	while IFS= read -r name; do
		[ -f "$ROMS/$system/$name.zip" ] || continue
		number=$((number + 1))
		id=$(printf %03d $number)
		[ -n "${ONLY:-}" ] || printf '%s\t%s\t%s\n' "$system" "$id" "$name" >> "$OUT/names.tsv"
		case " ${ONLY:-$system-$id} " in *" $system-$id "*) ;; *) continue ;; esac
		mkdir "$work/$system/$id"
		unzip -q "$ROMS/$system/$name.zip" -d "$work/$system/$id"
		file=$(find "$work/$system/$id" -type f | head -n 1)
		plain=$work/$system/$id/game.${file##*.}
		mv "$file" "$plain"
		player=$(cat "$OUT/players/$system-$id" 2>/dev/null || true)
		for seed in $SEEDS; do
			line="$seed $FRAMES $options${player:+ $player}"
			if [ "$system" = wonderswan ]; then
				echo "$core $plain $OUT/$system/$id-s$seed $line wswan_60hz_mode=disabled" >> "$work/jobs"
				mkdir -p "$OUT/$system-60"
				echo "$core $plain $OUT/$system-60/$id-s$seed $line wswan_60hz_mode=enabled" >> "$work/jobs"
			else
				echo "$core $plain $OUT/$system/$id-s$seed $line" >> "$work/jobs"
			fi
		done
	done < "$LIST"
done
nice xargs -P "$JOBS" -L 1 "$work/effects_host" < "$work/jobs" || echo "some games failed"
