#!/bin/sh
# tamagotchi-core 1.1 (D3, D4, D5): build the pinned TamaLIBretro with the Lume patches, as the aport
# does, and run tests/tamagotchi/keep_test.c on it and on a build with the sanitizers (about a
# minute). Run inside the builder image, with the repository at /repo; the pinned tarballs come from
# .cache/distfiles or from DISTFILES:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/tamagotchi/run_tests.sh
set -eu
REPO=${REPO:-/repo}
DISTFILES=${DISTFILES:-$REPO/.cache/distfiles}
APORT=$REPO/aports/libretro-tamalibretro
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

srcdir=$work
default_prepare() {
	for p in "$APORT"/*.patch; do
		patch -s -F0 -d "$builddir" -p1 < "$p"
	done
}
. "$APORT/APKBUILD"
for f in $source; do
	case $f in *::*) f=${f%%::*} && cp "$DISTFILES/$f" "$work/" && tar -xzf "$work/$f" -C "$work" ;; *) cp "$APORT/$f" "$work/" ;; esac
done
(cd "$work" && echo "$sha512sums" | grep . | sha512sum -c - > "$work/sums" 2>&1) || { cat "$work/sums"; exit 1; }
prepare
cp -r "$builddir" "$work/sanitized"
cd "$builddir"
build > "$work/build.log" 2>&1 || { cat "$work/build.log"; exit 1; }
grep -A6 -E '(main|cpu)\.c.*warning:' "$work/build.log" || true

pet_test() { # flags, output
	gcc -O1 -g -Wall -Wextra -Werror $1 -rdynamic -I"$builddir/libretro-common/include" -o "$2" \
		"$REPO/tests/tamagotchi/keep_test.c"
}
pet_test "" "$work/keep_test"
"$work/keep_test" "$builddir/tamalibretro_libretro.so" 2> "$work/err" || { tail "$work/err"; exit 1; }

gcc -O2 -w -fsanitize=address,undefined -fno-sanitize-recover=address -I"$builddir" -I"$builddir/tamalib" \
	-o "$work/fast_test" "$REPO/tests/tamagotchi/fast_test.c"
"$work/fast_test"

san="-fsanitize=address,undefined -fno-sanitize-recover=address"
make -C "$work/sanitized" platform=unix GIT_VERSION='" test"' CC="gcc $san" CXX="g++ $san" > "$work/san.log" 2>&1 \
	|| { cat "$work/san.log"; exit 1; }
pet_test "$san" "$work/keep_san"
status=0
KEEP_QUICK=1 "$work/keep_san" "$work/sanitized/tamalibretro_libretro.so" > "$work/san.out" 2> "$work/san.err" || status=1
grep -v '^ok ' "$work/san.out" || true
! grep -A8 -E 'runtime error|ERROR: AddressSanitizer' "$work/san.err" || status=1
echo "with the sanitizers: status $status"
exit $status
