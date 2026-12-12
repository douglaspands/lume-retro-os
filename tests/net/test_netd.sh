#!/bin/sh
# launcher-adjustments 6.2: lume-netd, the root helper of the launcher's Wi-Fi requests, with a
# fake nmcli (a script that logs its arguments and plays NetworkManager from files). Runs in
# busybox (builder container). Covers: the request checks, status, radio on/off kept on the
# card, scan, saved, connect (new network, saved network, open network), the wrong password
# (no profile kept, the old one back), out of range, forget, disconnect, the restore from the
# card, and that the password never shows in any process argument, the log or the answer.
# 6.4: the import of the card files (good, bad, open, several networks, BOM and CRLF, the
# guide left alone), WPS with a fake gdbus (ok, refused, timeout, cancel, open, WEP), forget-all.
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
"connection delete uuid "*) exit 0 ;;
"-t -f UUID,TYPE connection show")
	echo "0b1d0c3e-1111-4222-8333-444455556666:802-11-wireless"
	echo "9f8e7d6c-1111-4222-8333-444455556666:802-3-ethernet"
	echo "5a5a5a5a-1111-4222-8333-444455556666:802-11-wireless"
	exit 0 ;;
"-t -f SSID-HEX device wifi list --rescan no")
	# the networks in range, in uppercase as nmcli prints them
	for r in "$F"/*.range; do [ -e "$r" ] && basename "$r" .range | tr a-f A-F; done
	exit 0 ;;
"device set wlan0 autoconnect yes") exit 0 ;;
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

# The fake gdbus (launcher-adjustments 6.4): wpa_supplicant's D-Bus API. "monitor" says it
# watches, waits for WPS.Start, then prints the signals of $FAKE/wps.signals (the outcome the
# test chose) and stays open like the real one. Every call appends its arguments to argv.log.
cat > "$W/bin/gdbus" <<'EOF'
#!/bin/sh
F=$FAKE
echo "gdbus $*" >> "$F/../argv.log"
case "$*" in
*"--method fi.w1.wpa_supplicant1.GetInterface wlan0")
	echo "(objectpath '/fi/w1/wpa_supplicant1/Interfaces/3',)"; exit 0 ;;
*"--object-path /fi/w1/wpa_supplicant1/Interfaces/3 --method fi.w1.wpa_supplicant1.Interface.WPS.Start {'Role': <'enrollee'>, 'Type': <'pbc'>}")
	: > "$F/wps.started"; exit 0 ;;
*"--object-path /fi/w1/wpa_supplicant1/Interfaces/3 --method fi.w1.wpa_supplicant1.Interface.WPS.Cancel")
	: > "$F/wps.cancelled"; exit 0 ;;
"monitor --system --dest fi.w1.wpa_supplicant1 --object-path /fi/w1/wpa_supplicant1/Interfaces/3")
	echo "Monitoring signals on object /fi/w1/wpa_supplicant1/Interfaces/3 owned by :1.4"
	i=0
	while [ ! -e "$F/wps.started" ] && [ "$i" -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
	[ -f "$F/wps.signals" ] && cat "$F/wps.signals"
	exec sleep 30 ;;
esac
echo "fake gdbus: unexpected: $*" >&2
exit 2
EOF
chmod +x "$W/bin/gdbus"

ME=$(id -un)
export FAKE="$W/fake" LUME_RUN="$W/run" LOGS_RAM="$W/logs" NETD_LIBDIR="$PWD/aports/lume-core/files/usr/libexec/lume" \
	NMCLI="$W/bin/nmcli" NETD_DIR="$W/run/net" NETD_WORK="$W/run/net-work" NETD_USER="$ME" \
	NETD_GROUP="$(id -gn)" NM_CONN="$W/nm" NETD_CARD="$W/card/network" NETD_UUID="$W/uuid" \
	NETD_WAIT=5 NETD_NM_TRIES=1 GDBUS="$W/bin/gdbus" \
	NETD_README="$PWD/aports/lume-net/files/usr/share/lume/LEIA-ME-rede.txt"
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
	echo "$ANSWER" >> "$W/answers.all"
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
check "daemon: the guide of the card folder put there" 'cmp -s "$NETD_README" "$W/card/network/LEIA-ME.txt"'
echo "my notes" > "$W/card/network/LEIA-ME.txt"
LUME_NETD_LIB= timeout 1 busybox sh "$NETD" run > /dev/null 2>&1
check "daemon: a guide already there is not touched" '[ "$(cat "$W/card/network/LEIA-ME.txt")" = "my notes" ]'
cp "$NETD_README" "$W/card/network/LEIA-ME.txt"
mkdir -p "$W/run/net-work"

hexof() { printf '%s' "$1" | od -An -v -tx1 | tr -d ' \n'; }
saved_card() { [ -f "$W/card/network/$1.wifi" ] && [ -f "$W/nm/lume-wifi-$1.nmconnection" ]; }

### import of the card files (launcher-adjustments 6.4)
C=$W/card/network
CARD_HEX=$(hexof CardNet) TWO_HEX=$(hexof "Two Words ") OPEN1_HEX=$(hexof OpenOne)
EARLY_HEX=$(hexof Early) UPPER_HEX=$(hexof Upper)
CARD_PSK='card-pass-1'
TWO_PSK='pw with spaces'
EARLY_PSK='early=pass:1'
BAD_PSK='1234'
echo 'psk=card-pass-1' > "$W/fake/$CARD_HEX.psk"; : > "$W/fake/$CARD_HEX.range"
# another network is connected: the card's one still takes over (recommendation 3)
echo enabled > "$W/fake/radio"
echo "$HOME_HEX" > "$W/fake/active"; echo "wlan0:wifi:connected" > "$W/fake/dev"
# Portuguese keys, a BOM and Windows line ends
printf '\357\273\277rede = CardNet\r\nsenha = %s\r\n' "$CARD_PSK" > "$C/casa.txt"
# several networks, quotes, a comment, other keys, an open network, a line without a separator
printf '%s\n' '# my networks' "${TAB}Name: \"Two Words \"${TAB}" "Password: '$TWO_PSK'" 'just a line' '' 'SSID=OpenOne' > "$C/redes.txt"
# a password before the name; "=" and ":" inside the password; an uppercase extension
printf 'pass = %s\nnetwork = Early\n' "$EARLY_PSK" > "$C/early.TXT"
printf 'NOMBRE: Upper\nContraseña = upper-pass-9\n' > "$C/upper.txt"
# refused: a short password (Spanish keys), a name of 33 bytes, an empty name
printf 'red = Vizinho\nclave = %s\n' "$BAD_PSK" > "$C/vizinho.txt"
printf 'ssid = %s\n' "$(printf '%033d' 0)" > "$C/long.txt"
printf 'nome =\nsenha = 12345678\n' > "$C/empty.txt"
# not network files: no name line
printf 'hello: world\npassword = notanetwork\n' > "$C/notes.txt"
echo "ssid x" > "$C/other.wifi.bak"
request "verb import"
check "import: ok" '[ "$(first)" = ok ]'
check "import: every good network added" 'has "added $CARD_HEX" && has "added $TWO_HEX" && has "added $OPEN1_HEX" && has "added $EARLY_HEX" && has "added $UPPER_HEX"'
check "import: added once each" '[ "$(echo "$ANSWER" | grep -c "^added ")" = 5 ]'
check "import: saved as card networks and profiles" 'saved_card "$CARD_HEX" && saved_card "$TWO_HEX" && saved_card "$OPEN1_HEX" && saved_card "$EARLY_HEX" && saved_card "$UPPER_HEX"'
check "import: passwords as written" 'grep -qxF "psk $CARD_PSK" "$C/$CARD_HEX.wifi" && grep -qxF "psk $TWO_PSK" "$C/$TWO_HEX.wifi" && grep -qxF "psk $EARLY_PSK" "$C/$EARLY_HEX.wifi" && grep -qxF "psk upper-pass-9" "$C/$UPPER_HEX.wifi"'
check "import: open network without a password" '[ "$(cat "$C/$OPEN1_HEX.wifi")" = "ssid $OPEN1_HEX" ] && ! grep -q wifi-security "$W/nm/lume-wifi-$OPEN1_HEX.nmconnection"'
check "import: good files leave the card" '[ ! -e "$C/casa.txt" ] && [ ! -e "$C/redes.txt" ] && [ ! -e "$C/early.TXT" ] && [ ! -e "$C/upper.txt" ]'
check "import: bad password reported with the file name" 'has "bad password $(hexof vizinho.txt)"'
check "import: bad names reported" 'has "bad name $(hexof long.txt)" && has "bad name $(hexof empty.txt)"'
check "import: bad files stay, nothing of them saved" '[ -f "$C/vizinho.txt" ] && [ -f "$C/long.txt" ] && [ -f "$C/empty.txt" ] && [ ! -e "$C/$(hexof Vizinho).wifi" ]'
check "import: files without a name line untouched, not reported" 'cmp -s "$NETD_README" "$C/LEIA-ME.txt" && [ -f "$C/notes.txt" ] && [ -f "$C/other.wifi.bak" ] && [ "$(echo "$ANSWER" | grep -c "^bad ")" = 3 ]'
check "import: the network in range connected over the other one" 'has "connected $CARD_HEX" && [ "$(cat "$W/fake/active")" = "$CARD_HEX" ]'
check "import: logged without names" 'events | grep -q " wifi OK import: networks=5$" && events | grep -q " wifi FAIL import: a card file refused (password)$" && events | grep -q " wifi OK import: connected$"'
request "verb import"
check "import: nothing new, bad files reported again" '[ "$(first)" = ok ] && ! has "added $CARD_HEX" && has "bad password $(hexof vizinho.txt)"'
# a network in range with the wrong password in the file: saved, the failure reported
echo 'psk=the-right-one' > "$W/fake/$(hexof WrongPass).psk"; : > "$W/fake/$(hexof WrongPass).range"
printf 'name = WrongPass\npassword = not-the-right-one\n' > "$C/wrong.txt"
request "verb import"
check "import: wrong password saved and reported" 'has "added $(hexof WrongPass)" && has "failed $(hexof WrongPass) auth" && saved_card "$(hexof WrongPass)" && [ ! -e "$C/wrong.txt" ]'
rm -f "$C/vizinho.txt" "$C/long.txt" "$C/empty.txt" "$C/notes.txt" "$C/other.wifi.bak"
request "verb import"
check "import: an empty folder is ok" '[ "$ANSWER" = ok ]'
check "import: the guide alone gives nothing" 'import_parse check "$NETD_README" && [ "$NAMES" = 0 ]'

### WPS by the router's button
WPS_HEX=$(hexof wpsnet)
WPS_PSK='wps-Secret 99'
echo 'psk=wps-Secret\s99' > "$W/fake/$WPS_HEX.psk"; : > "$W/fake/$WPS_HEX.range"
bytes() { printf '%s' "$1" | od -An -v -tx1 | tr -s ' \n' '  ' | sed 's/^ *//; s/ *$//; s/ /, 0x/g; s/^/0x/'; }
SIG=/fi/w1/wpa_supplicant1/Interfaces/3
wps_reset() { rm -f "$W/fake/wps.started" "$W/fake/wps.cancelled" "$W/fake/wps.signals"; }
# wps_wait: wps-status until the job is over (at most ~10 s)
wps_wait() {
	local i=0
	while [ "$i" -lt 100 ]; do
		request "verb wps-status"
		case "$ANSWER" in *"wps running"*) sleep 0.1; i=$((i + 1)) ;; *) return 0 ;; esac
	done
}
request "verb wps-status"
check "wps: idle before any" '[ "$ANSWER" = "ok
wps idle" ]'

