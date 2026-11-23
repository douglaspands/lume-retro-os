#!/bin/sh
# Ports (game-experience-tuning D18, task 18.3a): the Lume control folder of the PortMaster
# scripts and the port runner (port-run). Runs under the busybox sh; the parts that need bash
# (the PortMaster scripts are bash) run when bash is there and are skipped otherwise:
#   podman run --rm -v <repo>:/w:ro docker.io/library/bash:5 busybox sh /w/tests/ports/test_ports.sh
set -u
cd "$(dirname "$0")/../.."
REPO=$PWD
CONTROL=$REPO/aports/lume-games/files/usr/share/lume/ports/control
PR=$REPO/aports/lume-games/files/usr/libexec/lume/port-run
W=$(mktemp -d)
FAILS=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; FAILS=$((FAILS + 1)); fi; }
BASH_BIN=$(command -v bash || true)

printf 'MemTotal:         504012 kB\n' > "$W/meminfo-ga36"
printf 'MemTotal:        1005432 kB\n' > "$W/meminfo-r36s"
# the screen as DRM tells it (the host's own screen must not leak in)
mkdir -p "$W/drm/card0-DSI-1"
printf '640x480\n' > "$W/drm/card0-DSI-1/modes"
export LUME_DRM=$W/drm

# --- the control folder, sourced as a port does (control.txt then mod_<CFW>.txt) ---
# $1: the shell, $2: board, $3: uname -m; prints the variables a port reads
profile() {
	LUME_BOARD=$2 LUME_UNAME_M=$3 LUME_MEMINFO=$W/meminfo-$2 controlfolder=$CONTROL "$1" -c '
		. "$controlfolder/control.txt"
		[ -f "$controlfolder/mod_${CFW_NAME}.txt" ] && . "$controlfolder/mod_${CFW_NAME}.txt"
		get_controls
		. "$controlfolder/runtimes/love_11.5/love.txt"
		echo "CFW_NAME=$CFW_NAME"
		echo "DEVICE_NAME=$DEVICE_NAME"
		echo "DEVICE_ARCH=$DEVICE_ARCH"
		echo "DEVICE_RAM=$DEVICE_RAM"
		echo "ANALOG_STICKS=$ANALOG_STICKS"
		echo "directory=$directory"
		echo "ESUDO=[$ESUDO]"
		echo "GPTOKEYB=$GPTOKEYB"
		echo "GPTOKEYB2=$GPTOKEYB2"
		echo "CAPS=$DEVICE_CAPABILITIES"
		echo "GLIBC=$CFW_GLIBC"
		echo "SDLDB=$SDL_GAMECONTROLLERCONFIG_FILE"
		echo "SDL=$sdl_controllerconfig" | head -n 1
		echo "SDLLINES=$(printf "%s\n" "$sdl_controllerconfig" | wc -l | tr -d " ")"
		echo "LOVE_RUN=$LOVE_RUN"
		echo "GODOT_OPTS=$GODOT_OPTS"
		echo "FUNCS=$PM_FUNCS_VERSION"
		pm_platform_helper "bin" && echo "HELPER=ok"
		pm_message "hello" | sed "s/^/MSG=/"
		echo "TTY=$CUR_TTY"
	'
}

