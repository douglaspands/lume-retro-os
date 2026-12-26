#!/bin/sh
# Console side of tests/device/usb_watch.py (usb-link-stability D2): samples the USB state while
# a round runs. It is sent and started by usb_watch.py, detached, because the cable network (and
# the ssh session with it) goes down together with the USB. Not part of the image.
#
#   OUT=<file> LIMIT=<seconds> [INTERVAL=<seconds>] sh usb_watch_collector.sh
#
# It ends by itself after LIMIT seconds of uptime (and after LIMIT/INTERVAL + 1 samples, should
# the uptime not move), on TERM too, and leaves no process and no pid file behind.
#
# Lines of OUT; a sample ends in " ." so a line cut in the middle is told apart:
#   collector version=1 udc=<name> limit=<s> interval=<s> up=<s> wall=<epoch>
#   sample up= wall= state= gadget= carrier= changes= rxb= txb= rxp= txp= vbus= role= irq= .
#   dump reason=<why> up=<s> / reg <file> <line> / dumpend
#   kmsg <kernel log line>
#   end reason=<limit|stopped> up=<s>
# A value that cannot be read is "-".
#
# Which debugfs files are read, and why these are safe (read in the kernel source, 7.3.9):
#   dwc2 (drivers/usb/dwc2/debugfs.c)
#     state, ep*  only read registers. GINTSTS, DAINT, DIEPINT and DOEPINT are cleared by writing
#                 1, not by reading, and GRXSTSR is the peek of the receive status.
#     regdump     the whole register map; it leaves out GRXSTSP on purpose (that one pops the
#                 receive FIFO). It also reads the host registers while in device mode, which the
#                 databook says the core ignores; at most the "mode mismatch" flag is set, and
#                 the driver only acknowledges it. So it is read last and only on a suspected hang.
#     testmode    NEVER touched: writing to it puts the port in a USB test mode.
#     The bus clock is on: it is only turned off with the gadget unbound when dr_mode is
#     "peripheral" (the R36S is "otg"). With "peripheral" and no gadget bound the registers are
#     not read, since a read without the clock may stop the whole SoC.
#   musb (drivers/usb/musb/musb_debugfs.c, sunxi.c)
#     regdump     has no INTRTX, INTRRX or INTRUSB (read-to-clear on other MUSB cores) and no
#                 FIFO address (0x00-0x17 on sunxi, where a read takes data out). Only FAddr, Power,
#                 Frame, Index, IntrRxE, IntrTxE, IntrUsbE, DevCtl, TxFIFOsz, RxFIFOsz, TxFIFOadd
#                 and RxFIFOadd mean something on sunxi. The others print 0 and each one logs a
#                 kernel error, which takes time on a serial console: so only on a suspected hang.
#     testmode, softconnect  NEVER touched: both change the port when written, and say nothing
#                 useful on sunxi in the device role.
SYS=${SYS:-/sys}
PROC=${PROC:-/proc}
UPTIME_FILE=${UPTIME_FILE:-/proc/uptime}
DMESG=${DMESG:-dmesg}
SYNC=${SYNC:-sync}
OUT=${OUT:?}
PIDFILE=${PIDFILE:-$OUT.pid}
LIMIT=${LIMIT:-300}
INTERVAL=${INTERVAL:-1}
HANG_AFTER=${HANG_AFTER:-5}      # s "not attached" with VBUS and the gadget bound
QUIET_AFTER=${QUIET_AFTER:-20}   # s "configured" with no interrupt (also a link with no traffic)
AGAIN_AFTER=${AGAIN_AFTER:-10}   # s until the second dump: does the frame number still move?
GADGET=$SYS/kernel/config/usb_gadget/lume

one() {  # file: its first line in V, "-" when it cannot be read or is empty
	V=""
	read -r V 2>/dev/null <"$1"
	V=${V:--}
}

clock() {  # UP (s.cs), SEC (whole seconds), WALL (epoch)
	one "$UPTIME_FILE"
	UP=${V%% *}
	SEC=${UP%%.*}
	case $SEC in '' | *[!0-9]*) SEC=0 ;; esac
	WALL=${EPOCHSECONDS:-}
	[ -n "$WALL" ] || WALL=$(date +%s)
}

find_udc() {
	local d
	UDC=-
	for d in "$SYS"/class/udc/*; do
		[ -e "$d" ] && { UDC=${d##*/}; return; }
	done
}

find_vbus() {  # online of the first USB power supply (the PMIC), as usb-gadget does
	local d
	VBUS_FILE=/nonexistent
	for d in "$SYS"/class/power_supply/*; do
		one "$d/type"
		[ "$V" = USB ] && [ -e "$d/online" ] && { VBUS_FILE=$d/online; return; }
	done
}

find_role() {  # no role switch on the GA36
	local f
	ROLE_FILE=/nonexistent
	for f in "$SYS"/class/usb_role/*/role; do
		[ -e "$f" ] && { ROLE_FILE=$f; return; }
	done
}

irq_count() {  # interrupts of the controller, all CPUs together
	local line sum=0
	IRQ=-
	line=$(grep -m 1 -F -e "$UDC" "$PROC/interrupts" 2>/dev/null) || return
	# shellcheck disable=SC2086
	set -- $line
	shift
	while [ $# -gt 0 ]; do
		case $1 in *[!0-9]*) break ;; esac
		sum=$((sum + $1))
		shift
	done
	IRQ=$sum
}