wps_reset
printf '%s\n' \
	"$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Event ('m2d', @a{sv} {})" \
	"$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Event ('fail', {'config_error': <int32 12>})" > "$W/fake/wps.signals"
request "verb wps"
check "wps refused: started at once" '[ "$ANSWER" = ok ]'
wps_wait
check "wps refused: outcome" 'has "wps fail refused" && [ -e "$W/fake/wps.cancelled" ]'

wps_reset
printf '%s\n' \
	"$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Event ('m2d', @a{sv} {})" \
	"$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Credentials ({'BSSID': <[byte 0x00, 0x11, 0x22, 0x33, 0x44, 0x55]>, 'SSID': <[byte $(bytes wpsnet)]>, 'AuthType': <['wpa-psk', 'wpa2-psk']>, 'EncrType': <['aes']>, 'Key': <[byte $(bytes "$WPS_PSK")]>, 'KeyIndex': <uint32 0>},)" \
	"$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Event ('success', @a{sv} {})" > "$W/fake/wps.signals"
rm -f "$W/fake/active"
request "verb wps"
request "verb wps"
check "wps: a second start while one runs is ok" '[ "$ANSWER" = ok ]'
request "verb wps-status"
check "wps: running with the seconds left" 'echo "$ANSWER" | grep -qE "^wps (running (1[01][0-9]|120)|ok .*)$"'
wps_wait
check "wps ok: network saved and connected" 'has "wps ok $WPS_HEX 1" && [ "$(cat "$W/fake/active")" = "$WPS_HEX" ]'
check "wps ok: saved like the others" 'saved_card "$WPS_HEX" && grep -qxF "psk $WPS_PSK" "$C/$WPS_HEX.wifi" && grep -qxF "psk=wps-Secret\\s99" "$W/nm/lume-wifi-$WPS_HEX.nmconnection"'
check "wps ok: the device was disconnected first, autoconnect back" 'grep -qx "device disconnect wlan0" "$W/argv.log" && grep -qx "device set wlan0 autoconnect yes" "$W/argv.log"'
check "wps ok: not cancelled" '[ ! -e "$W/fake/wps.cancelled" ]'
check "wps ok: logged without the network" 'events | grep -q " wifi OK wps: network saved$"'