for sh in busybox ${BASH_BIN:+"$BASH_BIN"}; do
	if [ "$sh" = busybox ]; then run="busybox sh"; tag=busybox; else run=$sh; tag=bash; fi
	# busybox needs "sh" as the applet: a wrapper keeps profile() to one word
	printf '#!/bin/sh\nexec %s "$@"\n' "$run" > "$W/sh-$tag"
	chmod +x "$W/sh-$tag"
	O=$(profile "$W/sh-$tag" r36s aarch64 2>&1)
	check "$tag r36s: CFW_NAME is Lume" 'echo "$O" | grep -qx "CFW_NAME=Lume"'
	check "$tag r36s: device and arch" 'echo "$O" | grep -qx "DEVICE_NAME=R36S" && echo "$O" | grep -qx "DEVICE_ARCH=aarch64"'
	check "$tag r36s: 1 GiB, 2 sticks" 'echo "$O" | grep -qx "DEVICE_RAM=1" && echo "$O" | grep -qx "ANALOG_STICKS=2"'
	check "$tag: directory is the card" 'echo "$O" | grep -qx "directory=storage/roms"'
	check "$tag: no sudo" 'echo "$O" | grep -qx "ESUDO=\[\]"'
	check "$tag: GPTOKEYB is the Lume client in kill mode" 'echo "$O" | grep -qx "GPTOKEYB=$CONTROL/gptokeyb -1"'
	check "$tag: GPTOKEYB2 has no LD_PRELOAD" 'echo "$O" | grep -qx "GPTOKEYB2=$CONTROL/gptokeyb2 -1"'
	check "$tag: capabilities" 'echo "$O" | grep "^CAPS=" | grep -q "aarch64 640x480 4:3 restore analog_0 analog_1 analog_2 1gb"'
	check "$tag: no glibc" 'echo "$O" | grep -qx "GLIBC=0.0.0"'
	check "$tag: SDL line of the R36S pad first" 'echo "$O" | grep -q "^SDL=06000000091200005336000001000000,R36S Gamepad,a:b0,"'
	check "$tag: SDL mapping without comments" 'echo "$O" | grep -qx "SDLLINES=2"'
	check "$tag: LOVE ports use the system love" 'echo "$O" | grep -qx "LOVE_RUN=/usr/bin/love"'
	check "$tag: mod_Lume sets Godot full screen" 'echo "$O" | grep -qx "GODOT_OPTS=--resolution 640x480 -f"'
	check "$tag: funcs version and helpers" 'echo "$O" | grep -qx "FUNCS=5" && echo "$O" | grep -qx "HELPER=ok" && echo "$O" | grep -qx "MSG=hello"'
	check "$tag: no tty to clear" 'echo "$O" | grep -qx "TTY=/dev/null"'
	check "$tag: nothing on stderr" '! echo "$O" | grep -qi "not found\|syntax\|error"'
	O=$(profile "$W/sh-$tag" ga36 armv7l 2>&1)
	check "$tag ga36: armhf, GA36, 512 MiB is 1 GiB" 'echo "$O" | grep -qx "DEVICE_ARCH=armhf" && echo "$O" | grep -qx "DEVICE_NAME=GA36" && echo "$O" | grep -qx "DEVICE_RAM=1"'
	check "$tag ga36: armhf capability" 'echo "$O" | grep "^CAPS=" | grep -q "^CAPS=armhf "'
done
[ -n "$BASH_BIN" ] || echo "SKIP bash: not installed (the bash checks run in the bash:5 image)"

# bind_directories: a link (no mount)
mkdir -p "$W/game/saves"
controlfolder=$CONTROL busybox sh -c '. "$controlfolder/funcs.txt"; bind_directories "$1/home/.config/Game" "$1/game/saves"' sh "$W"
check "bind_directories links the folder" '[ -L "$W/home/.config/Game" ] && [ "$(readlink "$W/home/.config/Game")" = "$W/game/saves" ]'
check "gptokeyb links to the lume-input client" '[ "$(readlink "$CONTROL/gptokeyb")" = /usr/libexec/lume/gptokeyb ] && [ "$(readlink "$CONTROL/gptokeyb2")" = /usr/libexec/lume/gptokeyb ]'

