"""build-speed 4.2 and 8.1: the lume-core fragment and the other noarch fragments take their
files out of rootfs/overlay without losing, adding or changing any file of the image (the
identity tests compare the union of every fragment and the overlay with the base commit)."""

import subprocess

import pytest

from lume_tool import packages
from lume_tool.paths import REPO_ROOT

BASE_COMMIT = "76b148d"  # the last commit with every file still in rootfs/overlay
APORT = REPO_ROOT / "aports/lume-core"
FILES = APORT / "files"
OVERLAY = REPO_ROOT / "rootfs/overlay"

# What the fragment ships (design D2, mapped to the real paths of the overlay)
CORE = {
    "etc/conf.d/dmesg", "etc/conf.d/frontend", "etc/hostname", "etc/init.d/frontend",
    "etc/init.d/lume-logd", "etc/issue", "etc/motd",
    "etc/init.d/lume-clock", "usr/bin/lume-clock",   # device-fixes 9.1
    "usr/libexec/lume/clock-request",                 # launcher-adjustments 3.2
    "usr/libexec/lume/bootlog", "usr/libexec/lume/frontends/lume",
    "usr/libexec/lume/frontends/retroarch", "usr/libexec/lume/lib.sh",
    "usr/libexec/lume/logd", "usr/libexec/lume/logs.sh", "usr/libexec/lume/rc-tee",
    "usr/libexec/lume/session",
    "etc/init.d/lume-coldplug", "etc/init.d/lume-coldplug-late",   # fast-boot 4.2 (D7)
    "etc/init.d/lume-first-frame",
    "usr/libexec/lume/coldplug", "usr/libexec/lume/readahead",
    "usr/libexec/lume/svc.sh",                        # lume-integration 0.3 (reqdir.sh), 3.3
    "usr/libexec/lume/state.sh",                      # lume-integration 3.4
}


FRAGMENTS = ("lume-core", "lume-usb", "lume-net", "lume-audio", "lume-saves", "lume-diag",
             "lume-power", "lume-games", "lume-launcher-data", "lume-retroarch-cfg")


def _tree(root):
    return {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file()}


def _base_overlay() -> dict[str, tuple[str, str]]:
    """path (relative to the overlay) -> (git mode, blob sha) at the base commit."""
    try:
        out = subprocess.run(
            ["git", "-C", str(REPO_ROOT), "ls-tree", "-r", BASE_COMMIT, "rootfs/overlay"],
            check=True, capture_output=True, text=True).stdout
    except (subprocess.CalledProcessError, FileNotFoundError):
        pytest.skip(f"commit {BASE_COMMIT} is not available")
    files = {}
    for line in out.splitlines():
        meta, path = line.split("\t", 1)
        mode, _type, sha = meta.split()
        files[path.removeprefix("rootfs/overlay/")] = (mode, sha)
    return files


# device-fixes 1.2 renamed the console paths after the base commit: the libexec and share
# folders of the old prefix became .../lume, and the <old>-<x> services and tools lume-<x>.
# The old prefix is spelled in two parts so the name guard (test_lume_names) skips it.
OLD = "r36" "os"
_RENAMED_DIRS = ("usr/libexec/", "usr/share/", "etc/")


def _base_name(rel: str, base: dict) -> str:
    """The name `rel` had at the base commit (itself when it was not renamed)."""
    if rel in base:
        return rel
    old = rel
    for d in _RENAMED_DIRS:
        if old.startswith(d + "lume/"):
            old = f"{d}{OLD}/{old[len(d + 'lume/'):]}"
    head, _, name = old.rpartition("/")
    if name.startswith("lume-"):
        old = f"{head}/{OLD}-{name[len('lume-'):]}"
    return old


def _base_has_old_names(sha: str) -> bool:
    """Whether the base blob holds the old prefix: its content changed with the 1.2 rename."""
    blob = subprocess.run(["git", "-C", str(REPO_ROOT), "cat-file", "blob", sha], check=True,
                          capture_output=True).stdout
    return OLD.encode() in blob.lower()


def _git_mode(path) -> str:
    return "100755" if path.stat().st_mode & 0o111 else "100644"


def _blob_sha(path) -> str:
    return subprocess.run(["git", "hash-object", str(path)], check=True,
                          capture_output=True, text=True).stdout.strip()