wps_reset
NETD_WPS_TIME=2
request "verb wps"
wps_wait
check "wps timeout: outcome and cancel" 'has "wps fail timeout" && [ -e "$W/fake/wps.cancelled" ]'
check "wps timeout: logged" 'events | grep -q " wifi FAIL wps: timeout$"'

wps_reset
NETD_WPS_TIME=60
request "verb wps"
request "verb wps-cancel"
check "wps cancel: ok" '[ "$ANSWER" = ok ]'
wps_wait
check "wps cancel: outcome" 'has "wps fail cancelled" && [ -e "$W/fake/wps.cancelled" ]'
NETD_WPS_TIME=120

wps_reset
# an open network by WPS; then WEP, refused as an error
printf '%s\n' "$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Credentials ({'SSID': <[byte $(bytes wpsopen)]>, 'AuthType': <['open']>, 'Key': <@ay []>},)" > "$W/fake/wps.signals"
: > "$W/fake/$(hexof wpsopen).range"
request "verb wps"
wps_wait
check "wps open network: saved without a password" 'has "wps ok $(hexof wpsopen) 1" && [ "$(cat "$C/$(hexof wpsopen).wifi")" = "ssid $(hexof wpsopen)" ]'
wps_reset
printf '%s\n' "$SIG: fi.w1.wpa_supplicant1.Interface.WPS.Credentials ({'SSID': <[byte 0x77]>, 'AuthType': <['shared']>, 'Key': <[byte 0x61, 0x62, 0x63, 0x64, 0x65]>},)" > "$W/fake/wps.signals"
request "verb wps"
wps_wait
check "wps WEP: refused as an error, nothing saved" 'has "wps fail error" && [ ! -e "$C/77.wifi" ]'

