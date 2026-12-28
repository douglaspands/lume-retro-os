#!/bin/sh
# tamagotchi-core (D3, D4, D5, D8): build the pinned core with the Lume patches, as the aport does, and
# run its tests: the processor of the Paradise family, one instruction at a time and with its jumps
# (cargo test); the fast loops of the classic models and of the Connection (fast_test.c, conn_test.c); the pet kept and living the time
# away (keep_test.c), on the core and on a build with the sanitizers. About three minutes. In two steps,
# with the repository at /repo, as no image has both cargo and patch: the builder makes the source
# tree in an empty folder, the Rust image builds and tests it. The pinned sources come from
# .cache/distfiles or from DISTFILES:
#   podman run --rm --network=none -v "$PWD":/repo:ro -v "$PWD/cache/tmp/tama-tree":/tree \
#     localhost/lume-builder:3.25-x86_64 sh /repo/tests/tamagotchi/run_tests.sh tree
#   podman run --rm --network=none -v "$PWD":/repo:ro -v "$PWD/cache/tmp/tama-tree":/tree:ro \
#     docker.io/library/rust:1.96-slim-trixie sh /repo/tests/tamagotchi/run_tests.sh
# With PROGRAM (a dump of a Paradise) and KEY (its key), also same_machine.rs: the fast paths against
# the original interpreter on that program, for FRAMES frames (3000).
set -eu
REPO=${REPO:-/repo}
DISTFILES=${DISTFILES:-$REPO/.cache/distfiles}
APORT=$REPO/aports/libretro-tamagotchi
if [ "${1:-}" != tree ]; then
	work=$(mktemp -d)
	trap 'rm -rf "$work"' EXIT
	cp -r /tree/. "$work/"
else
work=/tree
rm -rf "${work:?}"/*
srcdir=$work
CARCH=x86_64
default_prepare() {
	for p in "$APORT"/*.patch; do
		patch -s -F0 -d "$builddir" -p1 < "$p"
	done
}
. "$APORT/APKBUILD"
for f in $source; do
	case $f in *::*) f=${f%%::*} ;; https://*) f=${f##*/} ;; *) cp "$APORT/$f" "$work/" && continue ;; esac
	cp "$DISTFILES/$f" "$work/"
	case $f in *.tar.gz) tar -xzf "$work/$f" -C "$work" ;; esac
done
(cd "$work" && echo "$sha512sums" | grep . | sha512sum -c - > "$work/sums" 2>&1) || { cat "$work/sums"; exit 1; }
prepare
cp "$REPO/tests/tamagotchi/same_machine.rs" "$builddir/paradise/examples/" 2> /dev/null \
	|| { mkdir "$builddir/paradise/examples" && cp "$REPO/tests/tamagotchi/same_machine.rs" "$builddir/paradise/examples/"; }
mv "$builddir" "$work/core"
exit 0
fi
builddir=$work/core

cd "$builddir/paradise"
cargo test --release --offline --lib cpu:: > "$work/cargo.log" 2>&1 || { grep -v '^warning' "$work/cargo.log" | tail -n 40; exit 1; }
grep '^test ' "$work/cargo.log" | sed 's/^test \(.*\) \.\.\. ok$/ok   \1/'
cargo build --release --offline > "$work/cargo.log" 2>&1 || { tail -n 40 "$work/cargo.log"; exit 1; }
if [ -n "${PROGRAM:-}" ]; then
	cargo run --release --offline --example same_machine "$PROGRAM" "$KEY" "${FRAMES:-3000}" 2> "$work/cargo.log" \
		|| { tail -n 5 "$work/cargo.log"; exit 1; }
fi

cd "$builddir"
sources=$(sed -n 's/^SOURCES := //p' Makefile)
build_core() { # flags, output
	gcc -O2 -g $1 -fPIC -std=c99 -Wall -Wno-unused-function -Wno-format-truncation -D_POSIX_C_SOURCE=200809L -Iinclude -Isrc -Ideps/tamalib \
		-shared -Wl,--version-script=link.T $sources paradise/target/release/libtama_paradise.a -o "$2" \
		-lpthread -ldl -lm 2> "$work/cc.log" || { tail -n 40 "$work/cc.log"; exit 1; }
	grep -A6 -E '(core\.c|lume_[a-z]+\.h).*(warning|error)' "$work/cc.log" || true
}
pet_test() { # flags, output
	gcc -O1 -g -Wall -Wextra -Werror $1 -rdynamic -Iinclude -o "$2" "$REPO/tests/tamagotchi/keep_test.c" -ldl
}
san="-fsanitize=address,undefined -fno-sanitize-recover=address"

gcc -O2 -w $san -Ideps/tamalib -o "$work/fast_test" "$REPO/tests/tamagotchi/fast_test.c"
"$work/fast_test"

gcc -O2 -w $san -Isrc -o "$work/conn_test" "$REPO/tests/tamagotchi/conn_test.c" src/m6502.c
"$work/conn_test" 150

gcc -O2 -Wall -Wextra -Werror $san -Isrc -o "$work/dial_test" "$REPO/tests/tamagotchi/dial_test.c" -lm
"$work/dial_test"

build_core "" "$work/core.so"
pet_test "" "$work/keep_test"
"$work/keep_test" "$work/core.so" 2> "$work/err" || { tail "$work/err"; exit 1; }

build_core "$san" "$work/core_san.so"
pet_test "$san" "$work/keep_san"
status=0
KEEP_QUICK=1 ASAN_OPTIONS=detect_leaks=0 "$work/keep_san" "$work/core_san.so" > "$work/san.out" 2> "$work/san.err" || status=1
grep -v '^ok ' "$work/san.out" || true
! grep -A8 -E 'runtime error|ERROR: AddressSanitizer' "$work/san.err" || status=1
[ $status = 0 ] || tail -n 25 "$work/san.err"
echo "with the sanitizers: status $status"
exit $status