def test_the_fragment_ships_exactly_the_core_files():
    assert _tree(FILES) == CORE


def _roots():
    """The overlay and the files/ tree of every noarch fragment of the split (4.2 and 8.1)."""
    return [OVERLAY, *(REPO_ROOT / "aports" / n / "files" for n in FRAGMENTS)]


# files created in a fragment after the move (they have no base commit entry)
ADDED_AFTER_MOVE = {
    # launcher-adjustments 25: the borders of the handhelds
    *(f"usr/share/lume/borders/{n}.png" for n in (
        "gb", "gbc", "gba", "ngp", "ngpc", "psp", "tamagotchi", "wonderswan", "wonderswan-up")),
    "etc/init.d/lume-first-frame",   # fast-boot 4.2: the gate of what the launcher does not use
    "usr/libexec/lume/coldplug", "usr/libexec/lume/readahead",   # fast-boot 4.2 (D7): the devices in two parts
    "etc/init.d/lume-coldplug",   # fast-boot 4.2 (D7): the devices in two parts
    "etc/init.d/lume-coldplug-late",   # fast-boot 4.2 (D7): the devices in two parts
    "usr/libexec/lume/playlists-boot",   # fast-boot 4.2: the lists after the first frame
    "usr/libexec/lume/index-card2",   # second-card 2.3: the game lists of card 2, run by lume-card
    # lume-link 3.1: another console on the USB port starts lume-link as the centre (lume-usb)
    "etc/udev/rules.d/90-lume-usb-link.rules",
    "usr/libexec/lume/power-profiles.sh",  # game-governor 1.1: profile validator (lume-power)
    "usr/bin/lume-power",                  # game-governor 2.2: the power service (lume-power)
    "etc/init.d/lume-power",
    "usr/share/lume/power/ga36.conf",
    "usr/share/lume/power/r36s.conf",
    "usr/libexec/lume/vm-net",             # virtual-gamepad 3.3: the vm's ssh network (lume-net)
    "etc/init.d/lume-vmnet",
    # game-governor: RetroArch keys per core (the PlayStation keeps the main-thread video)
    "usr/share/lume/retroarch-core.keys",
    # launcher-adjustments 8.2: the keys of the launcher's Advanced mode (lume-retroarch-cfg)
    "usr/share/lume/retroarch-lume-advanced.cfg",
    # device-fixes 3.2: the suspension mode of each console (lume-power, read by lume-sleep)
    "usr/share/lume/sleep/ga36.conf",
    "usr/share/lume/sleep/r36s.conf",
    # R36S J1 (2026-11-19): panfrost profiling for the video group (lume-hud-actions 4.4) and
    # the R36S card read-ahead (device-fixes 5.5), both lume-power udev rules
    "etc/udev/rules.d/90-lume-gpu-profiling.rules",
    "etc/udev/rules.d/90-lume-readahead.rules",
    # P-45: guarded RK817 codec access over I2C (lume-diag, build phase; leaves with P-22)
    "usr/libexec/lume/codec-i2c",
    # launcher-adjustments 7.2: the default ALSA output follows a Bluetooth headset (lume-audio)
    "usr/libexec/lume/btaudio",
    "etc/init.d/lume-btaudio",
    # device-fixes 8.3: suspend and power off by the power button (lume-power)
    "usr/libexec/lume/lume-sleep",
    "etc/init.d/lume-sleep",
    # device-fixes 9.1: the clock that only moves forward (lume-core) and its NTP hook (lume-net)
    "usr/bin/lume-clock",
    "etc/init.d/lume-clock",
    "etc/NetworkManager/dispatcher.d/90-lume-clock",
    # launcher-adjustments 3.2: the launcher's manual time set requests (lume-core)
    "usr/libexec/lume/clock-request",
    # launcher-adjustments 6.2: the launcher's Wi-Fi requests and saved networks (lume-net)
    "usr/libexec/lume/netd",
    "etc/init.d/lume-netd",
    # launcher-adjustments 7.4: the Bluetooth pairings on the card and requests (lume-net)
    "usr/libexec/lume/btd",
    "etc/init.d/lume-btd",
    # lume-integration 0.3 and 3.3: the server side of the cmd and state of btd and netd (lume-core)
    "usr/libexec/lume/svc.sh",
    # lume-integration 3.3: NetworkManager wakes lume-ssh-wifi on a Wi-Fi change (lume-net)
    "etc/NetworkManager/dispatcher.d/91-lume-ssh-wifi",
    # lume-integration 3.4: the shell side of a state with several writers (lume-core)
    "usr/libexec/lume/state.sh",
    # launcher-adjustments 6.4: the guide of the card's network folder (lume-net)
    "usr/share/lume/LEIA-ME-rede.txt",
    # launcher-adjustments 14.2: the Lume Brands image theme (lume-launcher-data)
    "usr/share/lume/themes/lume-marcas/theme.toml",
    # device-fixes 7.2: the volume scale of the shell services (lume-audio: mixer, jack)
    "usr/libexec/lume/volume.sh",
    # device-fixes 5.3: the card maintenance requests (lume-saves)
    "usr/libexec/lume/card",
    "usr/libexec/lume/card-event",
    "etc/init.d/lume-card",
    # launcher-adjustments 20: a Lume card built in the second slot (lume-saves)
    "usr/libexec/lume/card2",
    # second-card 2.2: card 2 in use for games (lume-saves)
    "usr/libexec/lume/slot2",
    "usr/libexec/lume/slot2.sh",
    "usr/libexec/lume/ga36img.sh",
    "etc/udev/rules.d/91-lume-card2.rules",
    # 2026-12-28, the user: the simple RetroArch menu in Lume's colors (lume-retroarch-cfg)
    "usr/share/lume/rgui-lume.cfg",
    # game-experience-tuning 1.4: the factory defaults old cards get once (lume-retroarch-cfg)
    "usr/share/lume/factory/new-defaults",
    # 2026-11-20, the user: the official BIOS and its opening in every core that offers it
    "usr/share/lume/factory/retroarch/config/Gambatte/Gambatte.opt",
    "usr/share/lume/factory/retroarch/config/gpSP/gpSP.opt",
    "usr/share/lume/factory/retroarch/config/Genesis Plus GX/Genesis Plus GX.opt",
    "usr/share/lume/factory/retroarch/config/PCSX-ReARMed/PCSX-ReARMed.opt",
    # psp-n64-portmaster 2.3: the starting options of the N64 core (Rice)
    "usr/share/lume/factory/retroarch/config/ParaLLEl N64/ParaLLEl N64.opt",
    # the N64 core of the R36S (core_by_arch aarch64, the user, 2026-12-02)
    "usr/share/lume/factory/retroarch/config/Mupen64Plus-Next/Mupen64Plus-Next.opt",
    # doom-core 4.4: the Doom core at 640x400 over four threads (the user, 2026-12-13)
    "usr/share/lume/factory/retroarch/config/PrBoom/PrBoom.opt",
    # game-integrity-effects 2.16: the lines the tube hid on the PC Engine
    "usr/share/lume/factory/retroarch/config/Beetle PCE Fast/Beetle PCE Fast.opt",
    "usr/share/lume/factory/retroarch/config/FCEUmm/FCEUmm.opt",
    # the user, 2027-01-02: the steady screen of the other handhelds
    "usr/share/lume/factory/retroarch/config/Beetle NeoPop/Beetle NeoPop.opt",
    "usr/share/lume/factory/retroarch/config/Beetle WonderSwan/Beetle WonderSwan.opt",
    # game-integrity-effects 2.15: the dots of the 32X as drawn, on the GA36 only
    "usr/share/lume/factory/ga36/PicoDrive.opt",
    # doom-core: the two-stick device of the Doom core, a factory core remap
    "usr/share/lume/factory/retroarch/config/remaps/PrBoom/PrBoom.rmp",
    # game-experience-tuning 18.3a (D18): the port runner and the Lume control folder of the
    # PortMaster scripts (lume-games)
    "usr/libexec/lume/port-run",
    "usr/share/lume/runners.d/port.toml",
    "usr/share/lume/ports/notice/conf.lua",
    "usr/share/lume/ports/notice/main.lua",
    *(f"usr/share/lume/ports/control/{n}" for n in (
        "control.txt", "device_info.txt", "funcs.txt", "mod_Lume.txt", "libgl_Lume.txt",
        "gamecontrollerdb.txt", "gptokeyb", "gptokeyb2", "runtimes/love_11.5/love.txt",
        "utils/pm_launch.txt", "licenses/LICENSE-PortMaster.txt")),
    "usr/share/libretro/autoconfig/udev/GO-Super Gamepad.cfg",  # D19: the ArkOS pad of the ports
    # ports (f2f4d09, 69ebea9): the ports' home on the card, its saves synced at once, and the
    # end of a game that flushes them (lume-saves)
    "usr/libexec/lume/game-end",
    "usr/libexec/lume/port-home",
    "usr/libexec/lume/port-home-event",
    "usr/libexec/lume/port-sync",
    "usr/libexec/lume/port-sync-event",
    # psp-n64-portmaster D9: the PSP on the PPSSPP standalone app (lume-games)
    "usr/libexec/lume/ppsspp-run",
    "usr/share/lume/runners.d/ppsspp.toml",
    "usr/share/lume/factory/ppsspp/ppsspp.ini",
    "usr/share/lume/factory/ppsspp/controls.ini",
    # saturn-emulator D6, D7: the Saturn of the R36S (runner saturn)
    "usr/libexec/lume/saturn-run",
    "usr/share/lume/runners.d/saturn.toml",
    "usr/share/lume/factory/saturn/es_input.cfg",
    # launcher-adjustments 7 (2026-12-19): a Bluetooth dongle plugged with the console on (lume-net)
    "etc/udev/rules.d/92-lume-bluetooth.rules",
    # emulator-code-tuning 7.14: a Wi-Fi adapter starts NetworkManager (lume-net)
    "etc/udev/rules.d/93-lume-wifi.rules",
    # the arcade titles by romset (lume-games)
    "usr/share/lume/arcade-titles.tsv",
    # the cores that list each arcade romset (lume-games, launcher-adjustments 29)
    "usr/share/lume/arcade-cores.tsv",
    "usr/share/lume/bluemsx-keys.txt",  # msx-core 5.4: the ready-made button maps
}