rm -f "$W/fake/dev"
request "verb wps"
check "wps: no dongle" '[ "$ANSWER" = "fail nodevice" ]'
echo "wlan0:wifi:disconnected" > "$W/fake/dev"
check "wps: the key never on gdbus' arguments" '! grep -F "$(bytes "$WPS_PSK")" "$W/argv.log"'

### forget all
echo on > "$C/radio"
N_WIFI=$(ls "$C" | grep -c "\.wifi$")
request "verb forget-all"
check "forget-all: ok with the count" '[ "$(first)" = ok ] && [ "$N_WIFI" -gt 5 ] && has "forgot $N_WIFI"'
check "forget-all: no network left on the card nor as a profile" '[ -z "$(ls "$C" | grep "\.wifi$")" ] && [ -z "$(ls "$W/nm")" ]'
check "forget-all: the radio state and the guide stay" '[ "$(cat "$C/radio")" = on ] && [ -f "$C/LEIA-ME.txt" ]'
check "forget-all: every Wi-Fi profile of NetworkManager deleted, not the cable" 'grep -qx "connection delete uuid 0b1d0c3e-1111-4222-8333-444455556666" "$W/argv.log" && grep -qx "connection delete uuid 5a5a5a5a-1111-4222-8333-444455556666" "$W/argv.log" && ! grep -q "delete uuid 9f8e7d6c" "$W/argv.log"'
request "verb saved"
check "forget-all: saved is empty" '[ "$ANSWER" = ok ]'

### the password never in a process argument, a log or an answer (over the whole run)
cat "$W/argv.log" >> "$W/argv.all"
for p in "$CAFE_PSK" "$WRONG_PSK" "far-away-123" "s3cret" "right-one-000" "$CARD_PSK" "$TWO_PSK" \
	"$EARLY_PSK" "upper-pass-9" "not-the-right-one" "$WPS_PSK" "$(hexof "$WPS_PSK")"; do
	check "secret: not in nmcli's or gdbus' arguments ($p)" '! grep -qF -- "$p" "$W/argv.all"'
	check "secret: not in the events ($p)" '! events | grep -qF -- "$p"'
	check "secret: not in an answer ($p)" '! cat "$W/run/net"/reply.* "$W/answers.all" 2>/dev/null | grep -qF -- "$p"'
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
