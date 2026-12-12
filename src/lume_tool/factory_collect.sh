#!/bin/sh
# Read-only inventory and counter sampler for a factory system: EmuELEC (kernel 3.4,
# libMali.so) on the GA36 and ArkOS (kernel 4.4, libmali) on the R36S.
# lume-gpu task 1.3 (design D9, D12, D13; spec factory-benchmark, read-only collection).
#
# The PC sends it over ssh on stdin; nothing is installed or copied to the card:
#     ssh <user@host> sh -s -- <mode> [args] < factory_collect.sh
# Modes:
#     inventory [WINDOW]          key=value lines describing the system; WINDOW seconds
#                                 between two reads of /proc/interrupts (default 2, 0 = one)
#     sample SECONDS [INTERVAL]   one block of counters every INTERVAL s (default 1) on stdout
#     start SECONDS TAG           the same samples, detached, into one file on a tmpfs
#     fetch TAG                   print that file; remove it once the run has ended
#     clean TAG                   stop that run and remove its file
#
# What it keeps (tests/unit/test_factory_collect.py scans this text and runs it on a fake
# tree of each kernel):
#  - it only reads procfs, sysfs, debugfs and tracefs, the names of the GPU and C libraries
#    and the printable strings inside them, and a few keys of the RetroArch config;
#  - it never writes to the kernel: tracefs events are reported (present, enabled), never
#    switched on, and no sysfs or debugfs file is written;
#  - the only file it writes is its own sample file (start), and only after /proc/mounts
#    says the folder is a tmpfs, so the card is never written; fetch and clean remove that
#    one file and nothing else;
#  - no package manager, no mount, no copy, no module load, no privilege change.
# LUME_ROOT prefixes every path it reads (default empty: the live system).

R=${LUME_ROOT:-}
SCHEMA=1
LIBDIRS="lib lib64 lib32 usr/lib usr/lib64 usr/lib32 usr/local/lib lib/aarch64-linux-gnu
lib/arm-linux-gnueabihf usr/lib/aarch64-linux-gnu usr/lib/arm-linux-gnueabihf usr/lib/mali"

die() {
    printf 'error %s\n' "$*" >&2
    exit 2
}

kv() {
    printf '%s=%s\n' "$1" "$2"
}

# first_line FILE: the first line of a readable regular file (status 1 when none)
first_line() {
    [ -f "$1" ] && [ -r "$1" ] || return 1
    _fl=
    IFS= read -r _fl 2>/dev/null < "$1"
    [ -n "$_fl" ] || return 1
    printf '%s\n' "$_fl"
}

# kvf KEY FILE: KEY=<first line of FILE>, nothing when the file has no value
kvf() {
    _v=$(first_line "$2") && kv "$1" "$_v"
}

# all_lines FILE: every line of FILE joined by "; "
all_lines() {
    [ -f "$1" ] && [ -r "$1" ] || return 1
    _al=
    while IFS= read -r _l || [ -n "$_l" ]; do
        [ -n "$_l" ] || continue
        if [ -z "$_al" ]; then _al=$_l; else _al="$_al; $_l"; fi
    done 2>/dev/null < "$1"
    [ -n "$_al" ] || return 1
    printf '%s\n' "$_al"
}

# names DIR: the entries of DIR, space separated
names() {
    _n=
    for _e in "$1"/*; do
        [ -e "$_e" ] || continue
        _n="$_n ${_e##*/}"
    done
    printf '%s\n' "${_n# }"
}

# kernel_log: the kernel ring buffer, read only (a fake tree keeps it in <root>/dmesg)
kernel_log() {
    if [ -n "$R" ]; then
        [ -r "$R/dmesg" ] && cat "$R/dmesg"
    else
        dmesg 2>/dev/null
    fi
}

uptime_s() {
    _u=$(first_line "$R/proc/uptime") || _u=0
    printf '%s\n' "${_u%% *}"
}

is_display_irq() {
    case "$1" in
        *vop*|*VOP*|*lcd*|*LCD*|*tcon*|*TCON*|*disp*|*vblank*|*dsi*|*DSI*|*drm*) return 0 ;;
    esac
    return 1
}

