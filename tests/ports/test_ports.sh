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
	HOME=$W/home LUME_BYPATH=$W/bypath LUME_BOARD=$2 LUME_UNAME_M=$3 LUME_MEMINFO=$W/meminfo-$2 \
		LUME_GLIBC_BASE=${GBASE:-$W/nobase} controlfolder=$CONTROL "$1" -c '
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
		echo "DEVICE=$DEVICE"
		echo "PARAM=$param_device"
		echo "RALOC=$raloc"
		echo "RACONF=$raconf"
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

# the ArkOS persona's link of the by-path folder (lume-input's udev rule makes it)
mkdir -p "$W/bypath" "$W/home"
: > "$W/bypath/platform-odroidgo3-joypad-event-joystick"
PERSONA_LINE='190000004b4800000011000000010000,GO-Super Gamepad,a:b1,b:b0,back:b12,dpdown:b9,dpleft:b10,dpright:b11,dpup:b8,guide:b16,leftshoulder:b4,leftstick:b14,lefttrigger:b6,leftx:a0,lefty:a1,rightshoulder:b5,rightstick:b15,righttrigger:b7,rightx:a2,righty:a3,start:b13,x:b2,y:b3,platform:Linux,'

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
	check "$tag: SDL line of the ArkOS pad (GO-Super Gamepad), PortMaster's own" 'echo "$O" | grep -qx "SDL=$PERSONA_LINE"'
	check "$tag: SDL mapping without comments, one line" 'echo "$O" | grep -qx "SDLLINES=1"'
	check "$tag: DEVICE and param_device as PortMaster sets them for the pad" 'echo "$O" | grep -qx "DEVICE=190000004b4800000011000000010000" && echo "$O" | grep -qx "PARAM=ogs"'
	check "$tag: RetroArch location and config" 'echo "$O" | grep -qx "RALOC=/usr/bin" && echo "$O" | grep -qx "RACONF=--config $W/home/.config/retroarch/retroarch.cfg"'
	check "$tag: LOVE ports use the system love" 'echo "$O" | grep -qx "LOVE_RUN=/usr/bin/love"'
	check "$tag: mod_Lume sets Godot full screen" 'echo "$O" | grep -qx "GODOT_OPTS=--resolution 640x480 -f"'
	check "$tag: funcs version and helpers" 'echo "$O" | grep -qx "FUNCS=5" && echo "$O" | grep -qx "HELPER=ok" && echo "$O" | grep -qx "MSG=hello"'
	check "$tag: no tty to clear" 'echo "$O" | grep -qx "TTY=/dev/null"'
	check "$tag: nothing on stderr" '! echo "$O" | grep -qi "not found\|syntax\|error"'
	O=$(profile "$W/sh-$tag" ga36 armv7l 2>&1)
	check "$tag ga36: armhf, GA36, 512 MiB is 1 GiB" 'echo "$O" | grep -qx "DEVICE_ARCH=armhf" && echo "$O" | grep -qx "DEVICE_NAME=GA36" && echo "$O" | grep -qx "DEVICE_RAM=1"'
	check "$tag ga36: armhf capability" 'echo "$O" | grep "^CAPS=" | grep -q "^CAPS=armhf "'
	# inside the namespace of a glibc port the base is mounted: CFW_GLIBC is its version
	mkdir -p "$W/gbase"
	printf '2.36\n' > "$W/gbase/VERSION"
	O=$(GBASE=$W/gbase profile "$W/sh-$tag" r36s aarch64 2>&1)
	check "$tag: CFW_GLIBC is the base's version when it is mounted" 'echo "$O" | grep -qx "GLIBC=2.36" && ! echo "$O" | grep -qi "not found\|syntax\|error"'
	printf '2.36; rm -rf /\n' > "$W/gbase/VERSION"
	O=$(GBASE=$W/gbase profile "$W/sh-$tag" r36s aarch64 2>&1)
	check "$tag: a VERSION that is not a version is ignored" 'echo "$O" | grep -qx "GLIBC=0.0.0"'
done
[ -n "$BASH_BIN" ] || echo "SKIP bash: not installed (the bash checks run in the bash:5 image)"

# bind_directories: a link (no mount)
mkdir -p "$W/game/saves"
controlfolder=$CONTROL busybox sh -c '. "$controlfolder/funcs.txt"; bind_directories "$1/home/.config/Game" "$1/game/saves"' sh "$W"
check "bind_directories links the folder" '[ -L "$W/home/.config/Game" ] && [ "$(readlink "$W/home/.config/Game")" = "$W/game/saves" ]'
check "gptokeyb links to the lume-input client" '[ "$(readlink "$CONTROL/gptokeyb")" = /usr/libexec/lume/gptokeyb ] && [ "$(readlink "$CONTROL/gptokeyb2")" = /usr/libexec/lume/gptokeyb ]'
check "the control folder's libs is the card's PortMaster/libs" '[ "$(readlink "$CONTROL/libs")" = /storage/roms/ports/PortMaster/libs ]'

# the scripts' `$ESUDO mount <libs>/<runtime>.squashfs <dir>` only asks lume-glibc whether
# port-run had it mounted; umount does nothing
printf '#!/bin/sh\necho "$*" >> "%s"\n[ "$2" = frt_3.5.2 ] || exit 79\n' "$W/rtcheck.log" > "$W/rtcheck"
chmod +x "$W/rtcheck"
for sh in busybox ${BASH_BIN:+"$BASH_BIN"}; do
	if [ "$sh" = busybox ]; then run="busybox sh"; else run=$sh; fi
	: > "$W/rtcheck.log"
	ESUDO= LUME_GLIBC=$W/rtcheck controlfolder=$CONTROL $run -c '. "$controlfolder/funcs.txt"
		$ESUDO umount "$controlfolder/libs/frt_3.5.2.squashfs" || echo umount-failed
		$ESUDO mount "$controlfolder/libs/frt_3.5.2.squashfs" "$HOME/godot" && echo mounted
		$ESUDO mount -t squashfs "/x/libs/other_1.squashfs" "$HOME/other" || echo "other=$?"
		$ESUDO umount "$HOME/godot" && echo unmounted' > "$W/rtcheck.out" 2>&1
	check "funcs ($sh): mount of a runtime calls lume-glibc runtime NAME" '[ "$(cat "$W/rtcheck.log")" = "runtime frt_3.5.2
