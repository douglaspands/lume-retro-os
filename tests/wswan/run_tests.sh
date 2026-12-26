#!/bin/sh
# wonderswan-core 1.1 and 1.2: check the build of the pinned Beetle WonderSwan source with the Lume
# patches applied, run the upstream's own tests on it and then tests/wswan/orientation_test.c. Run
# inside the builder image, with the repository at /repo; the pinned tarball comes from
# .cache/distfiles or from TARBALL:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/wswan/run_tests.sh
# With UNPATCHED=1, orientation_test runs on the core without the Lume patches and has to fail.
set -eu
REPO=${REPO:-/repo}
APORT=$REPO/aports/libretro-mednafen-wswan
commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$APORT/APKBUILD")
name=libretro-mednafen-wswan-$commit.tar.gz
tarball=${TARBALL:-$REPO/.cache/distfiles/$name}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cp "$tarball" "$work/$name"
(cd "$work" && grep "  $name\$" "$APORT/APKBUILD" | sha512sum -c -)
tar -xzf "$work/$name" -C "$work"
src=$work/beetle-wswan-libretro-$commit
cp -r "$src" "$work/upstream"
make -s -C "$work/upstream" platform=unix GIT_VERSION='" test"' -j4 > "$work/plain.log" 2>&1 \
	|| { cat "$work/plain.log"; exit 1; }
for p in "$APORT"/*.patch; do
	patch -s -F0 -d "$src" -p1 < "$p"
done

# The build() of the aport, with flags of the environment that stand for the distro and the CPU
# ones: they reach every compiler line and the link line, and the last -O of each is -O2.
(
	export CFLAGS="-Os -DLUME_CPU_FLAG -flto=auto" LDFLAGS="-DLUME_CPU_FLAG -flto=auto"
	srcdir=$work
	. "$APORT/APKBUILD"
	cd "$src"
	build > "$work/build.log" 2>&1 || { cat "$work/build.log"; exit 1; }
)
grep -i -A6 'warning:' "$work/build.log" || true
awk '
	/ -c -o | -o mednafen_wswan_libretro/ {
		if (/ -c -o /) compiled++; else linked++
		level = ""
		for (i = 1; i <= NF; i++) if ($i ~ /^-O/) level = $i
		if (!/-DLUME_CPU_FLAG/ || !/-flto=auto/ || (/ -c -o / && level != "-O2")) {
			print "FAIL flags: " $0; bad = 1
		}
	}
	END {
		if (compiled < 12 || linked != 1) { print "FAIL " compiled " compiler lines, " linked " links"; bad = 1 }
		if (!bad) print "flags: " compiled " compiler lines at -O2 and the link line"
		exit bad
	}' "$work/build.log"
[ "$(find "$src" -name '*libretro.so')" = "$src/mednafen_wswan_libretro.so" ]

status=0
make -s -C "$src/test" check > "$work/upstream.log" 2>&1 || status=1
grep -v '^ok ' "$work/upstream.log" || true
echo "upstream tests: $(grep -c '^ok ' "$work/upstream.log") ok, status $status"

gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/orientation_test" \
	"$REPO/tests/wswan/orientation_test.c"
core=$src/mednafen_wswan_libretro.so
[ -z "${UNPATCHED:-}" ] || core=$work/upstream/mednafen_wswan_libretro.so
"$work/orientation_test" "$core" "$work/upstream/mednafen_wswan_libretro.so" || status=1
exit $status
