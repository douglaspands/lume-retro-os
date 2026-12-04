"""Fake root trees of the two factory systems, for the read-only collector (lume-gpu 1.3).

Fictitious but shaped like the real ones: EmuELEC on the GA36 (Allwinner A33, vendor kernel
3.4, Mali-400 with `libMali.so` on fbdev, no DRM) and ArkOS on the R36S (RK3326, Rockchip
kernel 4.4, Mali-G31 with `libmali` for GBM, DRM). The values follow what was read from the
factory cards (docs/referencia/ga36-emuelec/, out/r36s-factory/regdump/) where it is known.
`build(root, kind)` writes the tree; nothing here touches a device.
"""
from __future__ import annotations

from pathlib import Path

KINDS = ("emuelec-3.4", "arkos-4.4")

_BLOB_PAD = bytes(range(0, 32)) * 8  # non-printable filler between the strings of a "binary"


def _blob(*strings: str) -> bytes:
    out = b"\x7fELF" + _BLOB_PAD
    for s in strings:
        out += s.encode() + b"\x00" + _BLOB_PAD
    return out


def _cpu(online: int) -> dict[str, str]:
    files = {"sys/devices/system/cpu/online": f"0-{online - 1}\n"}
    for i in range(online):
        files[f"sys/devices/system/cpu/cpu{i}/online"] = "1\n"
    return files


