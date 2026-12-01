#!/bin/sh
# launcher-adjustments 6.2: lume-netd, the root helper of the launcher's Wi-Fi requests, with a
# fake nmcli (a script that logs its arguments and plays NetworkManager from files). Runs in
# busybox (builder container). Covers: the request checks, status, radio on/off kept on the
# card, scan, saved, connect (new network, saved network, open network), the wrong password
# (no profile kept, the old one back), out of range, forget, disconnect, the restore from the
# card, and that the password never shows in any process argument, the log or the answer.
set -u
cd "$(dirname "$0")/../.."
NETD=$PWD/aports/lume-net/files/usr/libexec/lume/netd
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/run/net" "$W/logs" "$W/card" "$W/nm" "$W/bin" "$W/fake"
echo 300 > "$W/logs/boot-n"
echo "00000000-0000-4000-8000-000000000001" > "$W/uuid"

# The fake nmcli. State in $W/fake: radio (enabled|disabled), dev (DEVICE:TYPE:STATE line, or
# missing: no dongle), active (hex of the connected SSID), scan (the terse list), and for each
# network <hex>.range (in range) and <hex>.psk (the keyfile line "psk=..." it accepts; missing:
# an open network). Every call appends its arguments to $W/argv.log.
cat > "$W/bin/nmcli" <<'EOF'
#!/bin/sh
F=$FAKE
echo "$*" >> "$F/../argv.log"
case "$*" in
"-t -f RUNNING general") exit 0 ;;
"radio wifi") cat "$F/radio"; exit 0 ;;
"radio wifi on") echo enabled > "$F/radio"; exit 0 ;;
"radio wifi off") echo disabled > "$F/radio"; rm -f "$F/active"; exit 0 ;;
"-t -f DEVICE,TYPE,STATE device")
	echo "usb0:ethernet:unmanaged"
	[ -f "$F/dev" ] && cat "$F/dev"
	exit 0 ;;
"-t -f IN-USE,SSID-HEX device wifi list --rescan no")
	[ -f "$F/active" ] && echo "*:$(cat "$F/active")"
	echo ":6f74686572"
	exit 0 ;;
"-t -f IN-USE,SIGNAL,SECURITY,SSID-HEX device wifi list --rescan yes") cat "$F/scan"; exit 0 ;;
"-g IP4.ADDRESS device show wlan0") echo "192.168.50.7/24"; exit 0 ;;
"connection reload") exit 0 ;;
"connection load "*) exit 0 ;;
"connection delete id "*) exit 0 ;;
"device disconnect wlan0")
	[ -f "$F/active" ] || { echo "Error: not active" >&2; exit 6; }
	rm -f "$F/active"; exit 0 ;;
