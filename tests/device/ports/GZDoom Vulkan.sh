#!/bin/bash
# lume-gpu 4.19: GZDoom of PortMaster's "Doom Engines" port (free: Freedoom Phase 1) as its own
# entry of the Ports list, Vulkan backend (vid_preferbackend 1; on the R36S the PanVK of the glibc
# base, chosen by port-run's VK_DRIVER_FILES), without the port's LOVE menu. It opens on GZDoom's
# title, whose demos play by themselves (what the A/B measures), and the menu starts a game with
# the pad. Its twin "GZDoom OpenGL.sh" differs only in the backend. Both are listed in
# doomengines/port.json on the card, so port-run runs them through lume-glibc. Fn+Start ends it.
BACKEND=1
GAMEDIR="$PWD/doomengines"
ENGINE="$GAMEDIR/engines/gzdoom_4.14.2"
export LD_LIBRARY_PATH="$GAMEDIR/libs:$LD_LIBRARY_PATH"
export XDG_DATA_HOME="$GAMEDIR/configs"
cd "$ENGINE" || exit 1
# GZDoom picks the backend when it starts, from its config file (a +vid_preferbackend on the
# command line comes after the video is up): each entry has its own copy of the port's
# gzdoom.ini, made the first time, with the backend set at every start
CONFIG="$GAMEDIR/configs/gzdoom/gzdoom-backend$BACKEND.ini"
[ -f "$CONFIG" ] || cp "$GAMEDIR/configs/gzdoom/gzdoom.ini" "$CONFIG"
sed -i "s/^vid_preferbackend=.*/vid_preferbackend=$BACKEND/" "$CONFIG"
# the A/B's measure mode (lume-gpu 4.19), only while the bench's run-scoped switch exists:
# GZDoom's timedemo, as fast as it can, no vsync; its fps line goes to the log
if [ -f /run/lume/bench/gzdoom-timedemo ]; then
	exec ./gzdoom -iwad "$GAMEDIR/iwads/FREEDOOM1.WAD" -config "$CONFIG" \
		-timedemo demo1 +vid_vsync 0 > "$GAMEDIR/timedemo-backend$BACKEND.log" 2>&1
fi
exec ./gzdoom -iwad "$GAMEDIR/iwads/FREEDOOM1.WAD" -config "$CONFIG" \
	+cl_capfps 0 +vid_vsync 1 +vid_fps 1 +use_joystick 1
