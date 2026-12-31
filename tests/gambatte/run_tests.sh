#!/bin/sh
# lume-link: build the pinned Gambatte source with the patches of its Lume aport and run
# tests/gambatte/link_test.c, two copies of the core on one Game Link cable, with the two screens
# at some distances from each other. Run inside the builder image, with the repository at /repo;
# the pinned tarball comes from .cache/distfiles or from TARBALL:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/gambatte/run_tests.sh
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-gambatte-lume
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
name=libretro-gambatte-lume-$commit.tar.gz
tarball=${TARBALL:-$REPO/.cache/distfiles/$name}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$tarball" "$work/$name"
(cd "$work" && grep "  $name\$" "$APORT/APKBUILD" | sha512sum -c -)
mkdir "$work/src"
tar -xzf "$work/$name" -C "$work/src" --strip-components=1
for p in "$APORT"/*.patch; do
	(cd "$APORT" && grep "  ${p##*/}\$" APKBUILD | sha512sum -c -)
	patch -s -F0 -d "$work/src" -p1 < "$p"
done
make -C "$work/src" -f Makefile.libretro platform=unix HAVE_NETWORK=1 -j"$(nproc)" > "$work/log" 2>&1 ||
	{ tail -n 30 "$work/log"; exit 1; }
gcc -O2 -Wall -Wextra -Werror -o "$work/link_test" "$REPO/tests/gambatte/link_test.c" \
	-I"$work/src/libgambatte/libretro-common/include" -ldl
failed=0
for phase in 0 5 8 11 14; do
	echo "== the second screen $phase ms after the first"
	"$work/link_test" "$work/src/gambatte_libretro.so" 700 "$phase" 2> "$work/link.log" ||
		{ failed=1; tail -n 12 "$work/link.log"; }
done
echo "== alone, trouble, and the bits of every byte"
for mode in alone trouble bits:0 bits:30 bits:60 bits:90 bits:120 bits:150 bits:180 bits:210 bits:240; do
	printf "%s: " "$mode"
	"$work/link_test" "$work/src/gambatte_libretro.so" 700 8 "$work/src/gambatte_libretro.so" "$mode" > "$work/out" 2> "$work/link.log" ||
		{ failed=1; tail -n 12 "$work/link.log"; }
	tail -n 1 "$work/out"
done
exit $failed