"-w "*" connection up id lume-wifi-"*)
	hex=${*##*lume-wifi-}
	kf=$NM_CONN/lume-wifi-$hex.nmconnection
	[ -f "$kf" ] || { echo "Error: unknown connection 'lume-wifi-$hex'." >&2; exit 10; }
	[ -f "$F/$hex.range" ] || { echo "Error: Connection activation failed: The Wi-Fi network could not be found" >&2; exit 4; }
	if [ -f "$F/$hex.psk" ]; then
		grep -qxF "$(cat "$F/$hex.psk")" "$kf" ||
			{ echo "Error: Connection activation failed: Secrets were required, but not provided" >&2; exit 4; }
	fi
	echo "$hex" > "$F/active"
	echo "Connection successfully activated"
	exit 0 ;;
esac
echo "fake nmcli: unexpected: $*" >&2
exit 2
EOF
chmod +x "$W/bin/nmcli"

ME=$(id -un)
export FAKE="$W/fake" LUME_RUN="$W/run" LOGS_RAM="$W/logs" NETD_LIBDIR="$PWD/aports/lume-core/files/usr/libexec/lume" \
	NMCLI="$W/bin/nmcli" NETD_DIR="$W/run/net" NETD_WORK="$W/run/net-work" NETD_USER="$ME" \
	NETD_GROUP="$(id -gn)" NM_CONN="$W/nm" NETD_CARD="$W/card/network" NETD_UUID="$W/uuid" \
	NETD_WAIT=5 NETD_NM_TRIES=1
export LUME_NETD_LIB=1
. "$NETD"

# Networks: "home" (WPA, password with a space and a backslash), "cafe" (WPA), "open" (open),
# "far" (saved but out of range).
HOME_HEX=686f6d65 CAFE_HEX=63616665 OPEN_HEX=6f70656e FAR_HEX=666172
HOME_PSK='s3cret pass\word'
CAFE_PSK='cafe-PASS-1234'
WRONG_PSK='wrong-guess-777'
echo 'psk=s3cret\spass\\word' > "$W/fake/$HOME_HEX.psk"
echo "psk=$CAFE_PSK" > "$W/fake/$CAFE_HEX.psk"
: > "$W/fake/$HOME_HEX.range"; : > "$W/fake/$CAFE_HEX.range"; : > "$W/fake/$OPEN_HEX.range"
echo enabled > "$W/fake/radio"
echo "wlan0:wifi:disconnected" > "$W/fake/dev"
printf '%s\n' "*:80:WPA2:$HOME_HEX" ":55:WPA1 WPA2:$CAFE_HEX" ":40::$OPEN_HEX" ":30:WPA2:" \
	":20:--:$OPEN_HEX" ":x:WPA2:6262" > "$W/fake/scan"

events() { cat "$W/logs/events.pending" 2>/dev/null; }
N=0
# request <lines...>: the launcher's way (hidden temporary, mode 0600, renamed to req.<id>),
# then the inotifyd event; the answer is in ANSWER
request() {
	N=$((N + 1))
	local tmp="$W/run/net/.req.$N.tmp"
	(umask 077; printf '%s\n' "$@" > "$tmp")
	mv "$tmp" "$W/run/net/req.$N"
	req_handle y "$W/run/net" "req.$N"
	ANSWER=$(cat "$W/run/net/reply.$N" 2>/dev/null)
	rm -f "$W/run/net/reply.$N"
}
first() { echo "$ANSWER" | head -n1; }
has() { echo "$ANSWER" | grep -qxF "$1"; }

### fields
check "hex: valid ssids" 'valid_hex 61 && valid_hex "$HOME_HEX" && valid_hex "$(printf "%064d" 0)"'
check "hex: refused ssids" '! valid_hex "" && ! valid_hex 6 && ! valid_hex 6G && ! valid_hex 6A && ! valid_hex "$(printf "%066d" 0)" && ! valid_hex "61 62"'
check "psk: valid" 'valid_psk 12345678 && valid_psk "$HOME_PSK" && valid_psk "$(printf "%063d" 0)" && valid_psk "$(printf "%064d" 0)"'
TAB=$(printf '\t')
check "psk: refused" '! valid_psk 1234567 && ! valid_psk "$(printf "%065d" 0)" && ! valid_psk "$(printf "%063dz" 0)" && ! valid_psk "abc${TAB}defgh" && ! valid_psk "$(printf "abcdefgh\001")"'
check "keyfile: escapes" 'keyfile_escape "a b\\c"; [ "$ESCAPED" = "a\\sb\\\\c" ]'
check "keyfile: ssid bytes" '[ "$(ssid_list 4c756d65ff)" = "76;117;109;101;255;" ]'

### status, with and without the dongle
request "verb status"
check "status: ok, radio, device, state" '[ "$(first)" = ok ] && has "radio on" && has "device wlan0" && has "state disconnected"'
echo "$HOME_HEX" > "$W/fake/active"; echo "wlan0:wifi:connected" > "$W/fake/dev"
request "verb status"
check "status: connected network and address" 'has "state connected" && has "ssid $HOME_HEX" && has "ip 192.168.50.7"'
rm -f "$W/fake/active" "$W/fake/dev"
request "verb status"
check "status: no dongle" '[ "$(first)" = ok ] && has "device -" && has "state unavailable"'
echo "wlan0:wifi:disconnected" > "$W/fake/dev"

### radio: the state goes to the card
request "verb off"
check "radio off: nmcli and the card" '[ "$(first)" = ok ] && [ "$(cat "$W/fake/radio")" = disabled ] && [ "$(cat "$W/card/network/radio")" = off ]'
request "verb on"
check "radio on: nmcli and the card" '[ "$(first)" = ok ] && [ "$(cat "$W/fake/radio")" = enabled ] && [ "$(cat "$W/card/network/radio")" = on ]'
check "radio: logged" 'events | grep -q " 300 wifi OK radio off$" && events | grep -q " 300 wifi OK radio on$"'

### scan
request "verb scan"
check "scan: one line per network, hidden and bad lines left out" '[ "$(first)" = ok ] && [ "$(echo "$ANSWER" | grep -c "^net ")" = 4 ]'
check "scan: fields" 'has "net 80 1 1 $HOME_HEX" && has "net 55 1 0 $CAFE_HEX" && has "net 40 0 0 $OPEN_HEX" && has "net 20 0 0 $OPEN_HEX"'
rm -f "$W/fake/dev"
request "verb scan"
check "scan: no dongle" '[ "$ANSWER" = "fail nodevice" ]'
echo "wlan0:wifi:disconnected" > "$W/fake/dev"

### connect: a new network with its password
request "verb connect" "ssid $CAFE_HEX" "psk $CAFE_PSK"
check "connect: ok" '[ "$ANSWER" = ok ] && [ "$(cat "$W/fake/active")" = "$CAFE_HEX" ]'
KF=$W/nm/lume-wifi-$CAFE_HEX.nmconnection
check "connect: keyfile 0600 with the profile" '[ "$(stat -c %a "$KF")" = 600 ] && grep -qx "id=lume-wifi-$CAFE_HEX" "$KF" && grep -qx "ssid=99;97;102;101;" "$KF" && grep -qx "key-mgmt=wpa-psk" "$KF" && grep -qx "autoconnect=true" "$KF"'
check "connect: saved on the card" '[ "$(cat "$W/card/network/$CAFE_HEX.wifi")" = "ssid $CAFE_HEX
psk $CAFE_PSK" ]'
check "connect: logged without the network" 'events | grep -q " wifi OK connected$"'
request "verb saved"
check "saved: lists it" '[ "$(first)" = ok ] && has "saved $CAFE_HEX"'

### connect: the escapes of a password with a space and a backslash
request "verb connect" "ssid $HOME_HEX" "psk $HOME_PSK"
check "connect: escaped password accepted" '[ "$ANSWER" = ok ] && [ "$(cat "$W/fake/active")" = "$HOME_HEX" ]'
check "connect: card keeps the password as typed" 'grep -qxF "psk $HOME_PSK" "$W/card/network/$HOME_HEX.wifi"'

### wrong password: a new network leaves nothing behind
rm -f "$W/fake/active"
echo "psk=right-one-000" > "$W/fake/6f74686572.psk"; : > "$W/fake/6f74686572.range"
request "verb connect" "ssid 6f74686572" "psk $WRONG_PSK"
check "wrong password: fail auth" '[ "$ANSWER" = "fail auth" ] && [ ! -f "$W/fake/active" ]'
check "wrong password: no profile, nothing on the card" '[ ! -e "$W/nm/lume-wifi-6f74686572.nmconnection" ] && [ ! -e "$W/card/network/6f74686572.wifi" ]'
check "wrong password: profile dropped from NetworkManager" 'grep -qx "connection delete id lume-wifi-6f74686572" "$W/argv.log"'
check "wrong password: logged" 'events | grep -q " wifi FAIL connect: auth$"'

### wrong password on a saved network: the saved one comes back
cp "$KF" "$W/kf.before"
request "verb connect" "ssid $CAFE_HEX" "psk $WRONG_PSK"
check "wrong password, saved network: fail auth" '[ "$ANSWER" = "fail auth" ]'
check "wrong password, saved network: old profile and card copy kept" 'cmp -s "$KF" "$W/kf.before" && grep -qxF "psk $CAFE_PSK" "$W/card/network/$CAFE_HEX.wifi"'
check "wrong password, saved network: no backup left" '[ -z "$(ls -A "$W/run/net-work" | grep -v "^\.reply")" ]'

### a saved network without a password; an open one; one out of range
request "verb connect" "ssid $CAFE_HEX"
check "saved network: connects with the saved password" '[ "$ANSWER" = ok ] && [ "$(cat "$W/fake/active")" = "$CAFE_HEX" ]'
request "verb connect" "ssid $OPEN_HEX"
check "open network: connects, no security section" '[ "$ANSWER" = ok ] && ! grep -q wifi-security "$W/nm/lume-wifi-$OPEN_HEX.nmconnection" && [ "$(cat "$W/card/network/$OPEN_HEX.wifi")" = "ssid $OPEN_HEX" ]'
request "verb connect" "ssid $FAR_HEX" "psk far-away-123"
check "out of range: fail range, nothing kept" '[ "$ANSWER" = "fail range" ] && [ ! -e "$W/nm/lume-wifi-$FAR_HEX.nmconnection" ] && [ ! -e "$W/card/network/$FAR_HEX.wifi" ]'
rm -f "$W/fake/dev"
request "verb connect" "ssid $CAFE_HEX"
check "connect: no dongle" '[ "$ANSWER" = "fail nodevice" ]'
echo "wlan0:wifi:connected" > "$W/fake/dev"

### disconnect
request "verb disconnect"
check "disconnect: ok" '[ "$ANSWER" = ok ] && [ ! -f "$W/fake/active" ] && grep -qx "device disconnect wlan0" "$W/argv.log"'
request "verb disconnect"
check "disconnect: not connected" '[ "$ANSWER" = "fail not connected" ]'

### forget
request "verb forget" "ssid $OPEN_HEX"
check "forget: profile, card copy gone" '[ "$ANSWER" = ok ] && [ ! -e "$W/nm/lume-wifi-$OPEN_HEX.nmconnection" ] && [ ! -e "$W/card/network/$OPEN_HEX.wifi" ]'
check "forget: NetworkManager told" 'grep -qx "connection delete id lume-wifi-$OPEN_HEX" "$W/argv.log"'
request "verb saved"
check "saved: what is left" 'has "saved $CAFE_HEX" && has "saved $HOME_HEX" && ! has "saved $OPEN_HEX"'

### refused requests: answered, logged, nothing run
refused() {  # <label> <reason> <lines...>
	local label=$1 reason=$2
	shift 2
	# what ran so far is kept for the secret checks at the end
	cat "$W/argv.log" >> "$W/argv.all" 2>/dev/null
	: > "$W/argv.log"
	request "$@"
	check "refused ($label): fail $reason" '[ "$ANSWER" = "fail $reason" ]'
	check "refused ($label): nmcli not run" '[ ! -s "$W/argv.log" ]'
	check "refused ($label): logged" 'events | grep -qF " wifi FAIL request refused: $reason"'
}
refused "unknown verb" "unknown verb" "verb reboot"
refused "no verb" "unknown verb" "ssid 61"
refused "unknown field" "unknown field" "verb status" "cmd rm"
refused "field twice" "field twice" "verb status" "verb on"
refused "bare line" "bad line" "verb"
refused "ssid not hex" "bad ssid" "verb connect" "ssid ../../etc"
refused "ssid odd" "bad ssid" "verb forget" "ssid 616"
refused "ssid too long" "bad ssid" "verb connect" "ssid $(printf "%066d" 0)"
refused "ssid on status" "unexpected field" "verb status" "ssid 61"
refused "psk on forget" "unexpected field" "verb forget" "ssid 61" "psk 12345678"
refused "short psk" "bad password" "verb connect" "ssid 61" "psk 1234"
refused "control char in psk" "bad password" "verb connect" "ssid 61" "psk $(printf "abc\033defgh")"
refused "too large" "too large" "verb status" "$(printf "%0600d" 0)"

# a symlink to a root file: moved away and refused, the target never read nor touched
echo secret > "$W/target"
ln -s "$W/target" "$W/run/net/req.900"
req_handle y "$W/run/net" req.900
check "symlink: refused" '[ "$(cat "$W/run/net/reply.900")" = "fail not a regular file" ] && [ "$(cat "$W/target")" = secret ] && [ ! -L "$W/run/net/req.900" ]'
rm -f "$W/run/net/reply.900"

# owned by another user (only as root)
if [ "$(id -u)" = 0 ]; then
	echo "verb status" > "$W/run/net/req.901"; chown 12345 "$W/run/net/req.901"
	req_handle w "$W/run/net" req.901
	check "owner: another user's request is refused" '[ "$(cat "$W/run/net/reply.901")" = "fail not owned by $ME" ]'
else
	echo "SKIP owner: needs root"
fi

# other names: deleted and logged, sanitized; our answers and temporaries are not requests
: > "$W/run/net/reboot"; req_handle w "$W/run/net" reboot
: > "$W/run/net/req.12a"; req_handle w "$W/run/net" req.12a
: > "$W/run/net/a b;rm"; req_handle w "$W/run/net" 'a b;rm'
check "unknown name: deleted" '[ ! -e "$W/run/net/reboot" ] && [ ! -e "$W/run/net/req.12a" ] && [ ! -e "$W/run/net/a b;rm" ]'
check "unknown name: logged" 'events | grep -q " wifi FAIL refused request: reboot$" && events | grep -q " wifi FAIL refused request: a?b?rm$"'
echo "x" > "$W/run/net/reply.77"
req_handle y "$W/run/net" reply.77
req_handle w "$W/run/net" .req.78.tmp
req_handle d "$W/run/net" req.79
check "own answers, temporaries, a second event: untouched" '[ "$(cat "$W/run/net/reply.77")" = x ]'
rm -f "$W/run/net/reply.77"

### restore from the card (a new boot: empty /etc, radio state kept)
rm -rf "$W/nm"; mkdir -p "$W/nm"
echo off > "$W/card/network/radio"; echo enabled > "$W/fake/radio"
# a planted file: a keyfile-looking text, a bad name, a symlink
printf '[connection]\nid=evil\n' > "$W/card/network/6576696c.wifi"
echo "ssid 61" > "$W/card/network/zz.wifi"
ln -s "$W/target" "$W/card/network/62.wifi"
printf 'ssid 6364\npsk 123\n' > "$W/card/network/6364.wifi"
restore
check "restore: saved networks back as root 0600 keyfiles" '[ "$(stat -c %a "$W/nm/lume-wifi-$CAFE_HEX.nmconnection")" = 600 ] && grep -qx "psk=$CAFE_PSK" "$W/nm/lume-wifi-$CAFE_HEX.nmconnection" && grep -qxF "$(cat "$W/fake/$HOME_HEX.psk")" "$W/nm/lume-wifi-$HOME_HEX.nmconnection"'
check "restore: planted or broken files refused" '[ "$(ls "$W/nm" | wc -l)" = 2 ]'
check "restore: radio off again" '[ "$(cat "$W/fake/radio")" = disabled ]'
check "restore: NetworkManager reloaded" 'grep -qx "connection reload" "$W/argv.log"'
check "restore: logged" 'events | grep -q " wifi OK restored networks=2 radio=off$" && events | grep -q " wifi FAIL restore: 4 saved network(s) refused$"'

### the daemon: folder 0770, stale answers gone, a pending request served; 1 s of inotifyd
rm -rf "$W/run/net" "$W/run/net-work"
mkdir -p "$W/run/net"
echo "fail old" > "$W/run/net/reply.5"
(umask 077; echo "verb saved" > "$W/run/net/req.6")
LUME_NETD_LIB= timeout 1 busybox sh "$NETD" run > /dev/null 2>&1
check "daemon: folder is 0770" '[ "$(stat -c %a "$W/run/net")" = 770 ]'
check "daemon: stale answer removed" '[ ! -e "$W/run/net/reply.5" ]'
check "daemon: pending request served" '[ "$(head -n1 "$W/run/net/reply.6")" = ok ] && grep -qx "saved $CAFE_HEX" "$W/run/net/reply.6"'

### the password never in a process argument, a log or an answer (over the whole run)
cat "$W/argv.log" >> "$W/argv.all"
for p in "$CAFE_PSK" "$WRONG_PSK" "far-away-123" "s3cret" "right-one-000"; do
	check "secret: not in nmcli's arguments ($p)" '! grep -qF -- "$p" "$W/argv.all"'
	check "secret: not in the events ($p)" '! events | grep -qF -- "$p"'
	check "secret: not in an answer ($p)" '! cat "$W/run/net"/reply.* 2>/dev/null | grep -qF -- "$p"'
done
check "secret: the argument log is not empty (the fake really ran)" 'grep -q "connection up id" "$W/argv.all"'

### wiring
S=aports/lume-net/files/etc/init.d/lume-netd
check "service: runs the daemon" 'grep -q "command=/usr/libexec/lume/netd" $S && grep -q "command_args=run" $S'
check "service: after the frontend, not in the boot path" 'grep -q "after frontend" $S'
check "netd: executable script" '[ -x "$NETD" ]'
check "netd: no nmcli call takes a password" '! grep -n "NMCLI.*psk\|NMCLI.*F_PSK\|NMCLI.*password" "$NETD"'

rm -rf "$W"
echo "failures: $FAILS"
[ "$FAILS" = 0 ]
