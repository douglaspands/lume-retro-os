#!/bin/sh
# The patched umtprd (aports/umtprd, second-card 2.6) without USB: builds the release with our
# patch and runs tests/usb/umtprd_guard.c, which plays the PC. PC only, in the builder container:
#
#   podman run --rm --cap-add SYS_ADMIN --tmpfs /card:size=8m -v <umtprd-1.8.1.tar.gz>:/umtprd.tar.gz:ro \
#     -v .:/src:ro localhost/lume-builder:3.25-x86_64 sh /src/tests/usb/test_umtprd.sh
#
# SYS_ADMIN is for the test that pulls the card out (an umount of the tmpfs, in the container).
set -e
apk add -q linux-headers
mkdir -p /build /roms
cd /build
tar -xzf /umtprd.tar.gz --strip-components=1
for p in /src/aports/umtprd/*.patch; do patch -s -p1 < "$p"; done
# a rootless container may not have a queue of more than 10; the console (root) may
sed -i "s/^  20, .*/  10,/" src/msgqueue.c
make -s CFLAGS="-I./inc -Wall -Wextra -Wno-unused-parameter -Wno-sign-compare -Werror=implicit -O2 -g"

rc=0
check() { if eval "$2"; then echo "ok     $1"; else echo "FAIL   $1"; rc=1; fi; }
timeout 5 ./umtprd "-cmd:mount:ROMS SD2" > /tmp/out 2>&1 && r=0 || r=$?
check "a command with no daemon: an error, and no daemon starts" '[ $r = 1 ] && grep -q "Not running" /tmp/out'

objs=
for o in obj/*.o; do
	case $o in obj/umtprd.o | obj/usb_gadget.o) ;; *) objs="$objs $o" ;; esac
done
gcc -I./inc -Wall -O2 -g -o guard /src/tests/usb/umtprd_guard.c $objs -lpthread -lrt
./guard || rc=1
# for tests/usb/umtprd_cut_vm.py, which cuts the power
[ ! -d /cut ] || gcc -I./inc -Wall -O2 -DCUT -static -Wl,--wrap=rename,--wrap=fsync -o /cut/guard-cut \
	/src/tests/usb/umtprd_guard.c $objs -lpthread -lrt || rc=1
exit $rc