is_gpu_irq() {
    case "$1" in
        *mali*|*Mali*|*MALI*|*gpu*|*GPU*|*JOB*|*MMU*) return 0 ;;
    esac
    return 1
}

is_watched_clk() {
    case "$1" in
        *gpu*|*mali*|*ddr*|*dmc*|*dram*|armclk|*apll*|*pll_cpu*|*cpu*) return 0 ;;
    esac
    return 1
}

# irq_lines PREFIX SEP: one line per display or GPU interrupt of /proc/interrupts:
# "<PREFIX><irq><SEP><sum over the CPUs> <controller and name>"
irq_lines() {
    [ -r "$R/proc/interrupts" ] || return 0
    set -f
    while read -r _num _rest; do
        case "$_num" in *:) ;; *) continue ;; esac
        is_display_irq "$_rest" || is_gpu_irq "$_rest" || continue
        _tot=0
        _desc=
        for _word in $_rest; do
            if [ -z "$_desc" ]; then
                case "$_word" in
                    *[!0-9]*) _desc=$_word ;;
                    *) _tot=$((_tot + _word)) ;;
                esac
            else
                _desc="$_desc $_word"
            fi
        done
        printf '%s%s%s%s %s\n' "$1" "${_num%:}" "$2" "$_tot" "$_desc"
    done < "$R/proc/interrupts"
    set +f
}

# lib_tokens FILE PATTERN: the distinct printable tokens of a binary that match PATTERN
lib_tokens() {
    tr -cs 'A-Za-z0-9._-' '\n' 2>/dev/null < "$1" | grep -E "$2" | sort -u | tr '\n' ' '
}

mount_type() {
    # mount_type DIR: the file system type mounted at DIR, by /proc/mounts
    [ -r "$R/proc/mounts" ] || return 1
    while read -r _dev _mnt _typ _rest; do
        if [ "$_mnt" = "$1" ]; then
            printf '%s\n' "$_typ"
            return 0
        fi
    done < "$R/proc/mounts"
    return 1
}

has_mount_type() {
    [ -r "$R/proc/mounts" ] || return 1
    while read -r _dev _mnt _typ _rest; do
        [ "$_typ" = "$1" ] && return 0
    done < "$R/proc/mounts"
    return 1
}

# --- inventory -------------------------------------------------------------------------

inv_system() {
    kvf kernel_release "$R/proc/sys/kernel/osrelease"
    kvf kernel_build "$R/proc/sys/kernel/version"
    for _f in "$R/etc/os-release" "$R/usr/lib/os-release"; do
        [ -r "$_f" ] || continue
        while IFS='=' read -r _k _v; do
            case "$_k" in
                NAME|ID|ID_LIKE|VERSION|VERSION_ID|PRETTY_NAME|BUILD_ID|VARIANT_ID)
                    _v=${_v#\"}
                    _v=${_v%\"}
                    kv "os.$_k" "$_v"
                    ;;
            esac
        done < "$_f"
        break
    done
    kvf os.release "$R/etc/release"
    _p="$R/usr/share/plymouth/themes/text.plymouth"
    if [ -r "$_p" ]; then
        while IFS='=' read -r _k _v; do
            [ "$_k" = title ] && kv os.plymouth_title "$_v"
        done < "$_p"
    fi
    [ -d "$R/home/ark" ] && kv os.arkos_home 1
    [ -d "$R/storage/.config/emuelec" ] || [ -d "$R/usr/config/emuelec" ] && kv os.emuelec_config 1
    if [ -r "$R/proc/cpuinfo" ]; then
        while IFS=':' read -r _k _v; do
            _v=${_v# }
            case "$_k" in
                Hardware*) kv cpu_hardware "$_v" ;;
                "CPU architecture"*) kv cpu_architecture "$_v" ;;
                "CPU part"*) kv cpu_part "$_v" ;;
            esac
        done < "$R/proc/cpuinfo"
    fi
    _m=$(first_line "$R/proc/meminfo") && kv mem_total "${_m#MemTotal:}"
}

