#!/bin/bash
# lume-gpu 4.19: GZDoom of PortMaster's "Doom Engines" port (free: Freedoom) straight on a demo,
# without the port's LOVE menu, Vulkan backend (vid_preferbackend 1; on the R36S the PanVK of the
# glibc base, chosen by port-run's VK_DRIVER_FILES). Its twin "GZDoom Bench GLES.sh" differs only
# in the backend. Both scripts are listed in doomengines/port.json on the test card, so port-run
# runs them through lume-glibc. Fn+Start ends it, as any port.
BACKEND=1
GAMEDIR="$PWD/doomengines"
ENGINE="$GAMEDIR/engines/gzdoom_4.14.2"
export LD_LIBRARY_PATH="$GAMEDIR/libs:$LD_LIBRARY_PATH"
export XDG_DATA_HOME="$GAMEDIR/configs"
cd "$ENGINE" || exit 1
exec ./gzdoom -iwad "$GAMEDIR/iwads/FREEDOOM1.WAD" -config "$GAMEDIR/configs/gzdoom/gzdoom.ini" \
	+gl_es 1 +vid_preferbackend "$BACKEND" +cl_capfps 0 +vid_vsync 1 +vid_fps 1 \
	-playdemo demo1 +demo_loop 1
