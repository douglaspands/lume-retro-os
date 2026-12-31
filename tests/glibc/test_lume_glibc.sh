#!/bin/bash
# lume-glibc (psp-n64-portmaster D6, task 3.3): the setuid helper that opens the glibc
# environment of a PortMaster port. Runs on the PC without root, in a user namespace
# (unshare --map-root-user --map-auto: uid 0 and uids 1..65535 mapped, so the game user 1000
# and a setuid bit owned by the namespace root both work):
#   bash tests/glibc/test_lume_glibc.sh [WORKDIR]     (default: <repo>/cache/tmp/lume-glibc-test)
#
# The helper is built with -DLUME_GLIBC_TEST_ROOT=<WORKDIR>/root, which prefixes every fixed
# path (BOOT, /lib, /etc, /opt/lume-glibc, the ports folder, the user database). A user
# namespace cannot set up loop devices nor mount squashfs, so this build mounts the extracted
# copy (<file>.d, by unsquashfs) of each squashfs read-only instead; the squashfs files
# themselves are real (mksquashfs) and are checked (magic, size, owner). Exercised here: the
# argument and path refusals, the slot manifest lookup (SLOTS and SLOTS.old), the private
# namespace with the overlays and links on /lib, /usr/lib and /etc, the mounts below them
# kept, the base and the runtime read-only, the namespace marker (inside, outside, copied
# namespace), the setuid path and the drop to the game user (ids, groups, no capabilities,
# NO_NEW_PRIVS, root not regained), the environment cleaning, the Alpine libraries hidden
# from the glibc loader by overlay whiteouts with the musl loader, libc.musl and subfolders
# kept, the read-only copies at /opt/lume-musl and /etc/ld-musl-<arch>.path (glibc-port-
# isolation D1, D2; unprivileged whiteouts need Linux 5.8+), and that nothing is visible
# outside the namespace. Only the console proves the loop devices (LOOP_CONFIGURE,
# autoclear), the squashfs mounts and the real glibc loader.
set -u

check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }
FAILS=0

# expect CODE LABEL CMD...: CMD exits CODE; a refusal (CODE != 0) writes exactly one
# "lume-glibc: " line on stderr
expect() {
	local want=$1 label=$2 got
	shift 2
	"$@" >"$W/out" 2>"$W/err"
	got=$?
	if [ "$want" = 0 ]; then
		check "$label (exit 0)" '[ "$got" = 0 ]'
	else
		check "$label (exit $want)" '[ "$got" = "$want" ] && [ "$(wc -l <"$W/err")" = 1 ] && grep -q "^lume-glibc: " "$W/err"'
	fi
	[ "$got" = "$want" ] || { echo "  got $got:"; sed 's/^/  /' "$W/err"; }
}