inv_cpu() {
    _n=0
    for _d in "$R"/sys/devices/system/cpu/cpu[0-9]*; do
        [ -d "$_d" ] && _n=$((_n + 1))
    done
    kv cpu_count "$_n"
    kvf cpu_online "$R/sys/devices/system/cpu/online"
    _c="$R/sys/devices/system/cpu/cpu0/cpufreq"
    kvf cpu_cpuinfo_max_khz "$_c/cpuinfo_max_freq"
    kvf cpu_cpuinfo_min_khz "$_c/cpuinfo_min_freq"
    kvf cpu_scaling_max_khz "$_c/scaling_max_freq"
    kvf cpu_scaling_min_khz "$_c/scaling_min_freq"
    kvf cpu_available_khz "$_c/scaling_available_frequencies"
    kvf cpu_governor "$_c/scaling_governor"
}

inv_devfreq() {
    _seen=
    for _d in "$R"/sys/class/devfreq/* "$R"/sys/devices/platform/sunxi-ddrfreq/devfreq/*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        case " $_seen " in *" $_id "*) continue ;; esac
        _seen="$_seen $_id"
        for _a in max_freq min_freq cur_freq available_frequencies governor; do
            kvf "devfreq.$_id.$_a" "$_d/$_a"
        done
        if [ -e "$_d/load" ]; then
            _v=$(first_line "$_d/load") || _v=unreadable
            kv "devfreq.$_id.load" "$_v"
        fi
    done
}

inv_gpu_kernel() {
    for _m in mali mali_kbase bifrost_kbase midgard_kbase; do
        _d="$R/sys/module/$_m"
        [ -d "$_d" ] || continue
        kv gpu_module "$_m"
        kvf gpu_module_version "$_d/version"
        kvf gpu_module_srcversion "$_d/srcversion"
        for _p in "$_d"/parameters/*; do
            [ -f "$_p" ] && kvf "gpu_param.${_p##*/}" "$_p"
        done
    done
    if [ -r "$R/proc/modules" ]; then
        while read -r _mod _rest; do
            case "$_mod" in mali|*_kbase) kv gpu_module_loaded "$_mod" ;; esac
        done < "$R/proc/modules"
    fi
    # the GPU lines of the kernel log (read, never cleared): the kbase DDK version is there
    kernel_log | grep -i -E 'mali|kbase|ddk' | head -n 8 | {
        _i=0
        while IFS= read -r _l; do
            _i=$((_i + 1))
            kv "gpu_dmesg.$_i" "${_l#*] }"
        done
    }
    for _d in "$R"/sys/devices/platform/*gpu* "$R"/sys/devices/platform/*mali*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        kv "gpu_dev.$_id.entries" "$(names "$_d")"
        kvf "gpu_dev.$_id.gpuinfo" "$_d/gpuinfo"
        for _a in utilisation utilization; do
            [ -e "$_d/$_a" ] || continue
            _v=$(first_line "$_d/$_a") || _v=unreadable
            kv "gpu_dev.$_id.$_a" "$_v"
        done
    done
}

inv_debugfs() {
    _dbg="$R/sys/kernel/debug"
    if [ -d "$_dbg" ] && [ -r "$_dbg" ] && [ -x "$_dbg" ] && [ -n "$(names "$_dbg")" ]; then
        kv debugfs readable
    elif has_mount_type debugfs; then
        kv debugfs unreadable
        return 0
    else
        kv debugfs absent
        return 0
    fi
    for _d in "$_dbg"/mali*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        kv "gpu_debugfs.$_id.entries" "$(names "$_d")"
        kvf "gpu_debugfs.$_id.version" "$_d/version"
    done
    if [ -r "$_dbg/clk/clk_summary" ]; then
        while read -r _cn _en _pr _rate _rest; do
            case "$_rate" in ''|*[!0-9]*) continue ;; esac
            is_watched_clk "$_cn" && kv "clk.$_cn" "$_rate"
        done < "$_dbg/clk/clk_summary"
    else
        for _d in "$_dbg"/clk/*; do
            [ -d "$_d" ] || continue
            is_watched_clk "${_d##*/}" || continue
            kvf "clk.${_d##*/}" "$_d/clk_rate" || kvf "clk.${_d##*/}" "$_d/rate"
        done
    fi
    for _d in "$_dbg"/dri/[0-9]*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        kv "dri.$_id.entries" "$(names "$_d")"
        kvf "dri.$_id.driver" "$_d/name"
        [ -r "$_d/summary" ] || continue
        _i=0
        while IFS= read -r _l; do
            case "$_l" in
                *"Display mode"*|*"clk["*|*"H:"*|*"V:"*|*ACTIVE*)
                    _i=$((_i + 1))
                    kv "dri.$_id.summary.$_i" "$_l"
                    ;;
            esac
        done < "$_d/summary"
    done
}

