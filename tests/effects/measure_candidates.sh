#!/bin/sh
# game-integrity-effects 1.2: chosen games of the systems whose core has no such effect, and what a mix
# of the last two pictures would do to them (player.mix of effects_host). Run inside the builder image:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z -v <roms>:/roms:ro -v <cache folder>:/out:z \
#     -v <list>:/list:ro localhost/lume-builder:3.25-x86_64 sh /repo/tests/effects/measure_candidates.sh
# /list has one game a line: system, a tab, and the file in /roms/<system>/ (the BIOS that a board
# asks for goes in the same folder). The results have an order number, and OUT/names.tsv says which
# game it is: private, keep OUT under cache/. The cores built stay in OUT/cores for the next run.
# OUT/players/<system>-<number>: the options player.* of a game that does not get into play.
# ONLY="cps2-001 ..." runs these alone; TAG=-x goes after the name of the system in the results;
# OPTIONS="option=value ..." goes to every core.
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
ROMS=${ROMS:-/roms}
OUT=${OUT:-/out}
LIST=${LIST:-/list}
SYSTEMS=${SYSTEMS:-cps1 cps2 neogeo pcengine mastersystem psx}
SEEDS=${SEEDS:-1 2}
FRAMES=${FRAMES:-21600}
JOBS=${JOBS:-4}
TAG=${TAG:-}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. "$REPO/tests/effects/build_cores.sh"

need() {	# need <name of the core>: builds it once
	[ ! -f "$OUT/cores/$1.so" ] || return 0
	build_"$1"
	eval "cp \"\$${1}_core\" \"$OUT/cores/$1.so\""
}

mkdir -p "$OUT/cores"
build_snes	# for its libretro.h
build_host
: > "$work/jobs"
[ -n "${ONLY:-}" ] || : > "$OUT/names.tsv"
for system in $SYSTEMS; do
	mkdir -p "$OUT/$system$TAG" "$work/$system"
	case $system in
	cps1 | cps2 | neogeo)	# Select is the coin
		core=fbalpha
		options="player.mash=SELECT,START,A,B player.keys=A,B,X,Y,A,B,-,- player.system=$ROMS/$system"
		;;
	pcengine) core=pcengine options="player.mash=START,A,START,B player.keys=A,B,A,B,-,-" ;;
	mastersystem) core=megadrive options="player.mash=START,A,B player.keys=A,B,A,B,-,-" ;;
	psx) core=psx options="player.mash=START,B,-,A,B,- player.keys=B,A,Y,X,B,Y,-,-" ;;
	esac
	need $core
	number=0
	while IFS='	' read -r of file; do
		[ "$of" = "$system" ] || continue
		number=$((number + 1))
		id=$(printf %03d $number)
		[ -n "${ONLY:-}" ] || printf '%s\t%s\t%s\n' "$system" "$id" "$file" >> "$OUT/names.tsv"
		case " ${ONLY:-$system-$id} " in *" $system-$id "*) ;; *) continue ;; esac
		game=$ROMS/$system/$file
		[ -f "$game" ] || { echo "$system-$id is missing"; exit 1; }
		case $core:$file in
		fbalpha:*) ;;		# the name of the set tells the board
		*.zip)
			mkdir "$work/$system/$id"
			unzip -q "$game" -d "$work/$system/$id"
			file=$(find "$work/$system/$id" -type f | head -n 1)
			game=$work/$system/$id/game.${file##*.}
			mv "$file" "$game"
			;;
		*)
			ln -s "$game" "$work/$system/$id.${file##*.}"
			game=$work/$system/$id.${file##*.}
			;;
		esac
		player=$(cat "$OUT/players/$system-$id" 2>/dev/null || true)
		for seed in $SEEDS; do
			# the last value of an option is the one that counts
			echo "$OUT/cores/$core.so $game $OUT/$system$TAG/$id-s$seed $seed $FRAMES player.mix=1 $options${OPTIONS:+ $OPTIONS}${player:+ $player}" >> "$work/jobs"
		done
	done < "$LIST"
done
# A game that crashes its core must not stop the others: xargs gives up when a command dies of a signal
cat > "$work/one" <<'EOF'
#!/bin/sh
"${0%/*}/effects_host" "$@" || echo "failed with $?: $3"
EOF
chmod +x "$work/one"
nice xargs -P "$JOBS" -L 1 "$work/one" < "$work/jobs"
