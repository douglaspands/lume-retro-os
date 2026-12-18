#!/bin/sh
# doom-core 1.3: build and run tests/prboom/language_test.c against the pinned PrBoom source
# with the Lume patch applied. Run inside the builder image, with the repository at /repo:
#   podman run --rm --network=host -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/prboom/run_language_test.sh
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-prboom
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
tarball=$REPO/.cache/distfiles/libretro-prboom-$commit.tar.gz
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

tar -xzf "$tarball" -C "$work"
src=$work/libretro-prboom-$commit
for p in "$APORT"/*.patch; do
	patch -s -d "$src" -p1 < "$p"
done
# the test includes u_zmapinfo.c; the symbols of the rest of the engine it never calls stay
# unresolved
gcc -std=gnu99 -O0 -g -w -no-pie -DHAVE_CONFIG_H -I"$src/src" -I"$src/libretro/libretro-common/include" \
	-I"$src/libretro" -o "$work/language_test" "$REPO/tests/prboom/language_test.c" \
	"$src/src/u_scanner.c" -Wl,--unresolved-symbols=ignore-all
REPO_LANGUAGE=$APORT/language.txt "$work/language_test"