# ---- inside the user namespace (root there) ---------------------------------------------
inner() {
	W=$1
	ROOT=$W/root
	BIN=$W/lume-glibc
	SUID=$W/suid/lume-glibc
	PORT=$ROOT/storage/roms/ports/someport
	AS_GAME="setpriv --reuid=1000 --regid=1000 --clear-groups"
	SLOTS=$ROOT/boot/ga36/SLOTS

	# The game user (1000 here) must reach the work folder, and a home folder is usually
	# closed to others: a tmpfs (only in this namespace) over the highest folder others cannot
	# cross, with the path rebuilt and the work folder bound back through an open fd.
	top=""
	d=$W
	while [ "$d" != / ]; do
		d=$(dirname "$d")
		case "$(stat -c %A "$d")" in
		*x | *t) ;;
		*) top=$d ;;
		esac
	done
	if [ -n "$top" ]; then
		exec 9<"$W"
		mount -t tmpfs -o mode=0755,size=64k tmpfs "$top"
		mkdir -p "$W"
		mount --no-canonicalize --bind /proc/self/fd/9 "$W"
		exec 9<&-
	fi

	chown 1000:1000 "$ROOT/home/game"
	chmod 0777 "$W/sync"
	chmod 4755 "$SUID"
	# a mount below /lib, as the kernel modules slot on the console
	mount -t tmpfs -o size=64k tmpfs "$ROOT/lib/modules"
	: >"$ROOT/lib/modules/kept"
	grep -v ' /proc' /proc/self/mountinfo >"$W/mounts-before"

	# ---- refusals before any namespace ----
	expect 64 "no arguments" "$BIN"
	expect 64 "run without --" "$BIN" run "$PORT" /bin/true
	expect 64 "run without a command" "$BIN" run "$PORT" --
	expect 68 "relative port folder" "$BIN" run storage/roms/ports/someport -- /bin/true
	expect 68 "port folder with .." "$BIN" run "$PORT/../someport" -- /bin/true
	expect 68 "port folder through a symlink out of ports" "$BIN" run "$ROOT/storage/roms/ports/escape" -- /bin/true
	expect 0 "a port of card 2" "$BIN" run "$ROOT/storage2/roms/ports/someport" -- /bin/true
	expect 68 "card 2: the ports folder itself" "$BIN" run "$ROOT/storage2/roms/ports" -- /bin/true
	expect 68 "card 2: another folder of it" "$BIN" run "$ROOT/storage2/roms/snes/x" -- /bin/true
	expect 68 "card 2: a link to a port of card 1" "$BIN" run "$ROOT/storage2/roms/ports/other" -- /bin/true
	expect 68 "a folder with the name of the ports folder in front" "$BIN" run "$ROOT/storage2/roms/ports-x/y" -- /bin/true
	expect 68 "port folder is a file" "$BIN" run "$ROOT/storage/roms/ports/file.sh" -- /bin/true
	expect 68 "port folder is the ports folder itself" "$BIN" run "$ROOT/storage/roms/ports" -- /bin/true
	expect 68 "port folder outside ports" "$BIN" run "$W/outside" -- /bin/true
	expect 75 "unknown runtime in run" "$BIN" run --runtime frt_9.9 "$PORT" -- /bin/true
	expect 75 "unknown runtime" "$BIN" runtime 'frt_3.5.2;rm'
	check "an invalid runtime name is not echoed" '! grep -q ";rm" "$W/err"'
	expect 76 "runtime outside a lume-glibc namespace" "$BIN" runtime frt_3.5.2
	expect 79 "runtime unprivileged and not mounted" $AS_GAME "$BIN" runtime frt_3.5.2
	expect 65 "run without setuid as game" $AS_GAME "$BIN" run "$PORT" -- /bin/true
	expect 66 "run through setuid by another user" setpriv --reuid=2000 --regid=2000 --clear-groups "$SUID" run "$PORT" -- /bin/true

	cp "$ROOT/etc/passwd" "$W/passwd.keep"
	grep -v '^game:' "$W/passwd.keep" >"$ROOT/etc/passwd"
	expect 67 "no game user" "$BIN" run "$PORT" -- /bin/true
	cp "$W/passwd.keep" "$ROOT/etc/passwd"

	cp "$SLOTS" "$W/SLOTS.keep"
	rm "$SLOTS"
	expect 70 "no slot manifest" "$BIN" run "$PORT" -- /bin/true
	grep -v '^slot glibc ' "$W/SLOTS.keep" >"$SLOTS"
	expect 70 "manifest without a glibc slot" "$BIN" run "$PORT" -- /bin/true
	sed 's/^\(slot glibc [^ ]* [^ ]* \)[0-9]*/\11234/' "$W/SLOTS.keep" >"$SLOTS"
	expect 70 "slot of another size than the manifest" "$BIN" run "$PORT" -- /bin/true
	grep -v '^end ' "$W/SLOTS.keep" >"$SLOTS"
	expect 70 "truncated manifest (no end line)" "$BIN" run "$PORT" -- /bin/true
	cp "$W/SLOTS.keep" "$ROOT/boot/ga36/SLOTS.old"
	expect 0 "truncated SLOTS falls back to SLOTS.old" "$BIN" run "$PORT" -- /bin/true
	rm "$ROOT/boot/ga36/SLOTS.old"
	sed 's/^console ga36$/console r36s/' "$W/SLOTS.keep" >"$SLOTS"
	expect 70 "manifest of another console" "$BIN" run "$PORT" -- /bin/true
	cp "$W/SLOTS.keep" "$SLOTS"
	expect 0 "run as root (namespace root) with a good manifest" "$BIN" run "$PORT" -- /bin/true

	# ---- glibc-port-isolation D2: the musl path without an Alpine .path (musl's default) ----
	expect 0 "run copies the musl path (no Alpine .path)" "$BIN" run "$PORT" -- /bin/cp "$ROOT/etc/ld-musl-x86_64.path" "$W/sync/path-default"
	printf '%s\n' "$ROOT/opt/lume-musl/lib" "$ROOT/opt/lume-musl/usr-lib" "$ROOT/usr/local/lib" >"$W/path-want"
	check "musl path without an Alpine .path: the copies, then musl's default (/lib, /usr/lib mapped)" 'cmp -s "$W/path-want" "$W/sync/path-default"'
	check "no musl path left outside" '[ ! -e "$ROOT/etc/ld-musl-x86_64.path" ]'
	# an Alpine .path with an extra folder, a duplicate and both separators
	printf '%s\n' "$ROOT/lib" "/opt/extra:$ROOT/usr/lib" "/opt/extra" >"$ROOT/etc/ld-musl-x86_64.path"
	cp "$ROOT/etc/ld-musl-x86_64.path" "$W/path-alpine"
	printf '%s\n' "$ROOT/opt/lume-musl/lib" "$ROOT/opt/lume-musl/usr-lib" /opt/extra >"$W/path-want"

	# ---- the port: setuid helper run by the game user ----
	LD_LIBRARY_PATH=/nonexistent GCONV_PATH=/nonexistent LUME_KEEP=1 \
		$AS_GAME "$SUID" run --runtime frt_3.5.2 "$PORT" -- /bin/bash "$W/probe.sh" "$ROOT" "$W/sync" "$SUID" \
		>"$W/port.out" 2>&1 &
	pid=$!
	i=0
	while [ ! -e "$W/sync/ready" ] && [ $i -lt 100 ] && kill -0 "$pid" 2>/dev/null; do
		sleep 0.1
		i=$((i + 1))
	done
	check "the port started" '[ -e "$W/sync/ready" ]'
	[ -e "$W/sync/ready" ] || sed 's/^/  /' "$W/port.out"
	R=$W/sync/report
	check "port runs as game (uid, gid)" 'grep -q "^uid=1000 gid=1000 " "$R"'
	check "port has the game groups only" 'grep -q "groups=1000 18 23 27\$" "$R"'
	check "port has no capabilities" '[ "$(grep -c "^Cap\(Inh\|Prm\|Eff\|Amb\): 0000000000000000\$" "$R")" = 4 ]'
	check "port has NO_NEW_PRIVS" 'grep -q "^NoNewPrivs: 1\$" "$R"'
	check "loader variables cleaned, the rest kept" 'grep -q "^ldpath=unset gconv=unset keep=1\$" "$R"'
	check "glibc loader linked into the base" 'grep -qx "loader=$ROOT/opt/lume-glibc/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2" "$R" && grep -qx loader_ok "$R"'
	check "base libraries at /lib/<triplet> and /usr/lib/<triplet>" 'grep -qx lib_ok "$R" && grep -qx usrlib_ok "$R"'
	check "ld.so.cache of the base at /etc/ld.so.cache" 'grep -qx cache_ok "$R"'
	check "the musl loader still there" 'grep -qx musl_ok "$R"'
	check "the mount below /lib kept" 'grep -qx modules_ok "$R"'
	check "the base is read-only" 'grep -qx base_ro "$R"'
	check "runtime mounted at ~/godot, read-only" 'grep -qx runtime_ok "$R" && grep -qx runtime_ro "$R"'
	check "runtime again from the port: already mounted" 'grep -qx "runtime_again=0" "$R"'
	check "run from inside the port cannot regain root" 'grep -qx "nested=65" "$R"'
	check "the marker is not readable by the port" 'grep -qx marker_hidden "$R"'
	check "an Alpine library and its link gone from /usr/lib" 'grep -qx usrlib_hidden "$R"'
	check "an Alpine library gone from /lib" 'grep -qx lib_hidden "$R"'
	check "ld-musl-*.so.1 and libc.musl-*.so.1 still in /lib" 'grep -qx musl_ok "$R" && grep -qx libc_musl_ok "$R"'
	check "a subfolder of /usr/lib (dri/) intact" 'grep -qx dri_ok "$R"'
	check "a file that is not a library still in /usr/lib" 'grep -qx other_ok "$R"'
	check "the Alpine libraries visible in the copies at /opt/lume-musl" 'grep -qx copies_ok "$R"'
	check "musl path: the copies first, then the Alpine .path's other folders, no duplicate" 'cmp -s "$W/path-want" "$W/sync/musl.path"'

	# outside view (this shell's namespace) while the port runs
	check "base not mounted outside" '! grep -q " $ROOT/opt/lume-glibc " /proc/self/mountinfo'
	check "base mounted inside" 'grep -q " $ROOT/opt/lume-glibc " /proc/$pid/mountinfo'
	check "no glibc names outside" '[ ! -e "$ROOT/lib/ld-linux-x86-64.so.2" ] && [ ! -e "$ROOT/etc/ld.so.cache" ] && [ ! -e "$ROOT/usr/lib/x86_64-linux-gnu" ] && [ ! -e "$ROOT/etc/.lume-glibc-ns" ]'
	check "the Alpine libraries still there outside" '[ -f "$ROOT/usr/lib/libfake.so.1" ] && [ -L "$ROOT/usr/lib/libfake.so" ] && [ -f "$ROOT/lib/libfakelib.so.2" ]'
	check "no whiteout outside" '[ -z "$(find "$ROOT/lib" "$ROOT/usr/lib" -maxdepth 1 -type c)" ]'
	check "the Alpine .path unchanged outside" 'cmp -s "$W/path-alpine" "$ROOT/etc/ld-musl-x86_64.path"'
	check "the musl copies mounted read-only, nosuid, nodev inside" 'grep -Eq " $ROOT/opt/lume-musl/lib ro,nosuid,nodev[, ]" /proc/$pid/mountinfo && grep -Eq " $ROOT/opt/lume-musl/usr-lib ro,nosuid,nodev[, ]" /proc/$pid/mountinfo'
	check "the musl copies not mounted outside" '! grep -q " $ROOT/opt/lume-musl/" /proc/self/mountinfo'

	# the helper as root inside the port's namespace (nsenter): the marker matches
	NS="nsenter --mount --target $pid"
	check "the musl copies are read-only for root too" '! $NS touch "$ROOT/opt/lume-musl/usr-lib/x" 2>/dev/null && ! $NS touch "$ROOT/opt/lume-musl/lib/x" 2>/dev/null'
	expect 69 "run inside a lume-glibc namespace" $NS "$BIN" run "$PORT" -- /bin/true
	expect 78 "runtime already mounted" $NS "$BIN" runtime frt_3.5.2
	expect 76 "runtime from a copy of the namespace" $NS unshare --mount "$BIN" runtime frt_3.5.2
	$NS umount "$ROOT/home/game/godot"
	expect 79 "runtime unprivileged after umount" $NS $AS_GAME "$BIN" runtime frt_3.5.2
	mv "$ROOT/storage/roms/ports/PortMaster/libs/frt_3.5.2.squashfs" "$W/frt.keep"
	expect 77 "runtime file missing" $NS "$BIN" runtime frt_3.5.2
	mv "$W/frt.keep" "$ROOT/storage/roms/ports/PortMaster/libs/frt_3.5.2.squashfs"
	mv "$ROOT/home/game/godot" "$W/godot.keep"
	ln -s "$W/outside" "$ROOT/home/game/godot"
	expect 78 "runtime mount point is a symlink" $NS "$BIN" runtime frt_3.5.2
	rm "$ROOT/home/game/godot"
	expect 0 "runtime mounted by root inside the namespace (mount point created)" $NS "$BIN" runtime frt_3.5.2
	check "the created mount point belongs to game" '[ "$(stat -c %u:%g "$ROOT/home/game/godot")" = 1000:1000 ]'
	check "runtime visible only inside" 'grep -q " $ROOT/home/game/godot " /proc/$pid/mountinfo && ! grep -q " $ROOT/home/game/godot " /proc/self/mountinfo'

	: >"$W/sync/done"
	wait "$pid"
	prc=$?
	check "the port ended with exit 0" '[ "$prc" = 0 ]'

	# after the port: nothing left
	grep -v ' /proc' /proc/self/mountinfo >"$W/mounts-after"
	check "mount table unchanged after the port" 'cmp -s "$W/mounts-before" "$W/mounts-after"'
	check "nothing left in the real folders" '[ -z "$(ls -A "$ROOT/opt/lume-glibc")" ] && [ ! -e "$ROOT/lib/ld-linux-x86-64.so.2" ] && [ ! -e "$ROOT/etc/.lume-glibc-ns" ]'
	check "nothing left in /opt/lume-musl" '[ -z "$(ls -A "$ROOT/opt/lume-musl/lib")" ] && [ -z "$(ls -A "$ROOT/opt/lume-musl/usr-lib")" ]'

	# the flag file of the removed gcompat test detour (sdl3-runtime 3.1, removed in 5.4): a
	# regular file of root there is ignored, the port runs through the glibc base slot
	mkdir -p "$ROOT/run/lume"
	: >"$ROOT/run/lume/port-glibc-gcompat"
	expect 0 "old gcompat flag file of root: the port runs" $AS_GAME "$SUID" run "$PORT" -- /bin/bash -c \
		'[ "$(cat "$1/lib/ld-linux-x86-64.so.2")" = loader ] && [ -f "$1/opt/lume-glibc/VERSION" ] && [ -e "$1/etc/ld.so.cache" ] && [ ! -f "$1/lib/libfakelib.so.2" ] && echo base_ok >"$2"' \
		- "$ROOT" "$W/sync/oldflag"
	check "old gcompat flag file of root: ignored (base loader, slot mounted, Alpine libraries hidden)" 'grep -qx base_ok "$W/sync/oldflag"'
	check "old gcompat flag file of root: nothing said about gcompat" '! grep -q gcompat "$W/err"'
	rm "$ROOT/run/lume/port-glibc-gcompat"

	umount "$ROOT/lib/modules"
	# files of uid 1000 are only removable here
	rm -rf "$W/sync" "$ROOT/home/game/godot" "$W/godot.keep"
	echo "FAILS=$FAILS"
}

