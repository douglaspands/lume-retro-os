#!/bin/sh
# game-integrity-effects 2.8: the arcade core joins what is drawn on every other frame. Tests
# lume_alternate.h alone, and that the libretro files of the pinned core compile with the patch. Run
# inside the builder image, with the repository at /repo and the folder of the pinned tarballs at DIST
# (default .cache/distfiles):
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/alternate/run_tests.sh
# BENCH=1: also the time of a frame.
set -eu
REPO=${REPO:-/repo}
DIST=${DIST:-$REPO/.cache/distfiles}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=libretro-fbalpha2012
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$REPO/aports/$name/APKBUILD")
tar -xzf "$DIST/$name-$commit.tar.gz" -C "$work" --strip-components=1
trunk=$work/svn-current/trunk
for p in "$REPO/aports/_lume_patches/$name"/*.patch; do
	patch -s -F0 -d "$trunk" -p1 < "$p"
done
echo "ok   the patches apply without fuzz"
gcc -std=gnu99 -O2 -g -Wall -Wextra -I"$trunk/src/burner/libretro" -o "$work/test" "$REPO/tests/alternate/alternate_test.c"
"$work/test"
[ -z "${BENCH:-}" ] || "$work/test" bench
for f in libretro retro_common; do
	make -C "$trunk" -f makefile.libretro CXXFLAGS="-Wno-error=format-security" "src/burner/libretro/$f.o" > "$work/log" 2>&1 ||
		{ tail -n 40 "$work/log"; exit 1; }
done
echo "ok   the libretro files of the core compile"
