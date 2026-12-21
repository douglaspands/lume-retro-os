#!/bin/sh
# lume-launcher 12.5 (D18): SSH over Wi-Fi with the code on the screen, only when turned on,
# only on the Wi-Fi address. Runs in busybox (builder container) with fake ip, dropbear,
# dropbearkey and chpasswd.
set -u
cd "$(dirname "$0")/../.."
SSH_WIFI="busybox sh aports/lume-net/files/usr/libexec/lume/ssh-wifi"
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }

mkdir -p "$W/bin" "$W/net/eth0" "$W/net/wlan0/wireless" "$W/net/p2p-wlan0-0/wireless" "$W/card/lume" "$W/card/ssh"
LOG="$W/cmd.log"
# ip: the address of $W/addr.<dev> (none when the file is missing)
cat > "$W/bin/ip" <<EOF
#!/bin/sh
for a; do dev=\$a; done
[ -f "$W/addr.\$dev" ] && read -r a < "$W/addr.\$dev" && echo "3: \$dev    inet \$a/24 brd 192.168.1.255 scope global wlan0"
exit 0
EOF
# dropbear: logs its arguments, serves until killed
cat > "$W/bin/dropbear" <<EOF
#!/bin/sh
echo "dropbear \$*" >> "$LOG"
exec sleep 100000
EOF
cat > "$W/bin/dropbearkey" <<EOF
#!/bin/sh
echo "dropbearkey \$*" >> "$LOG"
for a; do f=\$a; done
echo hostkey > "\$f"
EOF
# chpasswd: the shadow line it was given ("user:password", -e for an encrypted one)
cat > "$W/bin/chpasswd" <<EOF
#!/bin/sh
read -r line
echo "chpasswd \$* \$line" >> "$LOG"
echo "\$line" > "$W/shadow.console"
EOF
chmod +x "$W/bin/"*

export SETTINGS="$W/card/lume/settings.toml" CODE="$W/card/ssh/wifi-code" \
	KEYS="$W/card/ssh/authorized_keys" HOSTKEY="$W/card/ssh/dropbear_ed25519_host_key" \
	NET_CLASS="$W/net" IP="$W/bin/ip" DROPBEAR="$W/bin/dropbear" DROPBEARKEY="$W/bin/dropbearkey" \
	CHPASSWD="$W/bin/chpasswd" ROOT_SSH="$W/root/.ssh" RUN="$W/run"
running() { [ -f "$W/run/ssh-wifi.pid" ] && kill -0 "$(cat "$W/run/ssh-wifi.pid")" 2>/dev/null; }
last() { grep '^dropbear ' "$LOG" 2>/dev/null | tail -n 1; }
code() { cat "$CODE"; }

# off from the factory: nothing, not even a code
echo 192.168.1.20 > "$W/addr.wlan0"
echo 'language = "pt"' > "$SETTINGS"
$SSH_WIFI apply > /dev/null
check "off: nothing listens" '! running && [ ! -s "$LOG" ] && [ ! -f "$CODE" ]'

# on: a code made on the card, applied to "console", dropbear on the Wi-Fi address only
echo 'ssh_wifi = true' >> "$SETTINGS"
$SSH_WIFI apply > /dev/null
check "on: listening" 'running'
check "code made on the card" 'code | grep -Eq "^[2-9A-HJKMNP-Z]{4}-[2-9A-HJKMNP-Z]{4}$"'
check "code is the password of console" '[ "$(cat "$W/shadow.console")" = "console:$(code)" ]'
check "only on the Wi-Fi address" 'last | grep -q -- "-p 192.168.1.20:22"'
check "root has no empty password here (no -B)" '! last | grep -q -- " -B"'
check "passwords allowed (no -s, no -g)" '! last | grep -Eq -- " -s | -g "'
check "never on every interface" '! last | grep -q "0.0.0.0"'
check "host key made once on the card" '[ -s "$HOSTKEY" ] && [ "$(grep -c "^dropbearkey" "$LOG")" = 1 ]'
check "no keys on the card: none installed" '[ ! -f "$W/root/.ssh/authorized_keys" ]'