runtime other_1" ]'
	check "funcs ($sh): its answer is mount's (0 mounted, 79 not)" 'grep -qx mounted "$W/rtcheck.out" && grep -qx "other=79" "$W/rtcheck.out"'
	check "funcs ($sh): umount is a no-op" 'grep -qx unmounted "$W/rtcheck.out" && ! grep -q umount-failed "$W/rtcheck.out"'
done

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
PR_HOME=$W/home
PORTHOME_BIN=$W/no-port-home
PORTSYNC_BIN=$W/no-port-sync
# a stand-in for lume-glibc: records its arguments, the glvnd folder and the Vulkan variables
# (lume-gpu 4.19), then runs the command
GLIBC_LOG=$W/glibc.log
printf '#!/bin/sh\necho "$*" >> "%s"\necho "egl=$__EGL_VENDOR_LIBRARY_DIRS" >> "%s"\necho "vk=$VK_DRIVER_FILES pan=$PAN_I_WANT_A_BROKEN_VULKAN_DRIVER" >> "%s"\nwhile [ "$1" != -- ]; do shift; done\nshift\nexec "$@"\n' \
	"$GLIBC_LOG" "$GLIBC_LOG" "$GLIBC_LOG" > "$W/lume-glibc"
chmod +x "$W/lume-glibc"
GLIBC_BIN=$W/lume-glibc
UNAME_M=aarch64
BOARD=r36s
pr() {
	HOME=$PR_HOME XDG_DATA_HOME= LUME_PORTS_CONTROL=$CONTROL LUME_PORTS_NOTICE=$W/notice \
		LUME_BASH=$W/port-shell LUME_PERSONA=$PERSONA_BIN LUME_PORT_HOME=$PORTHOME_BIN \
		LUME_PORT_SYNC=$PORTSYNC_BIN LUME_GLIBC=$GLIBC_BIN LUME_BOOT=$W/boot \
		LUME_PORTS_ROOT=${LUME_PORTS_ROOT_T:-$P} __EGL_VENDOR_LIBRARY_DIRS= VK_DRIVER_FILES= PAN_I_WANT_A_BROKEN_VULKAN_DRIVER= \
		LUME_LOVE=$W/love LUME_LIB=$W/none LUME_UNAME_M=$UNAME_M LUME_BOARD=$BOARD \
		LUME_PORT_GLIBC_MARK=$W/glibc.mark FRONTEND_LOG=$W/frontend.log \
		LUME_MEMINFO=$W/meminfo-r36s busybox sh "$PR" "$@"
}
# the glibc slot on BOOT (node 3.2): listed in SLOTS with its file
SHA=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
glibc_slot_on() {  # $1 console
	mkdir -p "$W/boot/$1/slot"
	printf 'lume-slots 1\nbuild x\nconsole %s\nslot glibc slot/glibc-%.12s %s 4 -\nend x\n' "$1" "$SHA" "$SHA" > "$W/boot/$1/SLOTS"
	printf 'hsqs' > "$W/boot/$1/slot/glibc-$(printf %.12s "$SHA")"
}
glibc_slot_off() { rm -rf "$W/boot"; }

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
check "port-run: SDL mapping exported" 'grep -qx "sdlfile=$W/home/.local/share/PortMaster/gamecontrollerdb.txt" "$P/ran.txt" && grep -qx "sdl=190000004b4800000011000000010000" "$P/ran.txt"'

# the user's own controller database wins, as in PortMaster's control.txt
mkdir -p "$W/home/.config/SDL-GameControllerDB"
printf '# mine\n03000000deadbeef00000000000000aa,My Pad,a:b0,platform:Linux,\n' > "$W/home/.config/SDL-GameControllerDB/gamecontrollerdb.txt"
rm -f "$P/ran.txt"
pr "$P/Template Port.sh" 2> "$W/err1c"
check "port-run: the user's controller database is the SDL file" 'grep -qx "sdlfile=$W/home/.config/SDL-GameControllerDB/gamecontrollerdb.txt" "$P/ran.txt" && grep -qx "sdl=03000000deadbeef00000000000000aa" "$P/ran.txt"'
rm -rf "$W/home/.config/SDL-GameControllerDB"
rm -f "$P/ran.txt"
: > "$PERSONA_LOG"
pr "$P/Template Port.sh" 2> "$W/err1d"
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
# (psp-n64-portmaster D7) the environment follows the loader of the port's programs: glibc of
# this arch and the glibc slot on BOOT -> lume-glibc run; no slot -> the "base" notice
mkport "Glibc Game.sh" glibcgame '"arch": ["aarch64"], "runtime": null'
elf "$P/glibcgame/game.aarch64" '\267' /lib/ld-linux-aarch64.so.1
glibc_slot_off
: > "$LOVE_LOG"
: > "$PERSONA_LOG"
: > "$GLIBC_LOG"
pr "$P/Glibc Game.sh" 2> "$W/err2"
rc=$?
check "glibc port, no glibc slot: not started, exit 3" '[ "$rc" = 3 ] && [ ! -f "$P/glibcgame.ran" ]'
check "glibc port, no glibc slot: no persona, no lume-glibc" '[ ! -s "$PERSONA_LOG" ] && [ ! -s "$GLIBC_LOG" ]'
check "glibc port, no glibc slot: the notice is shown (en, base)" '[ "$(cat "$LOVE_LOG")" = "$W/notice en base" ]'
check "glibc port, no glibc slot: one log line, without the port's name" '[ "$(wc -l < "$W/err2")" = 1 ] && grep -q "needs the glibc base" "$W/err2" && ! grep -qi "glibc game\|glibcgame" "$W/err2"'

# the slot listed but its file missing: no base either
glibc_slot_on r36s
rm -f "$W/boot/r36s/slot/glibc-"*
: > "$LOVE_LOG"
pr "$P/Glibc Game.sh" 2> "$W/err2b"
rc=$?
check "glibc port, slot file missing: base notice" '[ "$rc" = 3 ] && [ ! -f "$P/glibcgame.ran" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en base" ]'

