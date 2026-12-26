#!/bin/sh
# game-integrity-effects 2.2: build the pinned Stella twice, as upstream and with the Lume patches,
# and run tests/stella/stella_test.c on the pair. Run inside the builder image, with the repository
# at /repo and the folder of the pinned tarballs at DIST (default .cache/distfiles):
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/stella/run_tests.sh
#
# Both builds get the same extra entry in the property table: the MD5 of a cartridge that the test
# makes, marked for phosphor. It takes the place of the entry before it, so the table stays sorted.
# STELLA_TIME=1 also measures the CPU time of a frame.
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

aport=$REPO/aports/libretro-stella
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$aport/APKBUILD")
mkdir "$work/upstream" "$work/lume"
for build in upstream lume; do
	tar -xzf "$DIST/libretro-stella-$commit.tar.gz" -C "$work/$build" --strip-components=1
done
for p in "$aport"/*.patch; do
	patch -s -F0 -d "$work/lume" -p1 < "$p"
done
gcc -std=gnu99 -O2 -g -Wall -Wextra -I"$work/lume/src/os/libretro" -o "$work/stella_test" \
	"$REPO/tests/stella/stella_test.c"

"$work/stella_test" marked-rom > "$work/marked.a26"
md5=$(md5sum "$work/marked.a26" | cut -d' ' -f1)
for build in upstream lume; do
	table=$work/$build/src/emucore/DefProps.hxx
	awk -v md5="$md5" '
		/^  \{ "[0-9a-f]+"/ && substr($2, 2, 32) < md5 { place = NR }
		{ line[NR] = $0 }
		END {
			empty = ""
			for (n = 0; n < 22; n++) empty = empty " \"\","
			line[place] = "  { \"" md5 "\", \"\", \"\", \"LUME TEST\"," empty " \"\", \"YES\", \"\", \"\" },"
			for (n = 1; n <= NR; n++) print line[n]
		}' "$table" > "$work/table"
	cp "$work/table" "$table"
	make -C "$work/$build/src/os/libretro" -f Makefile -j"${JOBS:-4}" > "$work/build.log" 2>&1 ||
		{ tail -n 40 "$work/build.log"; exit 1; }
	cp "$work/$build/src/os/libretro/stella_libretro.so" "$work/$build.so"
done

status=0
"$work/stella_test" run "$work/upstream.so" "$work/lume.so" || status=1

if [ -n "${STELLA_TIME:-}" ]; then
	echo "CPU time of a frame, best of 9 (microseconds)"
	for setup in "upstream off moving" "lume off moving" "lume auto moving" "lume off flashing" "lume auto flashing" \
			"upstream off alternating" "lume off alternating" "lume auto alternating" "lume on alternating"; do
		: > "$work/time.$(echo "$setup" | tr ' ' -)"
	done
	for turn in 1 2 3 4 5 6 7 8 9; do
		for f in "$work"/time.*; do
			set -- $(echo "${f##*/time.}" | tr - ' ')
			"$work/stella_test" time "$work/$1.so" "$2" "$3" 2>> "$f" > /dev/null
		done
	done
	for f in "$work"/time.*; do
		echo "$(sort -n "$f" | head -n 1) ${f##*/time.}"
	done
fi
exit $status