# the same code on every apply and after a restart of the service (fixed until asked)
first=$(code)
pid=$(cat "$W/run/ssh-wifi.pid")
$SSH_WIFI apply > /dev/null
check "unchanged: same server, same code" '[ "$(cat "$W/run/ssh-wifi.pid")" = "$pid" ] && [ "$(code)" = "$first" ]'
check "the code is applied once" '[ "$(grep -c "^chpasswd  console:" "$LOG")" = 1 ]'

# the launcher writes a new code ("Generate a new code"): applied without a restart
echo "ABCD-2345" > "$CODE"
$SSH_WIFI apply > /dev/null
check "new code applied" '[ "$(cat "$W/shadow.console")" = "console:ABCD-2345" ] && [ "$(cat "$W/run/ssh-wifi.pid")" = "$pid" ]'

# a broken code file is replaced by a fresh code, never used as a password
echo "x; rm -rf /" > "$CODE"
$SSH_WIFI apply > /dev/null
check "broken code replaced" 'code | grep -Eq "^[2-9A-HJKMNP-Z]{4}-[2-9A-HJKMNP-Z]{4}$" && ! grep -q "rm -rf" "$W/shadow.console"'

# a key on the card (advanced): installed 600 under a 700 dir, without a restart
echo "ssh-ed25519 AAAA test" > "$KEYS"
$SSH_WIFI apply > /dev/null
check "key installed for root" 'cmp -s "$KEYS" "$W/root/.ssh/authorized_keys"'
check "keys file mode 600, dir 700" '[ "$(stat -c %a "$W/root/.ssh/authorized_keys")" = 600 ] && [ "$(stat -c %a "$W/root/.ssh")" = 700 ]'

# the router gives another address: moved, same code
code_now=$(code)
echo 192.168.1.33 > "$W/addr.wlan0"
$SSH_WIFI apply > /dev/null
check "new address, same code" 'running && last | grep -q -- "-p 192.168.1.33:22" && ! kill -0 "$pid" 2>/dev/null && [ "$(code)" = "$code_now" ]'

# Wi-Fi down: stopped, keys removed, "console" locked again; the code stays on the card
rm -f "$W/addr.wlan0"
$SSH_WIFI apply > /dev/null
check "Wi-Fi down: stopped" '! running && [ ! -f "$W/root/.ssh/authorized_keys" ]'
check "console locked again" '[ "$(cat "$W/shadow.console")" = "console:!" ]'
check "the code stays on the card" '[ "$(code)" = "$code_now" ]'

# only a Wi-Fi Direct group up: never there
echo 10.0.0.1 > "$W/addr.p2p-wlan0-0"
$SSH_WIFI apply > /dev/null
check "never on Wi-Fi Direct" '! running'

# back on: the same code again
echo 192.168.1.20 > "$W/addr.wlan0"
$SSH_WIFI apply > /dev/null
check "back on with the same code" 'running && [ "$(cat "$W/shadow.console")" = "console:$code_now" ]'

# turned off in the launcher: stopped
echo 'ssh_wifi = false' > "$SETTINGS"
$SSH_WIFI apply > /dev/null
check "turned off: stopped" '! running'

# the service loop: picks the option up, and stops the server on TERM
echo 'ssh_wifi = true' > "$SETTINGS"
INTERVAL=0.2 $SSH_WIFI watch > /dev/null &
svc=$!
sleep 1
check "watch starts it" 'running'
kill "$svc"
sleep 0.5
check "TERM stops it" '! running'

