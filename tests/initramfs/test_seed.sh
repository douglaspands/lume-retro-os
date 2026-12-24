#!/bin/busybox sh
# Tests of the random seed (fast-boot 2.2, D3): lib/seed.sh of the initramfs, with a real chroot
# into a small root whose seedrng is a stand-in. The stand-in prints the messages of OpenRC
# 0.64.3 (src/seedrng/seedrng.c) and changes the files as it does; only the kernel's side (the
# credit itself) is left out. Runs in the builder container: busybox sh tests/initramfs/test_seed.sh
set -u
cd "$(dirname "$0")"
export TMPDIR=$(mktemp -d)
W=$TMPDIR
FAILS=0
ok()   { echo "PASS $1"; }
fail() { echo "FAIL $1"; FAILS=$((FAILS + 1)); }
check() { if eval "$2"; then ok "$1"; else fail "$1"; fi; }

SEED_BLOCK=$W/block SEED_KMSG=$W/kmsg SEED_LIMIT=1
. ../../initramfs/lib/seed.sh
# a container without privileges makes no device nodes
mknod() { echo "$*" > "$W/mknod"; : > "$3"; }
CID=1b534d454231515430a1b2c3d4016a00
R=$W/root
D=$R/storage/system/random/$CID

mkdir -p "$R/bin" "$R/lib" "$R/usr/lib" "$W/sys/mmcblk0/mmcblk0p2" "$W/sys/mmcblk0/device" "$W/sys/vda/vda2" "$SEED_BLOCK"
echo "$CID" > "$W/sys/mmcblk0/device/cid"
ln -s ../sys/mmcblk0/mmcblk0p2 "$SEED_BLOCK/mmcblk0p2"
ln -s ../sys/vda/vda2 "$SEED_BLOCK/vda2"
cp "$(readlink -f /bin/busybox)" "$R/bin/busybox"
cp /lib/ld-musl-* "$R/lib/"