inv_tracefs() {
    _t=
    for _c in "$R/sys/kernel/tracing" "$R/sys/kernel/debug/tracing"; do
        if [ -d "$_c/events" ] && [ -r "$_c/events" ]; then
            _t=$_c
            break
        fi
    done
    if [ -z "$_t" ]; then
        if has_mount_type tracefs || has_mount_type debugfs; then
            kv tracefs unreadable
        else
            kv tracefs absent
        fi
        return 0
    fi
    kv tracefs readable
    kv trace_event_systems "$(names "$_t/events")"
    [ -d "$_t/events/drm" ] && kv trace_drm_events "$(names "$_t/events/drm")"
    for _e in "$_t"/events/drm/drm_vblank_event*; do
        [ -d "$_e" ] || continue
        kvf "trace_enabled.${_e##*/}" "$_e/enable"
    done
    [ -r "$_t/trace_pipe" ] && kv trace_pipe readable
}

inv_display() {
    for _d in "$R"/sys/class/drm/card[0-9]*-*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        kvf "drm.$_id.status" "$_d/status"
        kvf "drm.$_id.enabled" "$_d/enabled"
        _v=$(all_lines "$_d/modes") && kv "drm.$_id.modes" "$_v"
    done
    for _d in "$R"/sys/class/drm/card[0-9]; do
        [ -r "$_d/device/uevent" ] || continue
        while IFS='=' read -r _k _v; do
            case "$_k" in
                DRIVER) kv "drm.${_d##*/}.driver" "$_v" ;;
                OF_COMPATIBLE_0) kv "drm.${_d##*/}.compatible" "$_v" ;;
            esac
        done < "$_d/device/uevent"
    done
    for _d in "$R"/sys/class/graphics/fb[0-9]*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        kvf "fb.$_id.id" "$_d/name"
        kvf "fb.$_id.mode" "$_d/mode"
        _v=$(all_lines "$_d/modes") && kv "fb.$_id.modes" "$_v"
        kvf "fb.$_id.virtual_size" "$_d/virtual_size"
        kvf "fb.$_id.bits_per_pixel" "$_d/bits_per_pixel"
    done
    [ -e "$R/dev/fb0" ] && kv dev_fb0 1
    _f="$R/sys/class/disp/disp/attr/sys"
    if [ -r "$_f" ]; then
        _i=0
        while IFS= read -r _l && [ "$_i" -lt 40 ]; do
            [ -n "$_l" ] || continue
            _i=$((_i + 1))
            kv "disp_sys.$_i" "$_l"
        done < "$_f"
    fi
    for _d in "$R"/sys/class/backlight/*; do
        [ -d "$_d" ] || continue
        kvf "backlight.${_d##*/}.brightness" "$_d/brightness"
        kvf "backlight.${_d##*/}.max_brightness" "$_d/max_brightness"
    done
}