# the slot of another console does not count
glibc_slot_off
glibc_slot_on ga36
: > "$LOVE_LOG"
pr "$P/Glibc Game.sh" 2> "$W/err2c"
rc=$?
check "glibc port, only another console's slot: base notice" '[ "$rc" = 3 ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en base" ]'

# no lume-glibc installed (the vm): no base
glibc_slot_off
glibc_slot_on r36s
GLIBC_BIN=$W/no-lume-glibc
: > "$LOVE_LOG"
pr "$P/Glibc Game.sh" 2> "$W/err2d"
rc=$?
GLIBC_BIN=$W/lume-glibc
check "glibc port, no lume-glibc: base notice" '[ "$rc" = 3 ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en base" ]'

# the slot there (SLOTS.old counts too): through lume-glibc, persona outside, bash inside
: > "$LOVE_LOG"
: > "$PERSONA_LOG"
: > "$GLIBC_LOG"
pr "$P/Glibc Game.sh" 2> "$W/err2e"
rc=$?
check "glibc port, slot present: it ran" '[ "$rc" = 0 ] && [ -f "$P/glibcgame.ran" ] && [ ! -s "$LOVE_LOG" ]'
check "glibc port: lume-glibc run PORT_DIR -- bash SCRIPT, no runtime" '[ "$(sed -n 1p "$GLIBC_LOG")" = "run $P/glibcgame -- $W/port-shell $P/Glibc Game.sh" ]'
check "glibc port: glvnd finds the base's Mesa" '[ "$(sed -n 2p "$GLIBC_LOG")" = "egl=/opt/lume-glibc/usr/share/glvnd/egl_vendor.d" ]'
check "glibc port: lume-persona arkos around lume-glibc" '[ "$(cat "$PERSONA_LOG")" = "arkos $W/lume-glibc run $P/glibcgame -- $W/port-shell $P/Glibc Game.sh" ]'
check "glibc port: the log line names no port" 'grep -q "glibc port, through lume-glibc" "$W/err2e" && ! grep -qi "glibc game\|glibcgame" "$W/err2e"'
check "glibc port on the R36S: Vulkan through the base's PanVK ICD, never the system's" '[ "$(sed -n 3p "$GLIBC_LOG")" = "vk=/opt/lume-glibc/usr/share/vulkan/icd.d/panfrost_icd.aarch64.json pan=1" ]'
mv "$W/boot/r36s/SLOTS" "$W/boot/r36s/SLOTS.old"
rm -f "$P/glibcgame.ran"
pr "$P/Glibc Game.sh" 2> /dev/null
check "glibc port: the slot in SLOTS.old counts" '[ -f "$P/glibcgame.ran" ]'
mv "$W/boot/r36s/SLOTS.old" "$W/boot/r36s/SLOTS"

# the port's folder is passed by its real path (lume-glibc checks it lexically)
ln -s "$P" "$W/ports-link"
rm -f "$P/glibcgame.ran"
: > "$GLIBC_LOG"
pr "$W/ports-link/Glibc Game.sh" 2> /dev/null
check "glibc port through a linked folder: PORT_DIR is the real path" '[ "$(sed -n 1p "$GLIBC_LOG")" = "run $P/glibcgame -- $W/port-shell $W/ports-link/Glibc Game.sh" ]'

# a musl port: no lume-glibc, no glvnd variable
mkport "Plain Musl.sh" plainmusl '"arch": ["aarch64"]'
elf "$P/plainmusl/game.aarch64" '\267' /lib/ld-musl-aarch64.so.1
: > "$GLIBC_LOG"
: > "$PERSONA_LOG"
pr "$P/Plain Musl.sh" 2> /dev/null
check "musl port with the base there: straight, base not mounted" '[ -f "$P/plainmusl.ran" ] && [ ! -s "$GLIBC_LOG" ] && [ "$(cat "$PERSONA_LOG")" = "arkos $W/port-shell $P/Plain Musl.sh" ]'

# a runtime of PortMaster (Godot frt): mounted by lume-glibc run --runtime, before the drop
mkport "Runtime Game.sh" runtimegame '"arch": ["aarch64"], "runtime": ["frt_3.5.2.squashfs"]'
: > "$LOVE_LOG"
pr "$P/Runtime Game.sh" 2> "$W/err3"
rc=$?
check "runtime port, runtime not on the card: not started, notice says runtime" '[ "$rc" = 3 ] && [ ! -f "$P/runtimegame.ran" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en runtime" ]'
check "runtime port, runtime not on the card: the reason in the log" 'grep -q "runtime frt_3.5.2 is not on the card" "$W/err3"'
mkdir -p "$P/PortMaster/libs"
printf 'hsqs' > "$P/PortMaster/libs/frt_3.5.2.squashfs"
: > "$GLIBC_LOG"
pr "$P/Runtime Game.sh" 2> "$W/err3b"
rc=$?
check "runtime port: through lume-glibc run --runtime frt_3.5.2" '[ "$rc" = 0 ] && [ -f "$P/runtimegame.ran" ] && [ "$(sed -n 1p "$GLIBC_LOG")" = "run --runtime frt_3.5.2 $P/runtimegame -- $W/port-shell $P/Runtime Game.sh" ]'
# the PortMaster format of older ports: one string
mkport "Runtime Str.sh" runtimestr '"runtime": "frt_3.5.2.squashfs", "arch": ["aarch64"]'
: > "$GLIBC_LOG"
pr "$P/Runtime Str.sh" 2> /dev/null
check "runtime as a string: --runtime too" '[ -f "$P/runtimestr.ran" ] && grep -q "^run --runtime frt_3.5.2 $P/runtimestr -- " "$GLIBC_LOG"'
# a runtime lume-glibc does not know: nothing runs
mkport "Runtime Unknown.sh" runtimeunknown '"arch": ["aarch64"], "runtime": ["mono-6.12.0.122-aarch64.squashfs"]'
printf 'hsqs' > "$P/PortMaster/libs/mono-6.12.0.122-aarch64.squashfs"
: > "$LOVE_LOG"
: > "$GLIBC_LOG"
pr "$P/Runtime Unknown.sh" 2> "$W/err3c"
rc=$?
check "unknown runtime: not started, runtime notice, nothing executed" '[ "$rc" = 3 ] && [ ! -f "$P/runtimeunknown.ran" ] && [ ! -s "$GLIBC_LOG" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en runtime" ] && grep -q "does not support" "$W/err3c"'
# the runtime there but no base: the base notice
glibc_slot_off
: > "$LOVE_LOG"
pr "$P/Runtime Game.sh" 2> /dev/null
rc=$?
check "runtime port without the base: base notice" '[ "$rc" = 3 ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en base" ]'
glibc_slot_on r36s
# LOVE: the control folder's own runtime, the system's LOVE: straight, no lume-glibc
mkport "Love Game.sh" lovegame '"runtime": ["love_11.5"]'
: > "$GLIBC_LOG"
: > "$LOVE_LOG"
pr "$P/Love Game.sh" 2> /dev/null
check "LOVE runtime: straight on the system" '[ -f "$P/lovegame.ran" ] && [ ! -s "$GLIBC_LOG" ] && [ ! -s "$LOVE_LOG" ]'