_EMUELEC: dict[str, str | bytes] = {
    "proc/sys/kernel/osrelease": "3.4.39\n",
    "proc/sys/kernel/version": "#1 SMP PREEMPT Thu Apr 16 10:00:00 CST 2026\n",
    "proc/uptime": "812.34 3000.10\n",
    "proc/meminfo": "MemTotal:         504512 kB\nMemFree:          200000 kB\n",
    "proc/cpuinfo": (
        "Processor\t: ARMv7 Processor rev 5 (v7l)\nprocessor\t: 0\n"
        "CPU architecture: 7\nCPU part\t: 0xc07\n\nHardware\t: sun8i\nRevision\t: 0000\n"
    ),
    "proc/stat": (
        "cpu  1000 0 500 8000 10 0 5 0 0 0\n"
        "cpu0 250 0 125 2000 3 0 2 0 0 0\ncpu1 250 0 125 2000 2 0 1 0 0 0\n"
        "cpu2 250 0 125 2000 3 0 1 0 0 0\ncpu3 250 0 125 2000 2 0 1 0 0 0\n"
        "intr 123456 0 0\nctxt 999\n"
    ),
    "proc/interrupts": (
        "           CPU0       CPU1       CPU2       CPU3       \n"
        " 29:      40000      30000      20000      10000       GIC  arch_timer\n"
        " 92:      48700          0          0          0       GIC  sunxi_lcd\n"
        "129:       9000          0          0          0       GIC  Mali_GP\n"
        "130:         10          0          0          0       GIC  Mali_GP_MMU\n"
        "131:       8800          0          0          0       GIC  Mali_PP0\n"
        "IPI0:          0          0          0          0  Timer broadcast interrupts\n"
    ),
    "proc/modules": "mali 210000 3 - Live 0xbf000000\n8188eu 900000 0 - Live 0xbf100000\n",
    "proc/mounts": (
        "rootfs / rootfs rw 0 0\n"
        "/dev/loop0 /flash/SYSTEM squashfs ro,relatime 0 0\n"
        "devtmpfs /dev devtmpfs rw,relatime 0 0\n"
        "tmpfs /dev/shm tmpfs rw,nosuid,nodev 0 0\n"
        "tmpfs /run tmpfs rw,nosuid,nodev 0 0\n"
        "tmpfs /var tmpfs rw,nosuid,nodev 0 0\n"
        "/dev/mmcblk0p2 /storage ext4 rw,noatime 0 0\n"
        "debugfs /sys/kernel/debug debugfs rw,relatime 0 0\n"
    ),
    "proc/123/comm": "retroarch\n",
    "proc/45/comm": "emulationstatio\n",
    "proc/7/comm": "connmand\n",
    "proc/9/comm": "sshd\n",
    "proc/10/comm": "kworker/0:1\n",
    "etc/os-release": (
        'NAME="EmuELEC"\nVERSION="4.8"\nID="emuelec"\nVERSION_ID="4.8"\n'
        'PRETTY_NAME="EmuELEC (official): 4.8"\nHOME_URL="https://example.invalid"\n'
    ),
    "etc/release": "4.8\n",
    "storage/.config/emuelec/configs/emuelec.conf": "global.retroachievements=0\n",
    "storage/.config/retroarch/retroarch.cfg": (
        'audio_driver = "alsathread"\nfps_show = "false"\nnetwork_cmd_enable = "false"\n'
        'network_cmd_port = "55355"\nvideo_context_driver = "mali-fbdev"\n'
        'video_driver = "gl"\nvideo_vsync = "true"\nvideo_threaded = "false"\n'
        'video_swap_interval = "1"\n'
    ),
    "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq": "1344000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq": "120000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq": "1200000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq": "600000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq": "1200000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor": "ondemand\n",
    "sys/devices/platform/sunxi-ddrfreq/devfreq/sunxi-ddrfreq/max_freq": "552000\n",
    "sys/devices/platform/sunxi-ddrfreq/devfreq/sunxi-ddrfreq/min_freq": "168000\n",
    "sys/devices/platform/sunxi-ddrfreq/devfreq/sunxi-ddrfreq/cur_freq": "552000\n",
    "sys/devices/platform/sunxi-ddrfreq/devfreq/sunxi-ddrfreq/governor": "dsm\n",
    "sys/devices/platform/mali-utgard.0/uevent": "DRIVER=mali-utgard\n",
    "sys/module/mali/parameters/mali_max_job_runtime": "5000\n",
    "sys/module/mali/parameters/mali_max_pp_cores_group_1": "2\n",
    "sys/module/mali/parameters/mali_l2_max_reads": "48\n",
    "sys/module/mali/parameters/mali_dedicated_mem_size": "0\n",
    "sys/module/mali/srcversion": "0A1B2C3D4E5F60718293A4B\n",
    "sys/kernel/debug/mali/version": "This is version r4p0-00rel1\n",
    "sys/kernel/debug/mali/gpu_memory": "Mali mem usage: 1234\n",
    "sys/kernel/debug/mali/utilization_gp_pp": "33\n",
    "sys/kernel/debug/clk/pll_cpu/rate": "1200000000\n",
    "sys/kernel/debug/clk/pll_gpu/rate": "408000000\n",
    "sys/kernel/debug/clk/mali/rate": "408000000\n",
    "sys/kernel/debug/clk/pll_ddr0/rate": "552000000\n",
    "sys/kernel/debug/clk/uart0/rate": "24000000\n",
    "sys/kernel/debug/tracing/events/sched/sched_switch/enable": "0\n",
    "sys/kernel/debug/tracing/events/irq/irq_handler_entry/enable": "0\n",
    "sys/kernel/debug/tracing/trace_pipe": "",
    "sys/class/disp/disp/attr/sys": (
        "screen 0:\nde_rate 297000000 hz, ref_fps:60\n"
        "\tlcd output\tbacklight( 60)\tfps:55.7\t 640x 480\n"
        "\terr:0\tskip:4\tirq:48700\tvsync:0\n"
    ),
    "sys/class/graphics/fb0/name": "sunxi_fb\n",
    "sys/class/graphics/fb0/mode": "U:640x480p-56\n",
    "sys/class/graphics/fb0/modes": "U:640x480p-56\n",
    "sys/class/graphics/fb0/virtual_size": "640,1440\n",
    "sys/class/graphics/fb0/bits_per_pixel": "32\n",
    "dev/fb0": "",
    "sys/class/backlight/lcd0/brightness": "60\n",
    "sys/class/backlight/lcd0/max_brightness": "255\n",
    "usr/lib/libMali.so": _blob("Mali-400", "r4p0-00rel1", "fbdev_window", "eglGetDisplay"),
    "usr/lib/libc.so.6": _blob("GLIBC_2.4", "GLIBC_2.34", "GLIBC_2.35", "GLIBC_PRIVATE"),
    "usr/bin/retroarch": _blob("RetroArch"),
    "usr/bin/emulationstation": _blob("EmulationStation"),
    "sys/class/power_supply/battery/type": "Battery\n",
    "sys/class/power_supply/battery/status": "Discharging\n",
    "sys/class/power_supply/battery/capacity": "75\n",
    "sys/class/power_supply/battery/current_now": "473000\n",
    "sys/class/power_supply/battery/voltage_now": "3768000\n",
    "sys/class/power_supply/ac/type": "Mains\n",
    "sys/class/power_supply/ac/status": "Unknown\n",
    "sys/class/thermal/thermal_zone0/type": "sunxi-therm\n",
    "sys/class/thermal/thermal_zone0/temp": "32\n",
    "sys/class/net/lo/operstate": "unknown\n",
    "sys/class/net/wlan0/operstate": "up\n",
    "sys/class/net/wlan0/type": "1\n",
    "sys/class/net/wlan0/wireless/status": "0x0\n",
    **_cpu(4),
}