inv_libs() {
    _i=0
    _j=0
    _k=0
    for _dir in $LIBDIRS; do
        [ -d "$R/$_dir" ] || continue
        for _f in "$R/$_dir"/libmali*.so* "$R/$_dir"/libMali*.so*; do
            [ -e "$_f" ] || [ -L "$_f" ] || continue
            _i=$((_i + 1))
            kv "gpu_lib.$_i.soname" "${_f##*/}"
            kv "gpu_lib.$_i.dir" "$_dir"
            if [ -L "$_f" ]; then
                _t=$(readlink "$_f")
                kv "gpu_lib.$_i.link" "${_t##*/}"
                continue
            fi
            [ -r "$_f" ] || continue
            kv "gpu_lib.$_i.versions" \
                "$(lib_tokens "$_f" '^r[0-9]+p[0-9]+-[0-9A-Za-z]+$')"
            kv "gpu_lib.$_i.symbols" "$(lib_tokens "$_f" \
                '^(gbm_create_device|fbdev_window|XOpenDisplay|xcb_connect|wl_display_connect|Mali-[A-Z]?[0-9]+)$')"
        done
        for _f in "$R/$_dir"/libEGL.so* "$R/$_dir"/libGLESv2.so* "$R/$_dir"/libgbm.so*; do
            [ -e "$_f" ] || [ -L "$_f" ] || continue
            _j=$((_j + 1))
            kv "egl_lib.$_j.soname" "${_f##*/}"
            kv "egl_lib.$_j.dir" "$_dir"
            if [ -L "$_f" ]; then
                _t=$(readlink "$_f")
                kv "egl_lib.$_j.link" "${_t##*/}"
            fi
        done
        for _f in "$R/$_dir"/libc-[0-9]*.so "$R/$_dir"/libc.so.6 "$R/$_dir"/ld-musl-*.so.1; do
            [ -e "$_f" ] || [ -L "$_f" ] || continue
            _k=$((_k + 1))
            kv "libc.$_k.soname" "${_f##*/}"
            kv "libc.$_k.dir" "$_dir"
            if [ -L "$_f" ]; then
                _t=$(readlink "$_f")
                kv "libc.$_k.link" "${_t##*/}"
                continue
            fi
            case "$_f" in
                */libc.so.6)
                    [ -r "$_f" ] && kv "libc.$_k.symvers" "$(lib_tokens "$_f" '^GLIBC_2\.[0-9]+$')"
                    ;;
            esac
        done
    done
}