# --- port-run ---
P=$W/roms/ports
mkdir -p "$P" "$W/home/.local/share"
ln -s "$CONTROL" "$W/home/.local/share/PortMaster"
LOVE_LOG=$W/love.log
printf '#!/bin/sh\necho "$@" >> "%s"\n' "$LOVE_LOG" > "$W/love"
chmod +x "$W/love"
printf '#!/bin/sh\nexec %s "$@"\n' "$([ -n "$BASH_BIN" ] && echo "$BASH_BIN" || echo "busybox sh")" > "$W/port-shell"
chmod +x "$W/port-shell"
mkdir -p "$W/notice"
# a stand-in for lume-persona (D19): records the persona asked and the command, then runs it
PERSONA_LOG=$W/persona.log
printf '#!/bin/sh\necho "$*" >> "%s"\nshift\nexec "$@"\n' "$PERSONA_LOG" > "$W/persona"
chmod +x "$W/persona"
PERSONA_BIN=$W/persona
pr() {
	HOME=$W/home XDG_DATA_HOME= LUME_PORTS_CONTROL=$CONTROL LUME_PORTS_NOTICE=$W/notice \
		LUME_BASH=$W/port-shell LUME_PERSONA=$PERSONA_BIN \
		LUME_LOVE=$W/love LUME_LIB=$W/none LUME_UNAME_M=aarch64 LUME_BOARD=r36s \
		LUME_MEMINFO=$W/meminfo-r36s busybox sh "$PR" "$@"
}

# a port in the PortMaster template: finds the control folder, sources it, records what it sees
cat > "$P/Template Port.sh" <<'EOF'
#!/nonexistent/bash
XDG_DATA_HOME=${XDG_DATA_HOME:-$HOME/.local/share}
if [ -d "/opt/system/Tools/PortMaster/" ]; then
  controlfolder="/opt/system/Tools/PortMaster"
elif [ -d "/opt/tools/PortMaster/" ]; then
  controlfolder="/opt/tools/PortMaster"
elif [ -d "$XDG_DATA_HOME/PortMaster/" ]; then
  controlfolder="$XDG_DATA_HOME/PortMaster"
else
  controlfolder="/roms/ports/PortMaster"
fi
source $controlfolder/control.txt
[ -f "${controlfolder}/mod_${CFW_NAME}.txt" ] && source "${controlfolder}/mod_${CFW_NAME}.txt"
get_controls
GAMEDIR="/$directory/ports/templateport"
{
  echo "pwd=$PWD"
  echo "runner=$PORT_RUNNER"
  echo "cfw=$CFW_NAME"
  echo "folder=$controlfolder"
  echo "gamedir=$GAMEDIR"
  echo "gptokeyb=$GPTOKEYB"
  echo "sdlfile=$SDL_GAMECONTROLLERCONFIG_FILE"
  echo "sdl=${SDL_GAMECONTROLLERCONFIG%%,*}"
} > ran.txt
pm_finish
EOF
pr "$P/Template Port.sh" 2> "$W/err1"
check "port-run: the template port ran (shebang not followed)" '[ -f "$P/ran.txt" ]'
check "port-run: cwd is the script folder" 'grep -qx "pwd=$P" "$P/ran.txt"'
check "port-run: PORT_RUNNER=lume" 'grep -qx "runner=lume" "$P/ran.txt"'
check "port-run: the port found the Lume control folder" 'grep -qx "folder=$W/home/.local/share/PortMaster" "$P/ran.txt" && grep -qx "cfw=Lume" "$P/ran.txt"'
check "port-run: GAMEDIR on the card" 'grep -qx "gamedir=/storage/roms/ports/templateport" "$P/ran.txt"'
check "port-run: GPTOKEYB through the found folder" 'grep -qx "gptokeyb=$W/home/.local/share/PortMaster/gptokeyb -1" "$P/ran.txt"'
check "port-run: SDL mapping exported" 'grep -qx "sdlfile=$W/home/.local/share/PortMaster/gamecontrollerdb.txt" "$P/ran.txt" && grep -qx "sdl=06000000091200005336000001000000" "$P/ran.txt"'
check "port-run: the port runs through lume-persona arkos (D19)" '[ "$(cat "$PERSONA_LOG")" = "arkos $W/port-shell $P/Template Port.sh" ]'

# without lume-persona (or lume-input) the port runs all the same, with the board's pad
rm -f "$P/ran.txt"
: > "$PERSONA_LOG"
PERSONA_BIN=$W/no-such-persona
pr "$P/Template Port.sh" 2> "$W/err1b"
PERSONA_BIN=$W/persona
check "port-run: no lume-persona, the port still runs" '[ -f "$P/ran.txt" ] && [ ! -s "$PERSONA_LOG" ]'