# ---- on the PC (no root) -----------------------------------------------------------------
outer() {
	REPO=$(cd "$(dirname "$0")/../.." && pwd)
	SRC=$REPO/aports/lume-glibc/lume-glibc.c
	W=$(realpath -m "${1:-$REPO/cache/tmp/lume-glibc-test}")
	case "$W" in
	*[,:\ ]*)
		echo "FAIL the work folder must not have , : or spaces (overlay options)"
		exit 1
		;;
	esac
	# files of the namespace's game user are not the PC user's: remove them from a namespace
	[ -e "$W" ] && unshare --map-root-user --map-auto rm -rf "$W"
	mkdir -p "$W/suid" "$W/sync" "$W/outside"
	ROOT=$W/root
	CFLAGS="-O2 -U_FORTIFY_SOURCE -D_FORTIFY_SOURCE=2 -fstack-protector-strong -Wall -Wextra -Werror"

	# shellcheck disable=SC2086
	check "builds with -Wall -Wextra and no warning (test hooks)" \
		'gcc $CFLAGS -DLUME_GLIBC_TEST_ROOT="\"$ROOT\"" -o "$W/lume-glibc" "$SRC" 2>"$W/cc.log" && [ ! -s "$W/cc.log" ]'
	check "builds with -Wall -Wextra and no warning (real loop code)" \
		'gcc $CFLAGS -DLUME_GLIBC_TEST_ROOT="\"$ROOT\"" -DLUME_GLIBC_TEST_REAL_LOOP -o "$W/lume-glibc-loop" "$SRC" 2>"$W/cc2.log" && [ ! -s "$W/cc2.log" ]'
	check "no x86_64 build without the test root" '! gcc -fsyntax-only "$SRC" 2>/dev/null'
	check "the aport builds static, setuid, with the hardening flags" \
		'grep -q -- "-static" "$REPO/aports/lume-glibc/APKBUILD" && grep -q "install -Dm4755" "$REPO/aports/lume-glibc/APKBUILD" && grep -q "options=\"suid" "$REPO/aports/lume-glibc/APKBUILD" && grep -q "options=.*!strip" "$REPO/aports/lume-glibc/APKBUILD" && grep -q -- "-Werror" "$REPO/aports/lume-glibc/APKBUILD" && grep -q -- "-fstack-protector-strong" "$REPO/aports/lume-glibc/APKBUILD" && grep -q -- "-D_FORTIFY_SOURCE=2" "$REPO/aports/lume-glibc/APKBUILD"'
	check "the aport has no x86_64" '! grep -q "^arch=.*x86_64" "$REPO/aports/lume-glibc/APKBUILD"'
	if [ ! -x "$W/lume-glibc" ]; then
		echo "FAILS=$FAILS"
		exit 1
	fi
	cp "$W/lume-glibc" "$W/suid/lume-glibc"

	# the console's tree
	mkdir -p "$ROOT/etc/lume" "$ROOT/boot/ga36/slot" "$ROOT/storage/roms/ports/someport" \
		"$ROOT/storage/roms/ports/PortMaster/libs" "$ROOT/usr/share/lume/ports/control/libs" \
		"$ROOT/opt/lume-glibc" "$ROOT/opt/lume-musl/lib" "$ROOT/opt/lume-musl/usr-lib" \
		"$ROOT/lib/modules" "$ROOT/usr/lib/dri" "$ROOT/home/game"
	echo ga36 >"$ROOT/etc/lume/board"
	printf 'root:x:0:0:root:/root:/bin/sh\ngame:x:1000:1000::/home/game:/sbin/nologin\n' >"$ROOT/etc/passwd"
	printf 'root:x:0:root\naudio:x:18:game\ninput:x:23:game\nvideo:x:27:game,other\nwheel:x:10:root\ngame:x:1000:\n' >"$ROOT/etc/group"
	# Alpine's folders: the musl loader and its libc link (kept), libraries (hidden from the
	# glibc loader inside), a subfolder and a file that is not a library (kept)
	: >"$ROOT/lib/ld-musl-x86_64.so.1"
	ln -s ld-musl-x86_64.so.1 "$ROOT/lib/libc.musl-x86_64.so.1"
	: >"$ROOT/lib/libfakelib.so.2"
	: >"$ROOT/usr/lib/libc.musl.so"
	echo fake >"$ROOT/usr/lib/libfake.so.1"
	ln -s libfake.so.1 "$ROOT/usr/lib/libfake.so"
	: >"$ROOT/usr/lib/dri/fake_dri.so"
	: >"$ROOT/usr/lib/notalib.txt"
	: >"$ROOT/storage/roms/ports/file.sh"
	ln -s "$W/outside" "$ROOT/storage/roms/ports/escape"
	mkdir -p "$ROOT/storage2/roms/ports/someport" "$ROOT/storage2/roms/snes/x" "$ROOT/storage2/roms/ports-x/y"
	ln -s "$ROOT/storage/roms/ports/someport" "$ROOT/storage2/roms/ports/other"

	# the glibc base (merged /usr Debian layout) and a runtime, as real squashfs files
	mkdir -p "$W/base/usr/lib/x86_64-linux-gnu" "$W/base/etc" "$W/frt"
	echo loader >"$W/base/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"
	echo sdl >"$W/base/usr/lib/x86_64-linux-gnu/libSDL2-2.0.so.0"
	printf 'test cache' >"$W/base/etc/ld.so.cache"
	echo 2.36 >"$W/base/VERSION"
	echo pck >"$W/frt/frt.pck"
	SQ="-noappend -quiet -all-root -no-xattrs -mkfs-time 0 -all-time 0"
	# shellcheck disable=SC2086
	mksquashfs "$W/base" "$W/glibc.sqfs" $SQ >/dev/null
	# shellcheck disable=SC2086
	mksquashfs "$W/frt" "$ROOT/storage/roms/ports/PortMaster/libs/frt_3.5.2.squashfs" $SQ >/dev/null
	sha=$(sha256sum "$W/glibc.sqfs" | cut -d' ' -f1)
	size=$(stat -c %s "$W/glibc.sqfs")
	slot=$ROOT/boot/ga36/slot/glibc-$(printf %.12s "$sha")
	mv "$W/glibc.sqfs" "$slot"
	unsquashfs -q -n -no-xattrs -d "$slot.d" "$slot" >/dev/null
	unsquashfs -q -n -no-xattrs -d "$ROOT/storage/roms/ports/PortMaster/libs/frt_3.5.2.squashfs.d" \
		"$ROOT/storage/roms/ports/PortMaster/libs/frt_3.5.2.squashfs" >/dev/null
	z=0000000000000000000000000000000000000000000000000000000000000000
	{
		echo "lume-slots 1"
		echo "build test"
		echo "console ga36"
		echo "slot base slot/base-000000000000 $z 1 -"
		echo "slot runtime slot/runtime-000000000000 $z 1 -"
		echo "slot glibc slot/glibc-$(printf %.12s "$sha") $sha $size -"
		echo "end 3 0"
	} >"$ROOT/boot/ga36/SLOTS"

	# the port's command: reports what it sees, then waits for the outside checks
	cat >"$W/probe.sh" <<'EOF'
