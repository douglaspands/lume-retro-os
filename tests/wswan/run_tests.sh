#!/bin/sh
# wonderswan-core 1.1 and 1.2, neogeo-pocket-core 4.3: check the build of the pinned Beetle
# WonderSwan source with the Lume patches applied, run the upstream's own tests on it and then
# tests/wswan/orientation_test.c and link_test.c (about a minute in all). Run inside the builder
# image, with the repository at /repo; the pinned tarball comes from .cache/distfiles or from TARBALL:
#   podman run --rm --network=none -v "$PWD":/repo:ro,z localhost/lume-builder:3.25-x86_64 \
#     sh /repo/tests/wswan/run_tests.sh
# With UNPATCHED=1, orientation_test runs on the core without the Lume patches and has to fail.
# With MEASURE=1, only the table of the two modes of the cable (design D6) is made.
# In a builder image of another CPU, link_test leaves out what runs against the clock: the two
# consoles in real time and the cost. QEMU is too slow for them.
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
	case $p in */0002-*) cp -r "$src" "$work/before" ;; esac
	patch -s -F0 -d "$src" -p1 < "$p"
done
cp -r "$src" "$work/sanitized"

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

# For the cable: the core without its patch, with the flags of the build it is compared to, and one
# with the sanitizers
core=$src/mednafen_wswan_libretro.so
CFLAGS="-Os -flto=auto" LDFLAGS="-flto=auto" make -s -C "$work/before" platform=unix \
	GIT_VERSION="\" $(echo "$commit" | cut -c1-7)\"" -j4 > "$work/before.log" 2>&1 \
	|| { cat "$work/before.log"; exit 1; }
shared=$REPO/aports/_lume_shared/serial-link
link_test() { # flags, output
	gcc -std=gnu11 -g -Wall -Wextra -Werror $1 -I"$src/libretro-common/include" -I"$shared" -o "$2" \
		"$REPO/tests/wswan/link_test.c" "$shared/lume_serial_link.c"
}
link_test -O1 "$work/link_test"
mkdir "$work/run"
if [ -n "${MEASURE:-}" ]; then
	"$work/link_test" --measure "$core" "$work/before/mednafen_wswan_libretro.so" 2> /dev/null
	exit
fi

status=0
# These frontends have no netpacket interface, and the core says so on every load
make -s -C "$src/test" check > "$work/upstream.log" 2> "$work/upstream.err" || status=1
grep -v '^\[mednafen_wswan\] link: ' "$work/upstream.err" || true
grep -v '^ok ' "$work/upstream.log" || true
echo "upstream tests: $(grep -c '^ok ' "$work/upstream.log") ok, status $status"

gcc -std=gnu99 -O1 -g -Wall -Wextra -I"$src/libretro-common/include" -o "$work/orientation_test" \
	"$REPO/tests/wswan/orientation_test.c"
[ -z "${UNPATCHED:-}" ] || core=$work/upstream/mednafen_wswan_libretro.so
"$work/orientation_test" "$core" "$work/upstream/mednafen_wswan_libretro.so" 2> "$work/orientation.err" \
	|| status=1
grep -v '^\[mednafen_wswan\] link: ' "$work/orientation.err" || true
[ -z "${UNPATCHED:-}" ] || exit $status

if [ "$(uname -m)" != x86_64 ]; then
	"$work/link_test" --fuzz "$core" "$work/run" 2> "$work/link.log" \
		|| { status=1; tail -n 40 "$work/link.log"; }
else
	"$work/link_test" "$core" "$work/before/mednafen_wswan_libretro.so" "$work/run" 2> "$work/link.log" \
		|| { status=1; tail -n 40 "$work/link.log"; }
	san="-fsanitize=address,undefined -fno-sanitize-recover=address"
	CFLAGS="$san" LDFLAGS="$san" make -s -C "$work/sanitized" platform=unix GIT_VERSION='" test"' -j4 \
		> "$work/san.log" 2>&1 || { cat "$work/san.log"; exit 1; }
	link_test "-O1 $san" "$work/link_san"
	"$work/link_san" --fuzz "$work/sanitized/mednafen_wswan_libretro.so" "$work/run" 2> "$work/link.log" \
		|| status=1
	! grep -A8 -E 'runtime error|ERROR: AddressSanitizer' "$work/link.log" || status=1
fi
exit $status
