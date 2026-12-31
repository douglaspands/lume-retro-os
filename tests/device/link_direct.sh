#!/bin/sh
# Round trip of the direct cable between two consoles, with the wait of the host's USB network
# driver as it is and without it (cdc_ncm holds a lone packet to join others to it:
# tx_timer_usecs). Runs on the console that gives the power (the host), as root, with no PC on the
# cable: started from the PC before the cable changes hands, it waits for the other console, takes
# A, B, B, A and leaves the answer in RAM, read when the PC's cable is back. The value found is
# written back at the end, and it dies with the cable's interface anyway.
#
#   setsid sh link_direct.sh < /dev/null > /dev/null 2>&1 &      then: cat /run/lume-link-direct.txt
NET=${LUME_NET_CLASS:-/sys/class/net}
RUN=${LUME_USB_RUN:-/run/lume/usb}
OUT=${LUME_LINK_DIRECT_OUT:-/run/lume-link-direct.txt}
WAIT_S=${LUME_LINK_DIRECT_WAIT:-900}
COUNT=200

say() { echo "$*" >> "$OUT"; }

: > "$OUT"
n=0
knob=
while [ -z "$knob" ]; do
	for host in "$RUN"/host.*; do
		i=${host##*/host.}
		[ -w "$NET/$i/cdc_ncm/tx_timer_usecs" ] && knob=$NET/$i/cdc_ncm/tx_timer_usecs && break
	done
	[ -n "$knob" ] && break
	n=$((n + 1))
	if [ "$n" -gt "$WAIT_S" ]; then
		say "no console came in $WAIT_S s"
		exit 1
	fi
	sleep 1
done
read -r own peer < "$host"
read -r found < "$knob"
trap 'echo "$found" > "$knob" 2>/dev/null' EXIT
trap 'exit 1' INT TERM HUP
say "interface $i, this console $own, the other $peer, wait found $found us"
sleep 5      # the link service of both says hello first
for us in "$found" 0 0 "$found"; do
	if ! echo "$us" > "$knob" 2>/dev/null; then
		say "wait $us us: not written"
		exit 1
	fi
	# apart enough for every packet to be a lone one, as a transfer of a game is
	say "wait $us us: $(ping -q -c $COUNT -i 0.02 -s 32 "$peer" 2>&1 | tail -n 2 | tr '\n' ' ')"
done
say "done"