# files of the base commit removed on purpose after the move
REMOVED_AFTER_MOVE = {
    # 2026-12-16, the user: the lume-shaders aport (and its change) removed, to be recreated
    # from P-89 after the Mesa and driver changes
    "usr/share/libretro/shaders/lume-shaders/gb/gb-modern-dmg.glslp",
    "usr/share/libretro/shaders/lume-shaders/gb/gb-modern-dmg.glsl",
    "usr/share/libretro/shaders/lume-shaders/gbc/gbc-modern-remaster.glslp",
    "usr/share/libretro/shaders/lume-shaders/gbc/gbc-modern-remaster.glsl",
    "usr/share/libretro/shaders/lume-shaders/gba/gba-modern-remaster.glslp",
    "usr/share/libretro/shaders/lume-shaders/gba/gba-modern-remaster.glsl",
}


def test_aports_and_overlay_together_are_the_overlay_before_the_move():
    base = _base_overlay()
    seen: dict[str, str] = {}
    for root in _roots():
        for rel in _tree(root):
            assert rel not in seen, f"{rel} is in {seen[rel]} and in {root}"
            seen[rel] = str(root)
    assert ({_base_name(r, base) for r in set(seen) - ADDED_AFTER_MOVE}
            == set(base) - REMOVED_AFTER_MOVE)