inv_programs() {
    _b=
    for _f in usr/bin/Xorg usr/lib/xorg/Xorg usr/bin/weston usr/bin/sway usr/bin/retroarch \
        usr/bin/retroarch32 usr/local/bin/retroarch usr/local/bin/retroarch32 \
        opt/retroarch/bin/retroarch usr/bin/emulationstation opt/ppsspp/PPSSPPSDL \
        usr/bin/ppsspp usr/bin/PPSSPPSDL; do
        [ -e "$R/$_f" ] && _b="$_b ${_f##*/}"
    done
    kv programs "${_b# }"
    _p=
    for _c in "$R"/proc/[0-9]*/comm; do
        [ -r "$_c" ] || continue
        _n=
        IFS= read -r _n 2>/dev/null < "$_c" || [ -n "$_n" ] || continue
        case "$_n" in
            retroarch*|emulationstatio*|Xorg|X|weston|sway|kmscon|ppsspp*|PPSSPP*|drastic|\
            sshd|dropbear|connmand|NetworkManager|wpa_supplicant|hostapd|dnsmasq|udhcpd)
                case " $_p " in *" $_n "*) ;; *) _p="$_p $_n" ;; esac
                ;;
        esac
    done
    kv processes "${_p# }"
    _i=0
    for _f in "$R"/home/*/.config/retroarch/retroarch.cfg \
        "$R"/home/*/.config/retroarch32/retroarch.cfg \
        "$R"/storage/.config/retroarch/retroarch.cfg \
        "$R"/root/.config/retroarch/retroarch.cfg; do
        [ -r "$_f" ] || continue
        _i=$((_i + 1))
        _flavor=${_f%/retroarch.cfg}
        kv "ra.$_i.flavor" "${_flavor##*/}"
        while IFS= read -r _l; do
            case "$_l" in
                network_cmd_enable*|network_cmd_port*|fps_show*|framecount_show*|\
                video_vsync*|video_driver*|video_context_driver*|video_threaded*|\
                video_swap_interval*|video_max_swapchain_images*|video_hard_sync*|\
                video_frame_delay*|video_refresh_rate*|log_verbosity*)
                    _k=${_l%%=*}
                    _k=${_k%% *}
                    _v=${_l#*=}
                    _v=${_v# }
                    _v=${_v#\"}
                    _v=${_v%\"}
                    kv "ra.$_i.$_k" "$_v"
                    ;;
            esac
        done < "$_f"
    done
}

inv_power_net() {
    for _d in "$R"/sys/class/power_supply/*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        for _a in type status capacity current_now voltage_now power_now; do
            kvf "psu.$_id.$_a" "$_d/$_a"
        done
    done
    for _d in "$R"/sys/class/thermal/thermal_zone*; do
        [ -d "$_d" ] || continue
        kvf "thermal.${_d##*/}.type" "$_d/type"
        kvf "thermal.${_d##*/}.temp" "$_d/temp"
    done
    for _d in "$R"/sys/class/net/*; do
        [ -d "$_d" ] || continue
        _id=${_d##*/}
        [ "$_id" = lo ] && continue
        kvf "net.$_id.operstate" "$_d/operstate"
        kvf "net.$_id.type" "$_d/type"
        if [ -d "$_d/wireless" ] || [ -e "$_d/phy80211" ]; then
            kv "net.$_id.wireless" 1
        fi
    done
    kv usb_udc "$(names "$R/sys/class/udc")"
    [ -d "$R/sys/kernel/config/usb_gadget" ] && kv usb_gadget_configfs \
        "$(names "$R/sys/kernel/config/usb_gadget")"
    for _m in g_ether g_cdc g_multi usb_f_rndis usb_f_ecm; do
        [ -d "$R/sys/module/$_m" ] && kv "usb_gadget_module.$_m" 1
    done
    _t=
    for _m in /dev/shm /run /tmp /var/run /var/volatile; do
        [ "$(mount_type "$_m")" = tmpfs ] && _t="$_t ${_m#/}"
    done
    kv tmpfs "${_t# }"
    _r=$(mount_type /) && kv root_fs "$_r"
}

inventory() {
    _w=${1:-2}
    case "$_w" in ''|*[!0-9]*) die "the interrupt window must be whole seconds" ;; esac
    kv schema "$SCHEMA"
    kv mode inventory
    inv_system
    inv_cpu
    inv_devfreq
    inv_gpu_kernel
    inv_debugfs
    inv_tracefs
    inv_display
    inv_libs
    inv_programs
    inv_power_net
    kv irq_window "$_w"
    kv irq0.uptime "$(uptime_s)"
    irq_lines irq0. =
    if [ "$_w" -gt 0 ]; then
        sleep "$_w"
        kv irq1.uptime "$(uptime_s)"
        irq_lines irq1. =
    fi
    kv end 1
}

# --- samples ---------------------------------------------------------------------------

sample_once() {
    printf 's %s\n' "$(uptime_s)"
    if [ -r "$R/proc/stat" ]; then
        while read -r _l; do
            case "$_l" in
                cpu*) printf 'stat %s\n' "$_l" ;;
                *) break ;;
            esac
        done < "$R/proc/stat"
    fi
    irq_lines 'irq ' ' '
    _v=$(first_line "$R/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq") &&
        printf 'cpufreq %s\n' "$_v"
    for _d in "$R"/sys/class/devfreq/* "$R"/sys/devices/platform/sunxi-ddrfreq/devfreq/*; do
        [ -d "$_d" ] || continue
        _v=$(first_line "$_d/cur_freq") && printf 'devfreq %s %s\n' "${_d##*/}" "$_v"
        _v=$(first_line "$_d/load") && printf 'devload %s %s\n' "${_d##*/}" "$_v"
    done
    for _f in "$R"/sys/devices/platform/*gpu*/utilisation \
        "$R"/sys/devices/platform/*mali*/utilisation \
        "$R"/sys/kernel/debug/mali*/utilization*; do
        _v=$(first_line "$_f") && printf 'gpuutil %s %s\n' "${_f##*/}" "$_v"
    done
    _f="$R/sys/class/disp/disp/attr/sys"
    if [ -r "$_f" ]; then
        while IFS= read -r _l; do
            case "$_l" in *fps*|*irq*|*vsync*) printf 'disp %s\n' "$_l" ;; esac
        done < "$_f"
    fi
    for _d in "$R"/sys/class/power_supply/*; do
        [ "$(first_line "$_d/type")" = Battery ] || continue
        printf 'bat %s %s %s %s %s\n' \
            "$(first_line "$_d/current_now" || echo -)" \
            "$(first_line "$_d/voltage_now" || echo -)" \
            "$(first_line "$_d/power_now" || echo -)" \
            "$(first_line "$_d/status" || echo -)" \
            "$(first_line "$_d/capacity" || echo -)"
    done
    for _d in "$R"/sys/class/thermal/thermal_zone*; do
        _v=$(first_line "$_d/temp") && printf 'temp %s %s\n' "${_d##*/}" "$_v"
    done
}