# an aarch64-only port on the armv7 GA36 (with its armhf slot): the arch notice
mkport "Arm64 Only.sh" arm64only '"arch": ["aarch64"]'
elf "$P/arm64only/game.aarch64" '\267' /lib/ld-linux-aarch64.so.1
glibc_slot_on ga36
UNAME_M=armv7l
BOARD=ga36
: > "$LOVE_LOG"
: > "$GLIBC_LOG"
pr "$P/Arm64 Only.sh" 2> "$W/err11"
rc=$?
check "aarch64-only port on the GA36: not started, arch notice, nothing executed" '[ "$rc" = 3 ] && [ ! -f "$P/arm64only.ran" ] && [ ! -s "$GLIBC_LOG" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en arch" ]'
check "aarch64-only port on the GA36: the reason in the log" 'grep -q "no program for this console.s architecture (armv7l)" "$W/err11"'
# an armhf glibc port on the GA36: through lume-glibc
mkport "Armhf Game.sh" armhfgame '"arch": ["armhf"]'
elf "$P/armhfgame/game.armhf" '\050' /lib/ld-linux-armhf.so.3
: > "$GLIBC_LOG"
pr "$P/Armhf Game.sh" 2> /dev/null
check "armhf glibc port on the GA36: through lume-glibc" '[ -f "$P/armhfgame.ran" ] && grep -q "^run $P/armhfgame -- " "$GLIBC_LOG"'
check "armhf glibc port on the GA36: no Vulkan variable (the Mali-400 has none)" 'grep -qx "vk= pan=" "$GLIBC_LOG"'
UNAME_M=aarch64
BOARD=r36s
glibc_slot_off
glibc_slot_on r36s

mkport "Musl Game.sh" muslgame '"arch": ["aarch64"], "runtime": []'
elf "$P/muslgame/game" '\267' /lib/ld-musl-aarch64.so.1
mkdir -p "$P/muslgame/libs.aarch64"
elf "$P/muslgame/libs.aarch64/libfoo.so.1" '\267' libc.so
pr "$P/Musl Game.sh" 2> "$W/err4"
check "musl port: runs" '[ -f "$P/muslgame.ran" ]'

mkport "Other Arch.sh" otherarch '"arch": ["armhf"]'
elf "$P/otherarch/game.armhf" '\050' /lib/ld-linux-armhf.so.3
: > "$LOVE_LOG"
pr "$P/Other Arch.sh" 2> "$W/err5"
rc=$?
check "only a program of the other ARM architecture: not started, arch notice" '[ "$rc" = 3 ] && [ ! -f "$P/otherarch.ran" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en arch" ]'

mkport "Glibc Lib.sh" glibclib '"arch": ["aarch64"]'
mkdir -p "$P/glibclib/libs.aarch64"
elf "$P/glibclib/libs.aarch64/libbar.so" '\267' libc.so.6
: > "$GLIBC_LOG"
pr "$P/Glibc Lib.sh" 2> "$W/err6"
check "a glibc library of this architecture: through lume-glibc" '[ -f "$P/glibclib.ran" ] && grep -q "^run $P/glibclib -- " "$GLIBC_LOG"'

# both builds shipped (name.<arch>.musl and name.<arch>.glibc): the script picks, it runs
mkport "Both Libc.sh" bothlibc '"arch": ["aarch64"], "runtime": null'
elf "$P/bothlibc/game.aarch64.glibc" '\267' /lib/ld-linux-aarch64.so.1
elf "$P/bothlibc/game.aarch64.musl" '\267' /lib/ld-musl-aarch64.so.1
: > "$LOVE_LOG"
: > "$GLIBC_LOG"
pr "$P/Both Libc.sh" 2> "$W/err8"
check "a port with a musl and a glibc binary runs straight" '[ -f "$P/bothlibc.ran" ] && [ ! -s "$LOVE_LOG" ] && [ ! -s "$GLIBC_LOG" ]'

# the same two binaries but a runtime squashfs: the runtime needs the glibc base
mkport "Both Runtime.sh" bothruntime '"arch": ["aarch64"], "runtime": ["frt_3.5.2.squashfs"]'
elf "$P/bothruntime/game.aarch64.glibc" '\267' /lib/ld-linux-aarch64.so.1
elf "$P/bothruntime/game.aarch64.musl" '\267' /lib/ld-musl-aarch64.so.1
: > "$GLIBC_LOG"
pr "$P/Both Runtime.sh" 2> "$W/err9"
check "both binaries and a runtime: through lume-glibc --runtime" '[ -f "$P/bothruntime.ran" ] && grep -q "^run --runtime frt_3.5.2 $P/bothruntime -- " "$GLIBC_LOG"'