R=$1 S=$2 B=$3
{
	echo "uid=$(id -u) gid=$(id -g) groups=$(id -G)"
	grep -E '^(CapInh|CapPrm|CapEff|CapAmb|NoNewPrivs):' /proc/self/status | tr -s '\t ' ' '
	echo "ldpath=${LD_LIBRARY_PATH-unset} gconv=${GCONV_PATH-unset} keep=${LUME_KEEP-unset}"
	echo "loader=$(readlink "$R/lib/ld-linux-x86-64.so.2")"
	[ -f "$R/lib/ld-linux-x86-64.so.2" ] && echo loader_ok
	[ -f "$R/usr/lib/x86_64-linux-gnu/libSDL2-2.0.so.0" ] && echo usrlib_ok
	[ -f "$R/lib/x86_64-linux-gnu/libSDL2-2.0.so.0" ] && echo lib_ok
	[ "$(cat "$R/etc/ld.so.cache")" = "test cache" ] && echo cache_ok
	[ -f "$R/lib/ld-musl-x86_64.so.1" ] && echo musl_ok
	[ -f "$R/lib/modules/kept" ] && echo modules_ok
	[ -f "$R/home/game/godot/frt.pck" ] && echo runtime_ok
	touch "$R/opt/lume-glibc/x" 2>/dev/null || echo base_ro
	touch "$R/home/game/godot/x" 2>/dev/null || echo runtime_ro
	"$B" runtime frt_3.5.2 2>/dev/null
	echo "runtime_again=$?"
	"$B" run "$R/storage/roms/ports/someport" -- /bin/true 2>/dev/null
	echo "nested=$?"
	cat "$R/etc/.lume-glibc-ns" >/dev/null 2>&1 || echo marker_hidden
	[ ! -e "$R/usr/lib/libfake.so.1" ] && [ ! -L "$R/usr/lib/libfake.so" ] && ! ls -A "$R/usr/lib" | grep -q libfake && echo usrlib_hidden
	[ ! -e "$R/lib/libfakelib.so.2" ] && ! ls -A "$R/lib" | grep -q libfakelib && echo lib_hidden
	[ -L "$R/lib/libc.musl-x86_64.so.1" ] && [ -e "$R/lib/libc.musl-x86_64.so.1" ] && echo libc_musl_ok
	[ -f "$R/usr/lib/dri/fake_dri.so" ] && echo dri_ok
	[ -f "$R/usr/lib/notalib.txt" ] && echo other_ok
	[ "$(cat "$R/opt/lume-musl/usr-lib/libfake.so.1")" = fake ] && [ -L "$R/opt/lume-musl/usr-lib/libfake.so" ] && [ -f "$R/opt/lume-musl/lib/libfakelib.so.2" ] && [ -f "$R/opt/lume-musl/lib/ld-musl-x86_64.so.1" ] && echo copies_ok
	cp "$R/etc/ld-musl-x86_64.path" "$S/musl.path"
} >"$S/report" 2>&1
: >"$S/ready"
i=0
while [ ! -e "$S/done" ] && [ $i -lt 300 ]; do
	sleep 0.1
	i=$((i + 1))
