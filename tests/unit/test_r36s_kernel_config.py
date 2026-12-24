"""R36S kernel config (task 4.1 of r36s-single-card): board/r36s/kernel.config and the
generated .config.

The final .config (out/r36s/kernel/config) only exists after `lume build console`;
without it the tests that depend on it are skipped.
"""

import re

import pytest

from lume_tool import bootarea, build
from lume_tool.kernel import KERNEL_TARGETS, OWN_DRIVER_FILES
from lume_tool.paths import REPO_ROOT, out_dir

BOARD = REPO_ROOT / "board/r36s"
FRAGMENT = (BOARD / "kernel.config").read_text()
BUILT = out_dir() / "r36s/kernel/config"


def _options(text: str) -> dict[str, str]:
    return dict(re.findall(r"^(CONFIG_\w+)=(.*)$", text, re.M))


def test_kernel_target_is_arm64():
    assert KERNEL_TARGETS["r36s"] == ("arm64", "aarch64-linux-gnu-", "defconfig", "Image")
    assert build.DTS_VENDOR["r36s"] == ("arm64", "rockchip")
    assert "panel-sitronix-st7703.c" in OWN_DRIVER_FILES
    assert "rk817_charger.c" in OWN_DRIVER_FILES  # patch 0037, charge cap and pause


@pytest.mark.parametrize("option", [
    # panel, GPU and fbcon (D7): the verbose boot shows on the panel early
    "CONFIG_DRM", "CONFIG_DRM_ROCKCHIP", "CONFIG_ROCKCHIP_VOP",
    "CONFIG_PHY_ROCKCHIP_INNO_DSIDPHY", "CONFIG_DRM_PANEL_SITRONIX_ST7703",
    "CONFIG_BACKLIGHT_PWM", "CONFIG_DRM_FBDEV_EMULATION", "CONFIG_FRAMEBUFFER_CONSOLE",
    "CONFIG_FB_DEVICE",  # /dev/fb0 for lume-splash (launcher-adjustments 11.2)
    "CONFIG_DRM_PANFROST",
    # PMIC RK817: charger, codec and the speaker amplifier
    "CONFIG_CHARGER_RK817", "CONFIG_SND", "CONFIG_SND_SOC_ROCKCHIP_I2S",
    "CONFIG_SND_SOC_RK817", "CONFIG_SND_SIMPLE_CARD", "CONFIG_SND_SOC_SIMPLE_AMPLIFIER",
    # gamepad: sticks on the SARADC behind a GPIO mux
    "CONFIG_ROCKCHIP_SARADC", "CONFIG_IIO_MUX", "CONFIG_MUX_GPIO", "CONFIG_JOYSTICK_ADC",
    "CONFIG_INPUT_JOYDEV", "CONFIG_INPUT_UINPUT",
    # boot (D6) and memory
    "CONFIG_MMC_DW_ROCKCHIP", "CONFIG_SQUASHFS_ZSTD", "CONFIG_OVERLAY_FS", "CONFIG_EXFAT_FS",
    "CONFIG_TMPFS_XATTR", "CONFIG_ZSMALLOC", "CONFIG_ZRAM", "CONFIG_ZRAM_BACKEND_LZ4",
    "CONFIG_ZRAM_DEF_COMP_LZ4",
    # DTB selection (boot-dtb-select D2/D7): kexec and the keys read in the initramfs
    "CONFIG_KEXEC", "CONFIG_INPUT_EVDEV", "CONFIG_KEYBOARD_GPIO",
    # watchdog through the kexec (boot-dtb-select D11)
    "CONFIG_WATCHDOG", "CONFIG_DW_WATCHDOG",
    # USB gadget on the OTG port (usb-device-access D1/D2): configfs with MTP and NCM on
    # the DWC2 in dual-role, with the role switch
    "CONFIG_USB_DWC2_DUAL_ROLE", "CONFIG_USB_ROLE_SWITCH", "CONFIG_USB_CONFIGFS",
    "CONFIG_USB_CONFIGFS_F_FS", "CONFIG_USB_CONFIGFS_NCM",
])
def test_fragment_builds_in(option):
    assert _options(FRAGMENT).get(option) == "y", option  # built in, not a module


def test_watchdog_is_not_fed_forever_and_its_node_is_on():
    # D11: a watchdog armed before the kexec must reset a second start that never opens it
    assert _options(FRAGMENT).get("CONFIG_WATCHDOG_OPEN_TIMEOUT") == "30"
    dts = (REPO_ROOT / "board/r36s/dts/rk3326-r36s-v5.dts").read_text()
    assert re.search(r'^&wdt \{\n\tstatus = "okay";\n\};', dts, re.M)


def test_fragment_has_the_host_role_and_the_usb_radios():
    # usb-device-access D8-D10 (P-38, P-15): the same block as the GA36
    from tests.unit.test_ga36_kernel_config import HOST_BUILTIN, HOST_MODULES

    opts = _options(FRAGMENT)
    for o in HOST_BUILTIN:
        assert opts.get(o) == "y", o
    for o in HOST_MODULES:
        assert opts.get(o) == "m", o