sample() {
    _secs=$1
    _int=${2:-1}
    case "$_secs" in ''|*[!0-9]*) die "seconds must be a whole number" ;; esac
    case "$_int" in ''|*[!0-9]*) die "the interval must be whole seconds" ;; esac
    _step=$_int
    [ "$_step" -gt 0 ] || _step=1
    printf 'begin %s %s\n' "$SCHEMA" "$_secs"
    _i=0
    while :; do
        sample_once
        [ "$_i" -ge "$_secs" ] && break
        _i=$((_i + _step))
        [ "$_int" -gt 0 ] && sleep "$_int"
    done
    printf 'end 1\n'
}

# --- detached runs on a tmpfs ----------------------------------------------------------

check_tag() {
    case "$1" in
        ''|*[!A-Za-z0-9_-]*) die "the tag must be letters, digits, - or _" ;;
    esac
}

# run_file TAG: the sample file of TAG on the first tmpfs folder (never the card)
run_file() {
    for _m in /dev/shm /run /tmp; do
        [ "$(mount_type "$_m")" = tmpfs ] || continue
        [ -d "$R$_m" ] && [ -w "$R$_m" ] || continue
        printf '%s/lume-bench-%s.txt\n' "$R$_m" "$1"
        return 0
    done
    return 1
}

start() {
    check_tag "$2"
    case "$1" in ''|*[!0-9]*) die "seconds must be a whole number" ;; esac
    out=$(run_file "$2") || die "no writable tmpfs (/dev/shm, /run, /tmp): nothing started"
    [ -e "$out" ] && die "a run with this tag exists; fetch or clean it first"
    (
        trap '' HUP
        read -r _pid _rest < /proc/self/stat
        printf 'pid %s\n' "$_pid"
        sample "$1"
    ) >>"$out" 2>/dev/null </dev/null &
    printf 'started %s\n' "$2"
}

fetch() {
    check_tag "$1"
    out=$(run_file "$1") || die "no tmpfs folder"
    [ -f "$out" ] || die "no run with this tag"
    cat "$out"
    if grep -q '^end 1$' "$out"; then
        rm -f -- "$out"
    else
        printf 'state running\n'
    fi
}

clean() {
    check_tag "$1"
    out=$(run_file "$1") || die "no tmpfs folder"
    [ -f "$out" ] || die "no run with this tag"
    if ! grep -q '^end 1$' "$out"; then
        read -r _k _pid < "$out"
        case "$_k $_pid" in
            "pid "*[!0-9]*|"pid ") ;;
            "pid "*) [ -d "/proc/$_pid" ] && kill "$_pid" 2>/dev/null ;;
        esac
    fi
    rm -f -- "$out"
    printf 'cleaned %s\n' "$1"
}

mode=${1:-inventory}
[ "$#" -gt 0 ] && shift
case "$mode" in
    inventory) inventory "$@" ;;
    sample) sample "$@" ;;
    start) start "$@" ;;
    fetch) fetch "$@" ;;
    clean) clean "$@" ;;
    *) die "unknown mode: $mode" ;;
esac