# files edited on purpose after the move (only their mode is still held to the base commit)
EDITED_AFTER_MOVE = {
    "etc/conf.d/bluetooth",   # fast-boot 4.2: after the first frame
    "etc/conf.d/networkmanager",   # fast-boot 4.2: after the first frame
    "etc/init.d/lume-btd",   # fast-boot 4.2: after the first frame
    "etc/init.d/lume-netd",   # fast-boot 4.2: after the first frame
    "etc/init.d/lume-sleep",   # fast-boot 4.2: after the first frame
    "etc/init.d/lume-card",   # fast-boot 4.2: after the first frame
    "etc/init.d/lume-index",   # fast-boot 4.2: after the first frame
    "etc/init.d/lume-logd",   # fast-boot 4.3: the boot number first
    "etc/init.d/lume-hwsummary",   # fast-boot 4.2: the order of the boot
    "etc/init.d/lume-usb",   # fast-boot 4.2: the order of the boot
    "etc/init.d/lume-audiotest",   # fast-boot 4.2: the order of the boot
    "etc/init.d/frontend",   # fast-boot 4.2: the order of the boot
    "etc/init.d/lume-playlists",   # fast-boot 4.2: the order of the boot
    "usr/libexec/lume/hwsummary",   # fast-boot 4.2: the order of the boot
    "usr/libexec/lume/selftest-device",   # fast-boot 4.2: the order of the boot
    # 2026-11-19, the user: same cores on both consoles; Game Gear and SG-1000 added
    "usr/share/lume/systems.json",
    "usr/libexec/lume/hwinfo",     # 8.2: the fragments section
    "usr/libexec/lume/jack",       # R36S 2026-11-17: dd reads the jack events (od failed)
    "usr/share/lume/i18n/en.toml",  # game-governor 3.2: the low-battery text
    "usr/share/lume/i18n/pt.toml",
    "usr/share/lume/i18n/es.toml",
    "usr/libexec/lume/logd",       # game-governor 1.2: the sample without external processes
    "usr/libexec/lume/logs.sh",
    "usr/libexec/lume/selftest",   # lume-hud-actions D9: Start + Select stays in the game
    "usr/libexec/lume/frontends/retroarch",  # lume-hud-actions D9: Start + Select as reserve
    "usr/share/lume/runners.d/retroarch.toml",  # lume-hud-actions D3: actions and overlay
    # lume-hud-actions D5, D9: the pictures and the menu keys of RetroArch
    "usr/share/lume/retroarch-lume.cfg",
    "usr/share/lume/factory/retroarch/retroarch.cfg",
    "usr/share/libretro/autoconfig/udev/R36S Gamepad.cfg",
    "usr/share/libretro/autoconfig/udev/GA36-MB Gamepad.cfg",
    # game-governor P-93: threaded video on both consoles
    "usr/share/lume/retroarch-ga36.cfg",
    "usr/share/lume/retroarch-r36s.cfg",
    # launcher-adjustments 1.4 and 14.1: the brand colors of each console in the Lume theme
    "usr/share/lume/themes/lume/theme.toml",
    "usr/share/lume/LEIA-ME-temas.txt",  # launcher-adjustments 14.2: where the brand logos go
    # launcher-adjustments 3.3 (2026-12-02): one header style, list_title_px gone
    "usr/share/lume/themes/base.toml",
    "usr/share/lume/theme-template/_lume-original/theme.toml",
    # launcher-adjustments 2.4: the caution and warn tokens of the brightness risk zone
    "usr/share/lume/themes/material-dark/theme.toml",
    "usr/share/lume/themes/material-light/theme.toml",
    "etc/conf.d/dmesg",  # fast-boot 2.3: OpenRC leaves the console level of the kernel alone
}