done
EOF

	unshare --map-root-user --map-auto --mount bash "$0" --inner "$W" >"$W/inner.log" 2>&1
	cat "$W/inner.log"
	n=$(sed -n 's/^FAILS=//p' "$W/inner.log")
	FAILS=$((FAILS + ${n:-1}))
	check "nothing of the namespace visible on the PC" '! grep -q "$ROOT" /proc/self/mountinfo'
	built_base_sdl3_cache
	echo "FAILS=$FAILS"
	[ "$FAILS" = 0 ]
}

# sdl3-runtime D8 (task 5.1): sdl2-compat dlopens libSDL3.so.0, which the glibc loader finds
# through the base's ld.so.cache (no rpath). The base above is a fake one, so this runs on a
# built base: LUME_GLIBC_BASE=<glibc-<debarch>.squashfs, or the folder it was extracted to>.
built_base_sdl3_cache() {
	local base=${LUME_GLIBC_BASE:-} cache=$W/built-base-ld.so.cache
	if [ -z "$base" ]; then
		echo "SKIP libSDL3.so.0 in the ld.so.cache of a built base (set LUME_GLIBC_BASE)"
		return
	fi
	rm -f "$cache"
	if [ -d "$base" ]; then
		cp "$base/etc/ld.so.cache" "$cache"
	else
		unsquashfs -q -n -cat "$base" etc/ld.so.cache >"$cache"
	fi
	check "libSDL3.so.0 in the ld.so.cache of the built base, at its mounted path" \
		'LC_ALL=C grep -aq "/opt/lume-glibc/usr/lib/[a-z0-9_]*-linux-gnu[a-z]*/libSDL3\.so\.0" "$cache"'
}

if [ "${1:-}" = --inner ]; then
	inner "$2"
else
	outer "${1:-}"
fi