sample() {
	local n s
	clock
	one "$SYS/class/udc/$UDC/state"
	STATE=$V
	[ "$STATE" = "not attached" ] && STATE=not_attached
	one "$GADGET/UDC"
	BOUND=$V
	one "$GADGET/functions/ncm.usb0/ifname"
	case $V in - | *[!a-z0-9]*) V=usb0 ;; esac
	n=$SYS/class/net/$V
	one "$n/carrier"
	s="carrier=$V"
	one "$n/carrier_changes"
	s="$s changes=$V"
	one "$n/statistics/rx_bytes"
	s="$s rxb=$V"
	one "$n/statistics/tx_bytes"
	s="$s txb=$V"
	one "$n/statistics/rx_packets"
	s="$s rxp=$V"
	one "$n/statistics/tx_packets"
	s="$s txp=$V"
	one "$VBUS_FILE"
	VBUS=$V
	one "$ROLE_FILE"
	ROLE=$V
	irq_count
	echo "sample up=$UP wall=$WALL state=$STATE gadget=$BOUND $s vbus=$VBUS role=$ROLE irq=$IRQ ."
}

reg() {  # file of the controller's debugfs folder
	[ -r "$DBG/$1" ] || { echo "reg $1 unreadable"; return; }
	sed "s/^/reg $1 /" "$DBG/$1"
}

dump() {  # reason
	local f
	DBG=$SYS/kernel/debug/usb/$UDC
	echo "dump reason=$1 up=$UP"
	case $UDC in
	musb*) reg regdump ;;
	*)
		one "$DBG/dr_mode"
		if [ "$V" = peripheral ] && [ "$BOUND" = - ]; then
			echo "reg state skipped: the controller clock may be off"
		else
			reg state
			for f in "$DBG"/ep*; do
				[ -e "$f" ] && reg "${f##*/}"
			done
			reg regdump
		fi
		;;
	esac
	echo "dumpend"
	# the cable may be dead until a reboot: what is on the card must survive a hard power off
	$SYNC
}

# Two dumps per suspicion, AGAIN_AFTER s apart; each kind has its own limit, so an idle link
# (no interrupts, nothing wrong) does not use up the dumps of a real hang.
NA_SINCE="" NA_STEP=0 NA_LEFT=6
QUIET_SINCE="" QUIET_STEP=0 QUIET_LEFT=2 IRQ_LAST=""
suspect() {
	if [ "$STATE" = not_attached ] && [ "$BOUND" != - ] && [ "$VBUS" = 1 ] && [ "$ROLE" != host ]; then
		[ -n "$NA_SINCE" ] || NA_SINCE=$SEC
		if [ "$NA_STEP" -lt 2 ] && [ "$NA_LEFT" -gt 0 ] &&
			[ $((SEC - NA_SINCE)) -ge $((HANG_AFTER + NA_STEP * AGAIN_AFTER)) ]; then
			NA_STEP=$((NA_STEP + 1)) NA_LEFT=$((NA_LEFT - 1))
			dump not-attached
		fi
	else
		NA_SINCE="" NA_STEP=0
	fi
	if [ "$STATE" = configured ] && [ "$IRQ" != - ] && [ "$IRQ" = "$IRQ_LAST" ]; then
		[ -n "$QUIET_SINCE" ] || QUIET_SINCE=$SEC
		if [ "$QUIET_STEP" -lt 2 ] && [ "$QUIET_LEFT" -gt 0 ] &&
			[ $((SEC - QUIET_SINCE)) -ge $((QUIET_AFTER + QUIET_STEP * AGAIN_AFTER)) ]; then
			QUIET_STEP=$((QUIET_STEP + 1)) QUIET_LEFT=$((QUIET_LEFT - 1))
			dump no-interrupts
		fi
	else
		QUIET_SINCE="" QUIET_STEP=0
	fi
	IRQ_LAST=$IRQ
}

finish() {  # reason
	trap '' TERM INT
	clock
	# the controller's own kernel messages, without the ones a musb regdump causes
	$DMESG 2>/dev/null | grep -F -e dwc2 -e musb -e "$UDC" | grep -v "Error unknown" |
		tail -n 60 | sed 's/^/kmsg /'
	echo "end reason=$1 up=$UP"
	$SYNC
	rm -f "$PIDFILE"
	exit 0
}

trap '' HUP
trap 'finish stopped' TERM INT
echo $$ >"$PIDFILE"
exec >>"$OUT" 2>/dev/null </dev/null

find_udc
find_vbus
find_role
clock
START=$SEC LEFT=$((LIMIT / INTERVAL + 1))
echo "collector version=1 udc=$UDC limit=$LIMIT interval=$INTERVAL up=$UP wall=$WALL"
while [ "$LEFT" -gt 0 ]; do
	LEFT=$((LEFT - 1))
	# the gadget or a driver may come and go during a round
	[ -e "$SYS/class/udc/$UDC" ] || find_udc
	[ -e "$VBUS_FILE" ] || find_vbus
	[ -e "$ROLE_FILE" ] || find_role
	sample
	suspect
	[ $((SEC - START)) -lt "$LIMIT" ] || break
	sleep "$INTERVAL"
done
finish limit