# the glibc check: a port the PortMaster app installed (port.json names its script)
elf() {  # $1 file, $2 e_machine as octal escapes, $3 text inside
	printf '\177ELF\002\001\001\000\000\000\000\000\000\000\000\000\002\000'"$2"'\000\001\000\000\000%s\000' "$3" > "$1"
}
mkport() {  # $1 script, $2 folder, $3 json attr
	mkdir -p "$P/$2"
	printf '#!/bin/bash\necho ran > "%s/%s.ran"\n' "$P" "$2" > "$P/$1"
	printf '{"version": 4, "name": "%s.zip", "items": ["%s", "%s/"], "attr": {%s}}\n' "$2" "$1" "$2" "$3" > "$P/$2/port.json"
}
mkport "Glibc Game.sh" glibcgame '"arch": ["aarch64"], "runtime": null'
elf "$P/glibcgame/game.aarch64" '\267' /lib/ld-linux-aarch64.so.1
: > "$LOVE_LOG"
: > "$PERSONA_LOG"
pr "$P/Glibc Game.sh" 2> "$W/err2"
rc=$?
check "glibc port: not started, exit 3" '[ "$rc" = 3 ] && [ ! -f "$P/glibcgame.ran" ]'
check "glibc port: no persona asked" '[ ! -s "$PERSONA_LOG" ]'
check "glibc port: the notice is shown (en, glibc)" 'grep -qx "$W/notice en glibc" "$LOVE_LOG"'
check "glibc port: one log line, without the port's name" 'grep -q "needs a glibc program" "$W/err2" && ! grep -qi "glibc game\|glibcgame" "$W/err2"'

mkport "Runtime Game.sh" runtimegame '"arch": ["aarch64"], "runtime": ["frt_3.5.2.squashfs"]'
: > "$LOVE_LOG"
pr "$P/Runtime Game.sh" 2> "$W/err3"
rc=$?
check "runtime port: not started, notice says runtime" '[ "$rc" = 3 ] && [ ! -f "$P/runtimegame.ran" ] && grep -q " en runtime$" "$LOVE_LOG"'

mkport "Musl Game.sh" muslgame '"arch": ["aarch64"], "runtime": []'
elf "$P/muslgame/game" '\267' /lib/ld-musl-aarch64.so.1
mkdir -p "$P/muslgame/libs.aarch64"
elf "$P/muslgame/libs.aarch64/libfoo.so.1" '\267' libc.so
pr "$P/Musl Game.sh" 2> "$W/err4"
check "musl port: runs" '[ -f "$P/muslgame.ran" ]'

mkport "Other Arch.sh" otherarch '"arch": ["armhf"]'
elf "$P/otherarch/game.armhf" '\050' /lib/ld-linux-armhf.so.3
pr "$P/Other Arch.sh" 2> "$W/err5"
check "a glibc program of another architecture is not this port's: runs" '[ -f "$P/otherarch.ran" ]'

mkport "Glibc Lib.sh" glibclib '"arch": ["aarch64"]'
mkdir -p "$P/glibclib/libs.aarch64"
elf "$P/glibclib/libs.aarch64/libbar.so" '\267' libc.so.6
pr "$P/Glibc Lib.sh" 2> "$W/err6"
rc=$?
check "a glibc library of this architecture: not started" '[ "$rc" = 3 ] && [ ! -f "$P/glibclib.ran" ]'

printf '#!/bin/sh\necho plain > plain.ran\n' > "$P/Plain.sh"
pr "$P/Plain.sh"
check "a script without port.json runs as before" '[ "$(cat "$P/plain.ran")" = plain ]'

pr 2> "$W/err7"
rc=$?
check "port-run without a script: usage, exit 2" '[ "$rc" = 2 ] && grep -q "usage: port-run" "$W/err7"'

rm -rf "$W"
echo "--- $FAILS failure(s)"
[ "$FAILS" = 0 ]
