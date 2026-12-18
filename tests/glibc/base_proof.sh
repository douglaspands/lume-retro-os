#!/bin/sh
# psp-n64-portmaster 3.5: proof of a built glibc base without the console.
# Runs inside an Alpine container of the console's architecture (qemu-user), with the
# extracted base mounted read-only at /opt/lume-glibc and a PortMaster glibc binary mounted
# somewhere. It lays the base out the way lume-glibc does (the loader, /lib/<triplet>,
# /usr/lib/<triplet> and /etc/ld.so.cache pointing into the base), then checks that the binary
# resolves every library in the base (LD_TRACE_LOADED_OBJECTS=1) and that musl programs of
# the same root still run.
#
# Usage (from the repository root, after `lume build-glibc --arch <debarch>` and unsquashfs of
# .cache/glibc/<debarch>/glibc-<debarch>.squashfs into DIR):
#   podman run --rm --platform linux/arm64 -v DIR:/opt/lume-glibc:ro -v PORT:/port:ro \
#     -v tests/glibc:/t:ro alpine:3.25 sh /t/base_proof.sh aarch64-linux-gnu \
#     ld-linux-aarch64.so.1 /port/<binary>
#   (armhf: --platform linux/arm/v7, arm-linux-gnueabihf, ld-linux-armhf.so.3)
set -eu
t=$1; loader=$2; bin=$3
base=/opt/lume-glibc
ln -s "$base/usr/lib/$t/$loader" "/lib/$loader"
ln -s "$base/usr/lib/$t" "/lib/$t"
mkdir -p /usr/lib
ln -s "$base/usr/lib/$t" "/usr/lib/$t"
ln -sf "$base/etc/ld.so.cache" /etc/ld.so.cache
echo "== base VERSION: $(cat $base/VERSION)"
echo "== libraries of the port binary (LD_TRACE_LOADED_OBJECTS=1)"
out=$(LD_TRACE_LOADED_OBJECTS=1 "$bin" 2>&1) || true
echo "$out"
missing=$(echo "$out" | grep -c "not found" || true)
outside=$(echo "$out" | grep "=> /" | grep -v "=> $base/" | grep -v "=> /lib/$t/" | grep -v "=> /usr/lib/$t/" || true)
echo "== not found: $missing"
echo "== resolved outside the base: ${outside:-none}"
echo "== musl in the same root"
apk add -q bash >/dev/null
bash -c 'echo "bash $BASH_VERSION (musl) runs"'
busybox sh -c 'echo "busybox sh runs"'
# the trace must really have run through the base's loader (a binary that cannot execute
# prints nothing and would otherwise pass)
ran=no
echo "$out" | grep -q "libc.so.6 => $base/" && ran=yes
echo "== trace ran through the base loader: $ran"
[ "$ran" = yes ] && [ "$missing" -eq 0 ] && [ -z "$outside" ] && echo "PROOF PASS" || { echo "PROOF FAIL"; exit 1; }