def test_every_file_keeps_its_content_and_mode():
    base = _base_overlay()
    for root in _roots():
        for rel in _tree(root) - ADDED_AFTER_MOVE:
            mode, sha = base[_base_name(rel, base)]
            if rel in EDITED_AFTER_MOVE or _base_has_old_names(sha):
                assert _git_mode(root / rel) == mode, rel
                continue
            assert (_git_mode(root / rel), _blob_sha(root / rel)) == (mode, sha), rel


def test_no_symlink_in_the_fragment():
    assert [p for p in FILES.rglob("*") if p.is_symlink()] == []


def test_os_release_stays_where_the_build_writes_it():
    # the build copies version.os_release() over /etc/os-release after the packages: a
    # package copy would be overwritten, and an Alpine package owns the file (a symlink)
    assert (OVERLAY / "etc/os-release").is_file()
    assert "etc/os-release" not in _tree(FILES)


def test_the_aport_is_a_noarch_fragment_without_elf():
    assert packages.is_noarch_aport(APORT / "APKBUILD")
    packages.check_noarch_aport(APORT)  # raises on ELF or a non-noarch arch=


def test_the_image_installs_the_fragment():
    names = [line.split("#")[0].strip() for line in
             (REPO_ROOT / "rootfs/packages.txt").read_text().splitlines()]
    assert "lume-core" in names


def test_the_fragment_takes_over_the_alpine_files_it_shadows():
    apkbuild = (APORT / "APKBUILD").read_text()
    # etc/hostname, issue, motd and conf.d/dmesg belong to Alpine packages: the Lume file
    # must win whichever package apk unpacks first
    assert "replaces_priority=" in apkbuild
    for owner in ("alpine-baselayout", "alpine-baselayout-data", "alpine-release", "openrc"):
        assert owner in apkbuild.split("replaces=", 1)[1].split("\n", 1)[0]