_EMUELEC_LINKS = {
    "usr/lib/libEGL.so": "libMali.so",
    "usr/lib/libGLESv2.so": "libMali.so",
}

_ARKOS_SUMMARY = (
    "VOP [ff460000.vop]: ACTIVE\n    Connector: DSI\n"
    "\toverlay_mode[0] bus_format[100a] output_mode[0] color_space[0]\n"
    "    Display mode: 640x480p59\n\tclk[27000] real_clk[27000] type[8] flag[a]\n"
    "\tH: 640 760 770 890\n\tV: 480 497 501 514\n    win0-0: DISABLED\n    win1-0: ACTIVE\n"
)

_ARKOS: dict[str, str | bytes] = {
    "proc/sys/kernel/osrelease": "4.4.189\n",
    "proc/sys/kernel/version": "#310 SMP Wed May 20 16:43:27 CST 2026\n",
    "proc/uptime": "95.10 300.00\n",
    "proc/meminfo": "MemTotal:        1000000 kB\n",
    "proc/cpuinfo": (
        "processor\t: 0\nBogoMIPS\t: 48.00\nCPU implementer\t: 0x41\n"
        "CPU architecture: 8\nCPU part\t: 0xd04\n"
    ),
    "proc/stat": (
        "cpu  4000 0 1000 20000 50 0 20 0 0 0\n"
        "cpu0 1000 0 250 5000 10 0 5 0 0 0\ncpu1 1000 0 250 5000 10 0 5 0 0 0\n"
        "cpu2 1000 0 250 5000 15 0 5 0 0 0\ncpu3 1000 0 250 5000 15 0 5 0 0 0\n"
        "intr 1 2 3\n"
    ),
    "proc/interrupts": (
        "           CPU0       CPU1       CPU2       CPU3       \n"
        "  3:      10000      10000      10000      10000     GICv2  30 Level     arch_timer\n"
        " 33:       5600          0          0          0     GICv2  45 Level     ff460000.vop\n"
        " 34:        100          0          0          0     GICv2  47 Level     ff450000.dsi\n"
        " 35:       2400        100          0          0     GICv2 126 Level     GPU\n"
        " 36:       2300          0          0          0     GICv2 125 Level     JOB\n"
        " 37:         50          0          0          0     GICv2 127 Level     MMU\n"
        " 40:        300          0          0          0     GICv2  64 Level     rk817\n"
        "IPI0:       500        400        300        200       Rescheduling interrupts\n"
    ),
    "proc/modules": "",
    "proc/mounts": (
        "/dev/root / ext4 rw,relatime 0 0\n"
        "devtmpfs /dev devtmpfs rw,relatime 0 0\n"
        "tmpfs /dev/shm tmpfs rw,nosuid,nodev 0 0\n"
        "tmpfs /run tmpfs rw,nosuid,noexec 0 0\n"
        "/dev/mmcblk0p3 /roms vfat rw,relatime 0 0\n"
        "debugfs /sys/kernel/debug debugfs rw,relatime 0 0\n"
        "tracefs /sys/kernel/debug/tracing tracefs rw,relatime 0 0\n"
    ),
    "proc/301/comm": "emulationstatio\n",
    "proc/400/comm": "retroarch\n",
    "proc/12/comm": "sshd\n",
    "proc/13/comm": "NetworkManager\n",
    "proc/14/comm": "wpa_supplicant\n",
    "dmesg": (
        "[    1.912000] mali ff400000.gpu: GPU identified as 0x3 arch 7.0.9 r0p0 status 0\n"
        "[    1.913000] mali ff400000.gpu: Kernel DDK version r13p0-01rel0\n"
        "[    1.914000] mali ff400000.gpu: Probed as mali0\n"
        "[    2.000000] rockchip-vop ff460000.vop: missing rockchip,grf property\n"
    ),
    "etc/os-release": (
        'NAME="Ubuntu"\nVERSION="19.10 (Eoan Ermine)"\nID=ubuntu\nID_LIKE=debian\n'
        'PRETTY_NAME="Ubuntu 19.10"\nVERSION_ID="19.10"\n'
    ),
    "usr/share/plymouth/themes/text.plymouth": (
        "[Plymouth Theme]\nName=Text\n\n[script]\ntitle=ArkOS 2.0 (05202026)\n"
    ),
    "home/ark/.config/retroarch/retroarch.cfg": (
        'fps_show = "false"\nnetwork_cmd_enable = "false"\nnetwork_cmd_port = "55355"\n'
        'video_driver = "gl"\nvideo_context_driver = "kms"\nvideo_vsync = "true"\n'
        'video_threaded = "false"\nvideo_max_swapchain_images = "3"\n'
    ),
    "home/ark/.config/retroarch32/retroarch.cfg": (
        'network_cmd_enable = "true"\nnetwork_cmd_port = "55356"\nvideo_driver = "gl"\n'
    ),
    "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq": "1296000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq": "408000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq": "1296000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq": "408000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq": "1008000\n",
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_available_frequencies": (
        "408000 600000 816000 1008000 1200000 1248000 1296000 \n"
    ),
    "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor": "interactive\n",
    "sys/class/devfreq/ff400000.gpu/max_freq": "520000000\n",
    "sys/class/devfreq/ff400000.gpu/min_freq": "200000000\n",
    "sys/class/devfreq/ff400000.gpu/cur_freq": "400000000\n",
    "sys/class/devfreq/ff400000.gpu/available_frequencies": (
        "200000000 300000000 400000000 480000000 520000000\n"
    ),
    "sys/class/devfreq/ff400000.gpu/governor": "simple_ondemand\n",
    "sys/class/devfreq/ff400000.gpu/load": "37@400000000Hz\n",
    "sys/class/devfreq/dmc/max_freq": "666000000\n",
    "sys/class/devfreq/dmc/min_freq": "194000000\n",
    "sys/class/devfreq/dmc/cur_freq": "666000000\n",
    "sys/class/devfreq/dmc/available_frequencies": (
        "194000000 328000000 450000000 666000000 786000000\n"
    ),
    "sys/class/devfreq/dmc/governor": "dmc_ondemand\n",
    "sys/devices/platform/ff400000.gpu/gpuinfo": "Mali-G31 1 cores r0p0 0x7093\n",
    "sys/devices/platform/ff400000.gpu/power_policy": "[coarse_demand] always_on\n",
    "sys/devices/platform/ff400000.gpu/dvfs_period": "100\n",
    "sys/kernel/debug/mali0/gpu_memory": "mali0 1024\n",
    "sys/kernel/debug/mali0/quirks_sc": "0x0\n",
    "sys/kernel/debug/clk/clk_summary": (
        "   clock                         enable_cnt  prepare_cnt        rate   accuracy   phase\n"
        "----------------------------------------------------------------------------------------\n"
        " xin24m                                 12           12    24000000          0 0\n"
        "    pll_apll                             0            0  1296000000          0 0\n"
        "       armclk                            0            0  1296000000          0 0\n"
        "    pll_dpll                             0            0   664000000          0 0\n"
        "       dpll_ddr                          0            0   664000000          0 0\n"
        "          clk_gpu                        1            4   520000000          0 0\n"
        "          uart2                          1            1    24000000          0 0\n"
    ),
    "sys/kernel/debug/dri/0/name": "rockchip dev=display-subsystem unique=display-subsystem\n",
    "sys/kernel/debug/dri/0/summary": _ARKOS_SUMMARY,
    "sys/kernel/debug/dri/0/clients": "command pid dev master a uid magic\n",
    "sys/kernel/debug/tracing/events/drm/drm_vblank_event/enable": "0\n",
    "sys/kernel/debug/tracing/events/drm/drm_vblank_event_queued/enable": "0\n",
    "sys/kernel/debug/tracing/events/drm/drm_vblank_event_delivered/enable": "0\n",
    "sys/kernel/debug/tracing/events/sched/sched_switch/enable": "0\n",
    "sys/kernel/debug/tracing/events/rockchip_vop/enable": "0\n",
    "sys/kernel/debug/tracing/trace_pipe": "",
    "sys/class/drm/card0/device/uevent": (
        "DRIVER=rockchip-drm\nOF_NAME=display-subsystem\n"
        "OF_COMPATIBLE_0=rockchip,display-subsystem\n"
    ),
    "sys/class/drm/card0-DSI-1/status": "connected\n",
    "sys/class/drm/card0-DSI-1/enabled": "enabled\n",
    "sys/class/drm/card0-DSI-1/modes": "640x480\n",
    "sys/class/graphics/fb0/name": "rockchipdrmfb\n",
    "sys/class/graphics/fb0/modes": "U:640x480p-59\n",
    "sys/class/graphics/fb0/virtual_size": "640,480\n",
    "sys/class/graphics/fb0/bits_per_pixel": "32\n",
    "dev/fb0": "",
    "sys/class/backlight/backlight/brightness": "100\n",
    "sys/class/backlight/backlight/max_brightness": "255\n",
    "usr/lib/aarch64-linux-gnu/libmali-bifrost-g31-rxp0-gbm.so": _blob(
        "Mali-G31", "r13p0-01rel0", "gbm_create_device", "eglGetDisplay"),
    "usr/lib/arm-linux-gnueabihf/libmali-bifrost-g31-rxp0-gbm.so": _blob(
        "Mali-G31", "r13p0-01rel0", "gbm_create_device"),
    "lib/aarch64-linux-gnu/libc-2.30.so": _blob("GLIBC_2.17", "GLIBC_2.30"),
    "lib/arm-linux-gnueabihf/libc-2.30.so": _blob("GLIBC_2.4", "GLIBC_2.30"),
    "usr/bin/retroarch": _blob("RetroArch"),
    "usr/bin/retroarch32": _blob("RetroArch"),
    "opt/ppsspp/PPSSPPSDL": _blob("PPSSPP"),
    "sys/class/power_supply/battery/type": "Battery\n",
    "sys/class/power_supply/battery/status": "Discharging\n",
    "sys/class/power_supply/battery/capacity": "80\n",
    "sys/class/power_supply/battery/current_now": "-350000\n",
    "sys/class/power_supply/battery/voltage_now": "3900000\n",
    "sys/class/power_supply/usb/type": "USB\n",
    "sys/class/thermal/thermal_zone0/type": "soc-thermal\n",
    "sys/class/thermal/thermal_zone0/temp": "42000\n",
    "sys/class/net/lo/operstate": "unknown\n",
    "sys/class/net/wlan0/operstate": "down\n",
    "sys/class/net/wlan0/type": "1\n",
    "sys/class/net/wlan0/phy80211": "",
    "sys/class/udc/ff300000.usb/state": "not attached\n",
    **_cpu(4),
}

_ARKOS_LINKS = {
    "usr/lib/aarch64-linux-gnu/libmali.so.1": "libmali-bifrost-g31-rxp0-gbm.so",
    "usr/lib/aarch64-linux-gnu/libmali.so": "libmali.so.1",
    "usr/lib/aarch64-linux-gnu/libEGL.so.1": "libmali.so.1",
    "usr/lib/aarch64-linux-gnu/libgbm.so.1": "libmali.so.1",
    "usr/lib/arm-linux-gnueabihf/libmali.so.1": "libmali-bifrost-g31-rxp0-gbm.so",
    "lib/aarch64-linux-gnu/libc.so.6": "libc-2.30.so",
    "lib/arm-linux-gnueabihf/libc.so.6": "libc-2.30.so",
}

TREES = {"emuelec-3.4": (_EMUELEC, _EMUELEC_LINKS), "arkos-4.4": (_ARKOS, _ARKOS_LINKS)}


def build(root: Path, kind: str) -> Path:
    """Write the fake tree `kind` under `root` and return `root`."""
    files, links = TREES[kind]
    for rel, content in files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, bytes):
            p.write_bytes(content)
        else:
            p.write_text(content)
    for rel, target in links.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.symlink_to(target)
    return root