# a musl binary of another architecture does not make a glibc one of this arch run straight
mkport "Wrong Musl.sh" wrongmusl '"arch": ["aarch64"]'
elf "$P/wrongmusl/game.aarch64.glibc" '\267' /lib/ld-linux-aarch64.so.1
elf "$P/wrongmusl/game.armhf.musl" '\050' /lib/ld-musl-armhf.so.1
: > "$GLIBC_LOG"
pr "$P/Wrong Musl.sh" 2> "$W/err10"
check "a musl binary of another arch does not count: through lume-glibc" '[ -f "$P/wrongmusl.ran" ] && grep -q "^run $P/wrongmusl -- " "$GLIBC_LOG"'
glibc_slot_off
rm -f "$P/wrongmusl.ran"
: > "$LOVE_LOG"
pr "$P/Wrong Musl.sh" 2> /dev/null
rc=$?
check "the same without the base: not started, base notice" '[ "$rc" = 3 ] && [ ! -f "$P/wrongmusl.ran" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en base" ]'

printf '#!/bin/sh\necho plain > plain.ran\n' > "$P/Plain.sh"
pr "$P/Plain.sh"
check "a script without port.json runs as before" '[ "$(cat "$P/plain.ran")" = plain ]'

pr 2> "$W/err7"
rc=$?
check "port-run without a script: usage, exit 2" '[ "$rc" = 2 ] && grep -q "usage: port-run" "$W/err7"'

# second-card 2.12 (D19): the same port on both cards. Each one plays and saves on its own card,
# however the script is named, and the other card stays as it was byte for byte
C1=$W/two/storage
C2=$W/two/storage2
H2=$W/two/home2
mkdir -p "$C1/roms/ports/portx" "$C2/roms/ports/portx" "$C2/roms/snes"
for c in "$C1" "$C2"; do
	cat > "$c/roms/ports/Port X.sh" <<'EOF'
#!/bin/bash
XDG_DATA_HOME=${XDG_DATA_HOME:-$HOME/.local/share}
controlfolder="$XDG_DATA_HOME/PortMaster"
source $controlfolder/control.txt 2>/dev/null || . $controlfolder/control.txt
GAMEDIR=/$directory/ports/portx
cd "$GAMEDIR" || exit 7
echo "$directory $raconf" > save
pwd >> save
mkdir -p ~/.config/PortX
echo "home of ${GAMEDIR%/roms/*}" > ~/.config/PortX/save
EOF
	echo old > "$c/roms/ports/portx/save"
done
ln -s "$C2/roms/ports" "$W/two/link"
sums_of() { find "$@" -type f -exec sha256sum {} + | sort; find "$@" | sort; }
pr2() { LUME_STORAGE2=$C2 LUME_HOME2=$H2 LUME_PORTS_ROOT_T=$C1/roms/ports pr "$@"; }
for s in "$C2/roms/ports/Port X.sh" "$W/two/link/Port X.sh" "$C1/../storage2/roms/ports/Port X.sh"; do
	echo old > "$C2/roms/ports/portx/save"
	rm -rf "$H2"
	sums_of "$C1" "$W/home" > "$W/two/before"
	pr2 "$s" 2> "$W/err8"
	rc=$?
	sums_of "$C1" "$W/home" > "$W/two/after"
	check "card 2: the port of ${s#"$W/two/"} plays from its folder" \
		'[ "$rc" = 0 ] && [ "$(sed -n 2p "$C2/roms/ports/portx/save")" = "$C2/roms/ports/portx" ] && grep -q "^${C2#/}/roms --config $W/home/" "$C2/roms/ports/portx/save"'
	check "card 2: the port of ${s#"$W/two/"} has the home of card 2, and card 1 is as it was" \
		'[ "$(cat "$H2/.config/PortX/save")" = "home of $C2" ] && [ ! -e "$W/home/.config/PortX" ] && diff "$W/two/before" "$W/two/after" | grep -v godot | grep -c "^[<>]" | grep -qx 0'
done
sed -i 's|/$directory/ports|/${directory}/ports|' "$C1/roms/ports/Port X.sh"
sums_of "$C2" "$H2" > "$W/two/before"
sed "s|storage/roms|${C1#/}/roms|" "$CONTROL/control.txt" > "$W/two/control1.txt"
check "card 2: without a word of port-run the scripts read card 1" 'grep -q "directory=.*:-storage/roms}" "$CONTROL/control.txt"'
LUME_STORAGE2=$C2 LUME_HOME2=$H2 pr "$C1/roms/ports/Port X.sh" 2> /dev/null
sums_of "$C2" "$H2" > "$W/two/after"
check "card 1: the same port leaves card 2 and its home as they were" 'cmp -s "$W/two/before" "$W/two/after"'
rm -rf "$W/home/.config/PortX"

# a script with a path of card 1 written in it would save there: refused, and said on the screen
printf '#!/bin/sh\n# not /storage/roms here\ncd /storage/roms/ports/portx && echo bad > save\n' > "$C2/roms/ports/Fixed.sh"
: > "$LOVE_LOG"
: > "$PERSONA_LOG"
pr2 "$C2/roms/ports/Fixed.sh" 2> "$W/err9"
rc=$?
check "card 2: a script with a path of card 1 is refused" '[ "$rc" = 3 ] && [ ! -s "$PERSONA_LOG" ] && [ "$(cat "$LOVE_LOG")" = "$W/notice en card" ] && ! grep -q Fixed "$W/err9"'

# --- the port home on the card (task 18.8) ---
# ~/.local/share and ~/.config mirrored in ROMS/system/home: restored by port-run before the
# first port, written back by a watcher 2 s (here 0.3 s) after the last write and by the
# game-end hook. /proc stands for the mounted ROMS.
LIBEXEC=$REPO/aports/lume-saves/files/usr/libexec/lume
H=$W/ph/home
CARDH=$W/ph/card
RUNH=$W/ph/run
P2=$W/ph/ports
mkdir -p "$H/.local/share" "$H/.config/retroarch" "$RUNH" "$P2/std/conf" "$P2/raw"
ln -s "$CONTROL" "$H/.local/share/PortMaster"
echo 'video_driver = "gl"' > "$H/.config/retroarch/retroarch.cfg"
cat > "$W/port-home" <<EOF
#!/bin/sh
export LUME_LIBSH=$REPO/aports/lume-core/files/usr/libexec/lume/lib.sh PORTHOME_LIBEXEC=$LIBEXEC \
	PORTHOME_RUN=\${T_RUN:-$RUNH} PORTHOME_HOME=$H PORTHOME_MOUNT=\${T_MOUNT:-/proc} \
	PORTHOME_CARD=$CARDH PORTHOME_DEBOUNCE=0.3 WATCH_IDLE=0.2 PORTHOME_MAX_KB=4 \\
	PORTHOME_HOME2=$W/ph/home2 PORTHOME_MOUNT2=/proc PORTHOME_CARD2=$W/ph/card2 PORTHOME_STATE=$W/ph/state
