#!/bin/bash
# lume-gpu 4.19: GZDoom of PortMaster's "Doom Engines" port (free: Freedoom) straight on a demo,
# without the port's LOVE menu, OpenGL ES backend (vid_preferbackend 3). Its twin
# "GZDoom Bench Vulkan.sh" differs only in the backend, so the two compare. Both scripts are
# listed in doomengines/port.json on the test card, so port-run runs them through lume-glibc.
# Fn+Start ends it, as any port.
BACKEND=3
GAMEDIR="$PWD/doomengines"
ENGINE="$GAMEDIR/engines/gzdoom_4.14.2"
export LD_LIBRARY_PATH="$GAMEDIR/libs:$LD_LIBRARY_PATH"
export XDG_DATA_HOME="$GAMEDIR/configs"
cd "$ENGINE" || exit 1
exec ./gzdoom -iwad "$GAMEDIR/iwads/FREEDOOM1.WAD" -config "$GAMEDIR/configs/gzdoom/gzdoom.ini" \
	+gl_es 1 +vid_preferbackend "$BACKEND" +cl_capfps 0 +vid_vsync 1 +vid_fps 1 \
	-playdemo demo1 +demo_loop 1
