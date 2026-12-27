#!/bin/sh
# tamagotchi-core (D8): the native code of the Paradise family (third_party/capybara/cpu/jit) exists only
# on the processors of the consoles, so its tests are built here for one of them and run in the image of
# that processor. In three steps, the first being the tree of run_tests.sh:
#   podman run --rm -v "$PWD":/repo:ro -v "$PWD/cache/tmp/tama-tree":/tree -v "$PWD/cache/tmp/tama-native":/out \
#     -v "$PWD/.cache/lume-cross/armv7":/cross -v "$PWD/.cache/lume-cross/armv7/apk-cache":/etc/apk/cache \
#     localhost/lume-builder:3.25-x86_64 sh /repo/tests/tamagotchi/build_native_test.sh armv7
#   podman run --rm --network=none -e PROGRAMS=3000 -v "$PWD/cache/tmp/tama-native":/out:ro \
#     localhost/lume-builder:3.25-armv7 /out/native-armv7 jit
# (random programs: every register, flag, cycle and byte that the native code leaves is that of the loop)
# and, with the dump of a Paradise and its key, the whole machine against the original interpreter:
#   podman run --rm --network=none -v ... localhost/lume-builder:3.25-armv7 /out/same-armv7 DUMP KEY FRAMES
set -eu
case $1 in
aarch64) triple=aarch64-alpine-linux-musl cpu=cortex-a35 ;;
armv7) triple=armv7-alpine-linux-musleabihf cpu=cortex-a7 ;;
*) echo "usage: build_native_test.sh aarch64|armv7" >&2; exit 1 ;;
esac
apk add -q rust cargo clang binutils-"$1" > /dev/null
version=$(apk info -v 2> /dev/null | grep '^rust-[0-9]')
ln -sfn "/cross/rust/$version/usr/lib/rustlib/$triple" "/usr/lib/rustlib/$triple"
printf '#!/bin/sh\nexec clang --target=%s --sysroot=/cross/sysroot --ld-path=/usr/bin/%s-ld "$@"\n' "$triple" "$triple" > /usr/local/bin/lume-cc
chmod +x /usr/local/bin/lume-cc
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -r /tree/. "$work/"
cd "$work/core/paradise"
export "CARGO_TARGET_$(echo "$triple" | tr a-z- A-Z_)_LINKER=lume-cc" CARGO_TARGET_DIR="$work/target"
export RUSTFLAGS="-C target-cpu=$cpu -C target-feature=+crt-static"
cargo test --release --offline --lib --no-run --target "$triple" > "$work/log" 2>&1 \
	&& cp "$(sed -n 's/.*Executable.*(\(.*\)).*/\1/p' "$work/log")" "/out/native-$1" \
	&& cargo build --release --offline --example same_machine --target "$triple" > "$work/log" 2>&1 \
	&& cp "$CARGO_TARGET_DIR/$triple/release/examples/same_machine" "/out/same-$1" \
	|| { grep -A12 '^error' "$work/log" | head -n 60; exit 1; }