exec busybox sh $LIBEXEC/port-home "\$@"
EOF
chmod +x "$W/port-home"
PORTHOME_BIN=$W/port-home
PR_HOME=$H
now_ds() { read -r u _ </proc/uptime; echo $((${u%.*} * 10 + ${u#*.} / 10)); }
until_ds() {  # tenths of a second, condition
	local end=$(($(now_ds) + $1))
	while ! eval "$2"; do
		[ "$(now_ds)" -ge "$end" ] && return 1
		sleep 0.1
	done
}
stop_watch() {
	[ -f "$RUNH/porthome.pid" ] && kill "$(cat "$RUNH/porthome.pid")" 2>/dev/null
	until_ds 30 '[ ! -p "$RUNH/watch.porthome" ]'
	rm -f "$RUNH/porthome.pid"
}

# a port in the PortMaster standard: its save goes to $GAMEDIR/conf through bind_directories
cat > "$P2/Std.sh" <<EOF
controlfolder=$CONTROL
. "\$controlfolder/funcs.txt"
GAMEDIR="\$PWD/std"
bind_directories ~/.config/StdGame "\$GAMEDIR/conf"
echo std1 > ~/.config/StdGame/save.dat
EOF
# a port off the standard: writes its save straight to ~/.local/share/<game>
cat > "$P2/Raw.sh" <<'EOF'
mkdir -p ~/.local/share/RawGame
echo raw1 > ~/.local/share/RawGame/save.dat
dd if=/dev/zero of=$HOME/.local/share/RawGame/big.bin bs=1024 count=8 2>/dev/null
cat ~/.local/share/RawGame/save.dat > "$PWD/raw/seen.txt"
EOF

# a flush before any restore of the boot does nothing (the RAM home would empty the card)
mkdir -p "$CARDH/.local/share/Kept"
echo kept > "$CARDH/.local/share/Kept/file"
"$W/port-home" flush
check "port home: no flush before the restore of the boot" '[ -f "$CARDH/.local/share/Kept/file" ]'

pr "$P2/Std.sh" > "$W/ph.out" 2>&1
check "port home: restored once, at the first port" '[ -e "$RUNH/porthome.restored" ] && [ "$(cat "$H/.local/share/Kept/file")" = kept ] && grep -q "port home: restored" "$W/ph.out"'
check "port home: the standard port keeps its save in GAMEDIR/conf" '[ "$(cat "$P2/std/conf/save.dat" 2>/dev/null)" = std1 ] && [ -L "$H/.config/StdGame" ]'
until_ds 30 '[ -p "$RUNH/watch.porthome" ]'
check "port home: the watcher runs after port-run" '[ -p "$RUNH/watch.porthome" ]'
# on the console it ends with the port (cgroup.kill); here the test ends it
stop_watch
pr "$P2/Raw.sh" > "$W/ph2.out" 2>&1
check "port home: no second restore" '! grep -q "port home: restored" "$W/ph2.out"'
until_ds 50 '[ "$(cat "$CARDH/.local/share/RawGame/save.dat" 2>/dev/null)" = raw1 ]'
check "port home: a save written to ~/.local/share reaches the card after the debounce" '[ "$(cat "$CARDH/.local/share/RawGame/save.dat" 2>/dev/null)" = raw1 ]'
check "port home: no link reaches the card (bind_directories, PortMaster)" '[ ! -e "$CARDH/.config/StdGame" ] && [ ! -e "$CARDH/.local/share/PortMaster" ] && [ -z "$(find "$CARDH" -type l)" ]'
check "port home: RetroArch's configuration stays with lume-persist" '[ ! -e "$CARDH/.config/retroarch" ]'
check "port home: a file over the limit stays in RAM, counted for the log" '[ ! -e "$CARDH/.local/share/RawGame/big.bin" ] && [ "$(cat "$RUNH/porthome.big")" = 1 ]'
stop_watch

# the port killed before the debounce (Fn+Start): the game-end hook makes the last write-back,
# and removes the temporary a kill left on the card
echo raw2 > "$H/.local/share/RawGame/save.dat"
: > "$CARDH/.local/share/RawGame/.save.dat.tmp.123"
GAMEEND_LIBEXEC=$W busybox sh "$LIBEXEC/game-end" port
check "game-end port: the last write-back" '[ "$(cat "$CARDH/.local/share/RawGame/save.dat")" = raw2 ]'
check "game-end port: the temporary of a killed copy is removed" '[ ! -e "$CARDH/.local/share/RawGame/.save.dat.tmp.123" ]'
echo raw3 > "$H/.local/share/RawGame/save.dat"
GAMEEND_LIBEXEC=$W busybox sh "$LIBEXEC/game-end" sh
check "game-end of another runner: no port flush" '[ "$(cat "$CARDH/.local/share/RawGame/save.dat")" = raw2 ]'

# ROMS read-only (the console asleep, D11): the flush waits with the dirty mark kept
printf 'none /proc proc ro,nosuid 0 0\n' > "$W/mounts-ro"
MOUNTS_FILE=$W/mounts-ro "$W/port-home" flush
rc=$?
check "read-only ROMS: nothing written, the dirty mark kept" '[ "$rc" = 1 ] && [ -e "$RUNH/porthome.dirty" ] && [ "$(cat "$CARDH/.local/share/RawGame/save.dat")" = raw2 ]'
"$W/port-home" flush
check "writable again: written, the mark cleared" '[ "$(cat "$CARDH/.local/share/RawGame/save.dat")" = raw3 ] && [ ! -e "$RUNH/porthome.dirty" ]'

# a file removed in RAM is removed from the card
rm -rf "$H/.local/share/Kept"
"$W/port-home" flush
check "port home: a file removed in RAM leaves the card" '[ ! -e "$CARDH/.local/share/Kept" ]'

# a new boot (the RAM layer empty): the save comes back before the port runs
rm -rf "$H/.local/share/RawGame" "$RUNH"
mkdir -p "$RUNH"
printf 'cat ~/.local/share/RawGame/save.dat > "$PWD/raw/seen.txt"\n' > "$P2/Seen.sh"
pr "$P2/Seen.sh" > "$W/ph3.out" 2>&1
check "port home: after a reboot the save is back before the port runs" '[ "$(cat "$P2/raw/seen.txt")" = raw3 ]'
stop_watch

# no ROMS: the home stays in RAM, one line in the log
T_RUN=$W/ph/run-nocard T_MOUNT=$W/ph/not-mounted "$W/port-home" restore > "$W/ph4.out" 2>&1
check "no ROMS: home in RAM only, said in the log" 'grep -q "no ROMS, the home of the ports stays in RAM only" "$W/ph4.out"'
check "port home: no game name in the log lines" '! grep -qi "rawgame\|stdgame\|kept" "$W/ph.out" "$W/ph3.out" "$W/ph4.out"'

# --- the home of the ports of card 2 (second-card 2.12): of one insertion of one card ---
HOME2=$W/ph/home2
CARD2=$W/ph/card2
state2() { printf 'version 1\nslot2 %s\nslot2-id %s\npid 1\n' "$1" "$2" > "$W/ph/state"; }
mkdir -p "$CARD2/.config/Two"
echo two > "$CARD2/.config/Two/save"
state2 ready "aaaa 1"
sums_of "$CARDH" > "$W/ph/before"
"$W/port-home" restore 2 > /dev/null 2>&1
check "home of card 2: restored apart from the one of card 1" '[ "$(cat "$HOME2/.config/Two/save")" = two ] && [ ! -e "$H/.config/Two" ]'
echo two-b > "$HOME2/.config/Two/save"
GAMEEND_LIBEXEC=$W busybox sh "$LIBEXEC/game-end" port 1
check "home of card 2: the end of a port of card 1 does not write it" '[ "$(cat "$CARD2/.config/Two/save")" = two ]'
GAMEEND_LIBEXEC=$W busybox sh "$LIBEXEC/game-end" port 2
sums_of "$CARDH" > "$W/ph/after"
check "home of card 2: written at the end of its port, card 1 as it was" '[ "$(cat "$CARD2/.config/Two/save")" = two-b ] && cmp -s "$W/ph/before" "$W/ph/after"'
# another card, or the same one after it was out: nothing of the RAM goes to it
echo late > "$HOME2/.config/Two/save"
for id in "bbbb 1" "aaaa 2"; do
	state2 ready "$id"
	"$W/port-home" flush 2
	check "home of card 2: nothing is written on the card of id $id" '[ "$(cat "$CARD2/.config/Two/save")" = two-b ]'
done
state2 gone "aaaa 1"
"$W/port-home" flush 2
check "home of card 2: nothing is written without the card" '[ "$(cat "$CARD2/.config/Two/save")" = two-b ]'
state2 ready "aaaa 2"
"$W/port-home" restore 2 > /dev/null 2>&1
check "home of card 2: a card that is put in is read again" '[ "$(cat "$HOME2/.config/Two/save")" = two-b ]'

# --- the saves in the port's folder go to the card at once (task 18.9) ---
# port-sync runs `sync -f` on each closed file of the port's own folder, 3 levels deep; a
# stand-in for sync records the calls.
PORTHOME_BIN=$W/no-port-home
P3=$W/ps/ports
RUNS=$W/ps/run
mkdir -p "$W/bin" "$RUNS" "$P3/syncgame/conf" "$P3/othergame/conf" "$P3/jg/savedata"
printf '#!/bin/sh\necho "$*" >> "%s"\n' "$W/sync.log" > "$W/bin/sync"
chmod +x "$W/bin/sync"
cat > "$W/port-sync" <<EOF
#!/bin/sh
export PATH=$W/bin:\$PATH LUME_LIBSH=$REPO/aports/lume-core/files/usr/libexec/lume/lib.sh \
	PORTSYNC_LIBEXEC=$LIBEXEC PORTHOME_RUN=$RUNS WATCH_IDLE=0.2
exec busybox sh $LIBEXEC/port-sync "\$@"
EOF
chmod +x "$W/port-sync"
PORTSYNC_BIN=$W/port-sync
stop_sync() {
	[ -f "$RUNS/portsync.pid" ] && kill "$(cat "$RUNS/portsync.pid")" 2>/dev/null
	until_ds 30 '[ ! -p "$RUNS/watch.portsync" ]'
	rm -f "$RUNS/portsync.pid"
}
printf 'true\n' > "$P3/Sync Game.sh"
: > "$W/sync.log"
pr "$P3/Sync Game.sh" > /dev/null 2>&1
until_ds 30 '[ -p "$RUNS/watch.portsync" ]'
check "port-sync: started by port-run for the port's folder (by its name)" '[ -p "$RUNS/watch.portsync" ]'
sleep 0.3
echo s1 > "$P3/syncgame/conf/save.dat"
mkdir -p "$P3/syncgame/a/b/c/d"
echo deep > "$P3/syncgame/a/b/c/d/deep.dat"
echo other > "$P3/othergame/conf/save.dat"
until_ds 30 'grep -q "syncgame/conf/save.dat" "$W/sync.log"'
sleep 0.5
check "port-sync: a closed file in the port's folder is synced" 'grep -qx -- "-f $P3/syncgame/conf/save.dat" "$W/sync.log"'
check "port-sync: deeper than 3 levels is not watched" '! grep -q "deep.dat" "$W/sync.log"'
check "port-sync: another port's folder is not watched" '! grep -q "othergame" "$W/sync.log"'
t0=$(now_ds)
stop_sync
check "port-sync: ends at once on TERM (the port's end), FIFO removed" '[ ! -p "$RUNS/watch.portsync" ] && [ $(($(now_ds) - t0)) -lt 10 ]'

# a port the PortMaster app installed: its folder is the one whose port.json names the script
printf 'true\n' > "$P3/Json Port.sh"
printf '{"version": 4, "name": "jg.zip", "items": ["Json Port.sh", "jg/"], "attr": {"runtime": null}}\n' > "$P3/jg/port.json"
: > "$W/sync.log"
pr "$P3/Json Port.sh" > /dev/null 2>&1
until_ds 30 '[ -p "$RUNS/watch.portsync" ]'
sleep 0.3
echo j1 > "$P3/jg/savedata/slot1"
until_ds 30 'grep -q "jg/savedata/slot1" "$W/sync.log"'
check "port-sync: the folder named by port.json is watched" 'grep -qx -- "-f $P3/jg/savedata/slot1" "$W/sync.log"'
stop_sync

# no folder of the port: no watcher (lume-run's sync of /storage at the end is the net)
printf 'true\n' > "$P3/Lonely.sh"
pr "$P3/Lonely.sh" > /dev/null 2>&1
sleep 0.5
check "port-sync: no port folder, no watcher" '[ ! -p "$RUNS/watch.portsync" ] && [ ! -f "$RUNS/portsync.pid" ]'

# --- a glibc library the loader could not open becomes an event (glibc-port-isolation D3) ---
CORE=$REPO/aports/lume-core/files/usr/libexec/lume
GE_ENV_RUN=$W/ge-run
mkdir -p "$GE_ENV_RUN/logs"
ge() {  # runs game-end with the fake log, marker and events folder
	LUME_RUN=$GE_ENV_RUN LOGS_RAM=$GE_ENV_RUN/logs LOGS_DIR=$W/ge-logs GAMEEND_LIBDIR=$CORE \
		GAMEEND_LIBEXEC=$W LUME_PORT_GLIBC_MARK=$W/glibc.mark FRONTEND_LOG=$W/frontend.log \
		busybox sh "$REPO/aports/lume-saves/files/usr/libexec/lume/game-end" "$@"
}
EV=$GE_ENV_RUN/logs/events.pending
loader_msg() { printf '%s: error while loading shared libraries: %s: cannot open shared object file: No such file or directory\n' "$1" "$2"; }

# port-run writes the marker only for a glibc port
glibc_slot_on r36s
rm -f "$W/glibc.mark"
printf 'old line\n' > "$W/frontend.log"
rm -f "$P/glibcgame.ran"
pr "$P/Glibc Game.sh" 2> /dev/null
check "port-run: a glibc port leaves the frontend log size in the marker" '[ "$(cat "$W/glibc.mark")" = 9 ]'
rm -f "$W/glibc.mark"
pr "$P/Plain Musl.sh" 2> /dev/null
check "port-run: a musl port leaves no marker" '[ ! -e "$W/glibc.mark" ]'
pr "$P/Plain.sh" > /dev/null 2>&1
check "port-run: a script with no port.json leaves no marker" '[ ! -e "$W/glibc.mark" ]'

# one library
: > "$EV"
printf 'old line\n' > "$W/frontend.log"
printf '9\n' > "$W/glibc.mark"
loader_msg /secret/Game/game.aarch64 libfoo.so.2 >> "$W/frontend.log"
ge port
check "game-end: one missing library, one ports FAIL line" '[ "$(wc -l < "$EV")" = 1 ] && grep -q " ports FAIL glibc library missing: libfoo.so.2$" "$EV"'
check "game-end: the marker is removed" '[ ! -e "$W/glibc.mark" ]'
check "game-end: no line names the port or its path" '! grep -qi "secret\|game.aarch64" "$EV"'

# two different libraries
: > "$EV"
printf '0\n' > "$W/glibc.mark"
{ loader_msg ./a libfoo.so.2; loader_msg ./a libbar.so; } > "$W/frontend.log"
ge sh
check "game-end: two libraries, two lines" '[ "$(wc -l < "$EV")" = 2 ] && grep -q "missing: libfoo.so.2$" "$EV" && grep -q "missing: libbar.so$" "$EV"'

# the same name twice
: > "$EV"
printf '0\n' > "$W/glibc.mark"
{ loader_msg ./a libfoo.so.2; loader_msg ./b libfoo.so.2; } > "$W/frontend.log"
ge sh
check "game-end: the same library twice, one line" '[ "$(wc -l < "$EV")" = 1 ]'

# names that do not match
: > "$EV"
printf '0\n' > "$W/glibc.mark"
{ loader_msg ./a /x/libevil.so.1; loader_msg ./a 'lib foo.so'; loader_msg ./a libx.txt; } > "$W/frontend.log"
ge sh
check "game-end: a name with a slash, a space or no .so is ignored" '[ ! -s "$EV" ]'

# lines before the offset are ignored
: > "$EV"
loader_msg ./a libold.so.1 > "$W/frontend.log"
stat -c %s "$W/frontend.log" > "$W/glibc.mark"
loader_msg ./a libnew.so.1 >> "$W/frontend.log"
ge sh
check "game-end: only what came after the offset" '[ "$(wc -l < "$EV")" = 1 ] && grep -q "libnew.so.1$" "$EV" && ! grep -q libold "$EV"'

# the log shrank below the offset: read whole
: > "$EV"
printf '100000\n' > "$W/glibc.mark"
loader_msg ./a libtrim.so.3 > "$W/frontend.log"
ge sh
check "game-end: a log shorter than the offset is read whole" '[ "$(wc -l < "$EV")" = 1 ] && grep -q "libtrim.so.3$" "$EV"'

# no marker: nothing read, nothing written
: > "$EV"
loader_msg ./a libfoo.so.2 > "$W/frontend.log"
rm -f "$W/glibc.mark"
ge sh
check "game-end: no marker, no line" '[ ! -s "$EV" ]'

rm -rf "$W"
echo "--- $FAILS failure(s)"
[ "$FAILS" = 0 ]