### game-governor 7.2 (D20) and lume-integration 3.3: a look when woken, and every 60 s as a
### safety net, with no process while off or with the Wi-Fi down
check "rhythm: a look every 60 s by default (the wake request does the rest)" 'grep -qx "INTERVAL=\${INTERVAL:-60}" aports/lume-net/files/usr/libexec/lume/ssh-wifi'
# the "wake" request of the launcher (cmd of the service folder) applies at once, without
# waiting for the round
echo 'ssh_wifi = false' > "$SETTINGS"
INTERVAL=600 $SSH_WIFI watch > /dev/null &
svc=$!
i=0; while [ ! -p "$W/run/ssh-wifi/cmd" ] && [ $i -lt 30 ]; do sleep 0.1; i=$((i + 1)); done
sleep 0.3
check "wake: folder 2750 and FIFO 0620 (the launcher only writes)" '[ "$(stat -c %a "$W/run/ssh-wifi")" = 2750 ] && [ "$(stat -c %a "$W/run/ssh-wifi/cmd")" = 620 ]'
check "state: version 1, the pid of the service, option off, not listening" '[ "$(cat "$W/run/ssh-wifi/state")" = "version 1
pid $svc
option off
listen -" ]'
echo 'ssh_wifi = true' > "$SETTINGS"
check "wake: nothing happens before the request (600 s round)" '! running'
{ echo wake >&4; } 4<>"$W/run/ssh-wifi/cmd"
sleep 0.5
check "wake: the request applies at once" 'running'
check "state: option on, listening on the Wi-Fi address" 'grep -qx "option on" "$W/run/ssh-wifi/state" && grep -qx "listen 192.168.1.20" "$W/run/ssh-wifi/state" && [ "$(stat -c %a "$W/run/ssh-wifi/state")" = 640 ]'
# the same example line of the contract that the launcher's client sends (lume-core wifi.rs)
echo 'ssh_wifi = false' > "$SETTINGS"
{ printf 'wake\n' >&4; } 4<>"$W/run/ssh-wifi/cmd"
sleep 0.5
check "wake: the example line of the contract stops it again" '! running && grep -qx "option off" "$W/run/ssh-wifi/state" && grep -qx "listen -" "$W/run/ssh-wifi/state"'
kill "$svc"; wait "$svc"
check "wake: TERM removes the service folder" '[ ! -e "$W/run/ssh-wifi" ]'
# the NetworkManager hook: a Wi-Fi interface going up wakes the service, the cable does not
H=aports/lume-net/files/etc/NetworkManager/dispatcher.d/91-lume-ssh-wifi
check "hook: executable" '[ -x "$H" ]'
check "hook: only the wake line, only on a Wi-Fi change" 'grep -q "up | down | dhcp4-change" "$H" && grep -q "usb\*" "$H" && grep -q "printf .wake" "$H"'
mkdir -p "$W/hook/ssh-wifi"
mkfifo "$W/hook/ssh-wifi/cmd"
sed "s|/run/lume/ssh-wifi/cmd|$W/hook/ssh-wifi/cmd|" "$H" > "$W/hook/hook.sh"
exec 5<> "$W/hook/ssh-wifi/cmd"
busybox sh "$W/hook/hook.sh" wlan0 up
busybox sh "$W/hook/hook.sh" usb0 up
busybox sh "$W/hook/hook.sh" wlan0 pre-up
read -r -t 2 l1 <&5
check "hook: wlan0 up sends wake" '[ "$l1" = wake ]'
check "hook: usb0 and pre-up send nothing" '! read -r -t 1 l2 <&5'
exec 5<&-
rm -rf "$W/hook"
busybox sh "$H" wlan0 up
rc=$?
check "hook: no service, no FIFO, no error" '[ "$rc" = 0 ]'

# processes in 10 rounds: none while off, none with the Wi-Fi down, only ip while on and up
count() {  # settings-line -> processes started by 10 rounds of the loop
	echo "$1" > "$SETTINGS"
	INTERVAL=0.2 $SSH_WIFI watch > /dev/null &
	svc=$!
	sleep 1
	: & p0=$!
	sleep 2.2
	: & p1=$!
	kill "$svc"; wait "$svc"
	N=$((p1 - p0 - 2))
}
if [ -f /run/.containerenv ] || [ -f /.dockerenv ]; then
	count 'ssh_wifi = false'
	check "off: no process in 10 rounds (saw $N)" '[ $N = 0 ]'
	echo down > "$W/net/wlan0/operstate"
	count 'ssh_wifi = true'
	check "Wi-Fi down: no process in 10 rounds (saw $N)" '[ $N = 0 ]'
	echo up > "$W/net/wlan0/operstate"
	echo "ssh-ed25519 AAAA test" > "$KEYS"
	count ' ssh_wifi = true '
	check "on and serving: only the ip of each round (saw $N for ~11 rounds)" '[ $N -ge 9 ] && [ $N -le 12 ]'
else
	echo "SKIP processes: needs the PID namespace of the builder container"
fi

rm -rf "$W"
[ "$FAILS" = 0 ] && echo "ssh-wifi: all passed"
exit "$FAILS"