fresh() {
	rm -rf "$R/storage" "$R/dev" "$R${SEED_PROG%/*}"
	mkdir -p "$R/storage/system" "$R/dev" "$R${SEED_PROG%/*}"
	cat > "$R$SEED_PROG" <<'EOF'
#!/bin/busybox sh
[ "$1" = --seed-dir ] && [ $# = 2 ] || exit 1
[ -e /hang ] && exec busybox sleep 30
busybox mkdir "$2" 2>/dev/null
[ -d "$2" ] || { echo " * seedrng: Unable to create seed directory: Read-only file system" >&2; exit 1; }
[ -e /dev/urandom ] ||echo " * seedrng: Unable to seed: No such file or directory" >&2
echo " * seedrng: Unable to determine pool size, falling back to 256 bits: No such file or directory" >&2
cd "$2"
if [ -e /readonly ]; then
	echo " * seedrng: Unable to remove seed after reading, so not seeding: Read-only file system" >&2
	echo " * Saving 256 bits of non-creditable seed for next boot"
	echo " * seedrng: Unable to open seed file for writing: Read-only file system" >&2
	exit 20
fi
ready=""
for f in seed.no-credit seed.credit; do
	[ -e $f ] || continue
	n=$(( $(busybox wc -c < $f) * 8 ))
	busybox rm $f
	[ $n = 0 ] && continue
	how=without
	[ $f = seed.credit ] && { how=and; [ $n -ge 256 ] && ready=1; }
	echo " * Seeding $n bits $how crediting"
done
if [ -n "$ready" ]; then
	echo " * Saving 256 bits of creditable seed for next boot"
	f=seed.credit
else
	echo " * Saving 256 bits of non-creditable seed for next boot"
	f=seed.no-credit
fi
echo $$ | busybox md5sum | busybox dd of=$f bs=32 count=1 2>/dev/null
EOF
	chmod +x "$R$SEED_PROG"
	rm -f "$R/hang" "$R/readonly"
}
# one boot; LINE is what it left in the kernel log
boot() {
	: > "$SEED_KMSG"
	seed_start "$R" "${1:-/dev/mmcblk0p2}"
	RC=$?
	wait
	LINE=$(cat "$SEED_KMSG")
}
is() { [ "$LINE" = "<5>lume: random seed: $1" ] && [ "$RC" = 0 ]; }

### a new card: no folder, no seed
fresh
boot
check "no folder: made, one line, the boot goes on" 'is "none on this card, the new one does not count yet"'
check "a seed in the folder of the card" '[ "$(ls "$D")" = seed.no-credit ]'
check "the root got its urandom before the real /dev" '[ "$(cat "$W/mknod")" = "-m 666 $R/dev/urandom c 1 9" ]'
boot
check "a seed that does not count is not credited" 'is "none on this card, the new one does not count yet"'
rm -rf "$R/storage/system"
boot
check "ROMS without system/ too" 'is "none on this card, the new one does not count yet"'

### a good seed: credited once, replaced
fresh
mkdir -p "$D"
echo 0123456789abcdef0123456789abcde > "$D/seed.credit"
cp "$D/seed.credit" "$W/old"
boot
check "good seed: credited, a new one saved" 'is "256 bits credited, new one saved"'
check "never the same seed twice" '[ -s "$D/seed.credit" ] && ! cmp -s "$D/seed.credit" "$W/old"'
boot
check "the next boot has a good seed by itself" 'is "256 bits credited, new one saved"'

### bad seeds
printf 12345 > "$D/seed.credit"
boot
check "truncated seed: only its own bits" 'is "40 bits credited, the new one does not count yet"'
rm -f "$D"/*
: > "$D/seed.credit"
boot
check "empty seed: as none" 'is "none on this card, the new one does not count yet"'
check "empty seed: gone" '[ ! -e "$D/seed.credit" ]'

### another card with a copy of the files
echo 0123456789abcdef0123456789abcde > "$D/seed.credit"
echo 99534d454231515430a1b2c3d4016a00 > "$W/sys/mmcblk0/device/cid"
boot
check "copied card: the seed of the first card is not used" 'is "none on this card, the new one does not count yet"'
echo "$CID" > "$W/sys/mmcblk0/device/cid"
boot /dev/vda2
check "disk without an id (vm): a folder of its own" '[ -e "$R/storage/system/random/card/seed.no-credit" ]'
echo "../../../bad" > "$W/sys/mmcblk0/device/cid"
check "an id that is no id never becomes a path" '[ "$(seed_card /dev/mmcblk0p2)" = card ]'
echo "$CID" > "$W/sys/mmcblk0/device/cid"

### a card that cannot be written
fresh
mkdir -p "$D"
echo 0123456789abcdef0123456789abcde > "$D/seed.credit"
touch "$R/readonly"
boot
check "read-only: the reason in one line, nothing credited" \
	'is "failed (code 20): seedrng: Unable to remove seed after reading, so not seeding: Read-only file system"'
fresh
rm -rf "$R/storage/system"
echo x > "$R/storage/system"
boot
check "folder that cannot be made: the reason in one line" \
	'is "failed (code 1): seedrng: Unable to create seed directory: Read-only file system"'

### the program
fresh
rm -f "$R$SEED_PROG"
boot
check "no seedrng: said, the boot goes on" 'is "not used: no seedrng in the root"'
fresh
echo "not a program" > "$R$SEED_PROG"
boot
check "seedrng that does not run: the boot goes on" 'case "$LINE" in "<5>lume: random seed: failed (code "*) [ "$RC" = 0 ] ;; *) false ;; esac'
fresh
touch "$R/hang"
: > "$SEED_KMSG"
t0=$(cut -d. -f1 /proc/uptime)
seed_start "$R" /dev/mmcblk0p2
check "stuck seedrng: the init does not wait" '[ $(( $(cut -d. -f1 /proc/uptime) - t0 )) -le 1 ] && [ ! -s "$SEED_KMSG" ]'
wait
LINE=$(cat "$SEED_KMSG")
check "stuck seedrng: stopped, one line" 'is "not used: seedrng stopped after 1s"'
fresh
SEED_KMSG=$W/none/kmsg seed_start "$R" /dev/mmcblk0p2
wait
check "no kernel log: the seed is still saved" '[ -s "$D/seed.no-credit" ]'

### the splash shows the console on "lume: ERROR:" lines
check "never an ERROR line" '! grep -v "^#" ../../initramfs/lib/seed.sh | grep -q ERROR'

### the init
INIT=../../initramfs/init
line_of() { grep -n "$1" "$INIT" | head -n1 | cut -d: -f1; }
check "init: once, with ROMS on its final place and before the folders" \
	'[ "$(grep -c "seed_start " "$INIT")" = 1 ] && [ "$(line_of "seed_start ")" -gt "$(line_of "mount --move /roms")" ] && [ "$(line_of "seed_start ")" -lt "$(line_of "make_folders ")" ]'
check "init: after the device tree selection (a restart of the kernel would lose the seed)" \
	'[ "$(line_of "seed_start ")" -gt "$(line_of "^select_dtb$")" ]'
check "init: before /dev leaves" '[ "$(line_of "seed_start ")" -lt "$(line_of "mount --move /dev")" ]'
check "bootlog of lume-core uses the same folder" \
	'grep -qF "\$LOGS_MOUNT/$SEED_DIR/" ../../aports/lume-core/files/usr/libexec/lume/bootlog'

rm -rf "$W"
echo "seed: $FAILS failure(s)"
[ "$FAILS" -eq 0 ]