def test_kernel_cmdline_and_boot_options():
    tty, baud = (BOARD / "serial").read_text().split()
    assert (tty, baud) == ("ttyS2", "1500000")  # the speed of the factory bootloader
    cmdline = re.search(r'^CONFIG_CMDLINE="(.*)"$', FRAGMENT, re.M).group(1)
    assert f"root=PARTUUID={bootarea.DISK_ID}-01" in cmdline and "rootwait" in cmdline
    # the debug serial only (launcher-adjustments 11.2): the boot splash owns the panel
    assert f"console={tty},{baud}" in cmdline.split()
    assert not re.search(r"console=tty\d", cmdline)
    # fast-boot D4: warnings (4) and errors on the serial, notices (5) only in the log
    assert "loglevel=5" in cmdline.split() and "quiet" not in cmdline
    # 16.8 (the user, 2026-12-14): the small VGA 8x16 of before, not the 12x22 of 11.2
    assert "fbcon=font:VGA8x16" in cmdline.split() and "vt.global_cursor_default=0" in cmdline.split()
    for opt in ("CONFIG_FONTS", "CONFIG_FONT_SUN12x22", "CONFIG_FONT_8x16"):
        assert _options(FRAGMENT).get(opt) == "y", opt
    # the same command line on both consoles but for the serial
    ga36 = re.search(r'^CONFIG_CMDLINE="(.*)"$', (REPO_ROOT / "board/ga36/kernel.config").read_text(), re.M).group(1)
    assert [o for o in cmdline.split() if not o.startswith("console=")] == \
        [o for o in ga36.split() if not o.startswith("console=")]
    # the initramfs log (lume-bootsel) is not rate limited
    assert "printk.devkmsg=on" in cmdline.split()
    opts = _options(FRAGMENT)
    assert opts["CONFIG_CMDLINE_FORCE"] == "y"
    assert opts["CONFIG_INITRAMFS_SOURCE"] == '"/initramfs/initramfs.cpio"'
    assert opts["CONFIG_LOCALVERSION"] == '"-lume"'


def test_fragment_keeps_mainline_cpufreq_and_thermal():
    assert not re.search(r"CPU_FREQ_DEFAULT_GOV|CPU_FREQ_GOV_|THERMAL_DEFAULT_GOV", FRAGMENT)


def test_suspension_keeps_the_defconfig():
    # device-fixes D11, task 8.1: s2idle and mem come from the arm64 defconfig (SUSPEND,
    # PM_SLEEP, PSCI); the power key driver (INPUT_RK805_PWRKEY, a module there, loaded by
    # udev) and the RK817 RTC and charger stay on. Whether mem works is the R36S J1 (2.3):
    # until then the fragment adds nothing for it and autosleep stays off.
    from tests.unit.test_ga36_kernel_config import SLEEP_OPTIONS

    off = set(re.findall(r"^# (CONFIG_\w+) is not set$", FRAGMENT, re.M))
    for opt in SLEEP_OPTIONS + ("CONFIG_INPUT_RK805_PWRKEY", "CONFIG_ARM_PSCI_CPUIDLE"):
        assert opt not in off and opt not in _options(FRAGMENT), opt
    for opt in ("CONFIG_CHARGER_RK817", "CONFIG_RTC_DRV_RK808"):
        assert _options(FRAGMENT).get(opt) == "y", opt
    assert not re.search(r"PM_AUTOSLEEP|PM_WAKELOCKS|SUSPEND_SKIP_SYNC|MEM_SLEEP", FRAGMENT)


def test_rk817_charge_controls_for_lume_power():
    # battery-tracking D7, patch 0037: lume-power writes constant_charge_voltage_max on
    # rk817-battery, never above the device tree's value. No charge pause: clearing bit 7 of
    # PMIC_CHRG_OUT (the BSP's CHRG_EN) powered the R36S off on the charger (6.1, 2026-12-14),
    # so the driver only ever SETS that bit (at probe) and has no charge_behaviour
    from lume_tool import kpatch

    added = "\n".join(kpatch.added_lines(kpatch.find("0037-"),
                                         "drivers/power/supply/rk817_charger.c"))
    assert "#define RK817_CHRG_OUT_EN\t\tBIT(7)" in added
    assert not re.search(r"RK817_CHRG_EN\s*[,)|;]", added)  # only named in a comment
    assert "case POWER_SUPPLY_PROP_CONSTANT_CHARGE_VOLTAGE_MAX:" in added
    assert "CHARGE_BEHAVIOUR" not in added and "charge_inhibit" not in added
    # bit 7 is only ever set: its one write sets it, and the voltage writes leave it alone
    assert added.count("RK817_CHRG_OUT_EN, RK817_CHRG_OUT_EN") == 1  # set once, at probe
    assert "? 0 : RK817_CHRG_OUT_EN" not in added and "| RK817_CHRG_OUT_EN" not in added
    assert "RK817_CHRG_VOL_SEL, vol_reg << 4" in added
    # never above the device tree's value
    assert "val->intval > charger->dt_max_chg_volt_uv" in added
    power = (REPO_ROOT / "aports/lume-power/files/usr/bin/lume-power").read_text()
    # the rk817 branch of pw_chg_init sets the cap file and no pause control
    branch = power.split("rk817-battery)", 1)[1].split(";;", 1)[0]
    assert "PW_CV_F=$PW_BAT/constant_charge_voltage_max PW_INH_F=" in branch
    assert "PW_INH_F=$" not in branch and "PW_INH_ON" not in branch
    assert "PW_CV_CAP=4100000" in power and "PW_CV_FULL=4200000" in power


@pytest.mark.skipif(not BUILT.exists(), reason="R36S kernel not built yet")
def test_built_config():
    opts = _options(BUILT.read_text())
    for want, value in _options(FRAGMENT).items():
        assert opts.get(want) == value, want
    for off in re.findall(r"^# (CONFIG_\w+) is not set$", FRAGMENT, re.M):
        assert off not in opts, off               # CONFIG_LOGO: no Tux on the boot screen
    # the network driver of another console on the cable, from the arm64 defconfig (lume-link 1.2)
    from tests.unit.test_ga36_kernel_config import LINK_MODULES
    for o in LINK_MODULES:
        assert opts.get(o) == "m", o
    kdir = BUILT.parent
    assert (kdir / "Image").stat().st_size > 1_000_000
    assert "warning:" not in (kdir / "build-warnings.log").read_text()
