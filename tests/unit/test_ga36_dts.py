"""GA36-MB V1.2 DTS against appendix B of the design (task 9.3).

Reads the source (board/ga36/dts/) without compiling: dtc and dt-validate run in the build
(lume_tool.kernel.build_dtbs). The expected values are those of appendix B.
"""

import re

import pytest

from lume_tool.paths import REPO_ROOT

DTS_DIR = REPO_ROOT / "board/ga36/dts"
DTSI = (DTS_DIR / "sun8i-a33-ga36-mb-v1.2.dtsi").read_text()
VARIANTS = {
    "sun8i-a33-ga36-mb-v1.2-panel1.dts": "ga36mb,jd9366-panel1",
    "sun8i-a33-ga36-mb-v1.2-panel2.dts": "ga36mb,jd9366-panel2",
}
ALL_SOURCES = [DTSI] + [(DTS_DIR / n).read_text() for n in VARIANTS]

# Appendix B: button -> pin
GAMEPAD = {
    "dpad-up": "PE9", "dpad-down": "PE8", "dpad-left": "PE7", "dpad-right": "PE6",
    "btn-a": "PE13", "btn-b": "PE12", "btn-x": "PE11", "btn-y": "PE10",
    "btn-lb": "PE15", "btn-lt": "PE14", "btn-rb": "PE17", "btn-rt": "PE16",
    "btn-thumbl": "PB3", "btn-thumbr": "PB2",
    "btn-start": "PE4", "btn-select": "PE5", "btn-fn": "PE1",
}


def _code(text: str) -> str:
    """Strip comments (/* */ and //) to check only what dtc compiles."""
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def _pin(ctrl: str, bank: int, num: int) -> str:
    """<&pio 4 13 ...> -> PE13; <&r_pio 0 4 ...> -> PL4."""
    if ctrl == "r_pio":
        return f"P{chr(ord('L') + bank)}{num}"
    return f"P{chr(ord('A') + bank)}{num}"


def _gpio(prop: str) -> tuple[str, str]:
    m = re.search(rf"\b{re.escape(prop)}\s*=\s*<&(pio|r_pio) (\d+) (\d+) (GPIO_ACTIVE_\w+)>",
                  _code(DTSI))
    assert m, f"{prop} not found"
    return _pin(m.group(1), int(m.group(2)), int(m.group(3))), m.group(4)


def _node(label: str) -> str:
    m = re.search(rf"^&{re.escape(label)} \{{(.*?)^\}};", _code(DTSI), flags=re.S | re.M)
    assert m, f"&{label} not found"
    return m.group(1)


@pytest.mark.parametrize("button,pin", GAMEPAD.items())
def test_gamepad_pins_match_appendix_b(button, pin):
    assert _gpio(f"{button}-gpios") == (pin, "GPIO_ACTIVE_LOW")


def test_a_and_b_are_not_swapped():
    # goodluckOS has PE12/PE13 swapped; appendix B fixes it
    assert _gpio("btn-a-gpios")[0] == "PE13"
    assert _gpio("btn-b-gpios")[0] == "PE12"


def test_gamepad_on_uart1_as_mcu():
    uart1 = _node("uart1")
    assert "&uart1_pg_pins" in uart1
    assert re.search(r"\bmcu \{\s*compatible = \"ga36mb,ga36-gamepad\";", uart1)


def test_board_pins():
    assert _gpio("reset-gpios") == ("PH7", "GPIO_ACTIVE_LOW")       # panel
    assert _gpio("enable-gpios") == ("PH9", "GPIO_ACTIVE_HIGH")     # amplifier
    assert _gpio("usb0_id_det-gpios") == ("PH8", "GPIO_ACTIVE_HIGH")
    leds = re.findall(r"gpios = <&(pio|r_pio) (\d+) (\d+) GPIO_ACTIVE_HIGH>",
                      re.search(r"leds \{(.*?)\n\t\};", _code(DTSI), re.S).group(1))
    assert [_pin(c, int(b), int(n)) for c, b, n in leds] == ["PL4", "PG13"]  # blue, red
    assert '"PB0", "PB1"' in DTSI and 'function = "uart2"' in DTSI       # debug serial
    assert 'stdout-path = "serial1:115200n8"' in DTSI


def test_otg_role_by_the_id_pin_only():
    # usb-device-access D1: the AXP USB input is the DC port, so it must not be the VBUS of
    # the OTG PHY; without a VBUS source the PHY reports VBUS present (device by default)
    phy = _node("usbphy")
    assert "usb0_id_det-gpios" in phy
    assert "vbus_det" not in phy and "vbus_power-supply" not in phy
    assert 'dr_mode = "otg"' in _node("usb_otg")


def test_otg_host_role_powers_the_port():
    # usb-device-access D7: 5 V from the AXP DRIVEVBUS output while an OTG adapter is on
    assert "usb0_vbus-supply = <&reg_drivevbus>;" in _node("usbphy")
    assert 'status = "okay"' in _node("reg_drivevbus")
    # the AXP223 registers reg_drivevbus only with this property; without it the PHY
    # deferred its probe forever and no USB came up (GA36 boot 29, build 20261113-214629)
    pmic = re.search(r"axp22x: pmic@3a3 \{(.*?)\n\t\};", _code(DTSI), re.S).group(1)
    assert "x-powers,drive-vbus-en;" in pmic


def test_backlight_and_volume_keys():
    code = _code(DTSI)
    assert "pwms = <&pwm 0 50000 0>" in code                    # PWM0, 20 kHz
    assert "brightness-levels = <0 10 20 30 40 50 60 70 80 90 100>" in code
    assert "default-brightness-level = <7>" in code              # 70 (device-fixes 9.16)
    assert re.search(r"KEY_VOLUMEUP>;\s*channel = <0>;\s*voltage = <200000>", code)
    assert re.search(r"KEY_VOLUMEDOWN>;\s*channel = <0>;\s*voltage = <400000>", code)


def test_pmic_and_regulators():
    code = _code(DTSI)
    assert re.search(r'pmic@3a3 \{\s*compatible = "x-powers,axp223";\s*reg = <0x3a3>', code)
    assert "cpu-supply = <&reg_dcdc3>" in _node("cpu0")
    dcdc3 = _node("reg_dcdc3")
    assert "regulator-min-microvolt = <1040000>" in dcdc3
    # overclock-and-factory-settings 2.3: up to the factory 1.46 V of the 1344 MHz point
    assert "regulator-max-microvolt = <1460000>" in dcdc3
    dldo3 = _node("reg_dldo3")
    assert "regulator-min-microvolt = <3000000>" in dldo3
    assert "regulator-max-microvolt = <3000000>" in dldo3
    assert "regulator-boot-on" in _node("reg_dc1sw")
    assert "power-supply = <&reg_dc1sw>" in _node("dsi")
    assert "vcc-dsi-supply = <&reg_dldo3>" in _node("dsi")
    for reg in ("dcdc1", "dcdc2", "dcdc3", "dcdc5", "aldo1", "aldo2", "aldo3", "dc5ldo"):
        assert "regulator-always-on" in _node(f"reg_{reg}"), reg


def test_battery():
    code = _code(DTSI)
    assert "charge-full-design-microamp-hours = <3000000>" in code
    assert "factory-internal-resistance-micro-ohms = <119000>" in code
    assert "voltage-max-design-microvolt = <4200000>" in code
    assert "voltage-min-design-microvolt = <3300000>" in code


@pytest.mark.parametrize("name,compatible", VARIANTS.items())
def test_variants(name, compatible):
    src = (DTS_DIR / name).read_text()
    assert '#include "sun8i-a33-ga36-mb-v1.2.dtsi"' in src
    assert f'compatible = "{compatible}";' in src
    assert 'compatible = "ga36mb,ga36-mb-v1.2", "allwinner,sun8i-a33";' in src


@pytest.mark.parametrize("forbidden", [
    "opp-table-cpu", "operating-points", "thermal-zones", "trips",
    "cooling-maps", "polling-delay", "#cooling-cells", "&ths",
])
def test_mainline_thermal_untouched(forbidden):
    # Thermal zones, sensor (&ths), and the base opp-table-cpu declaration come from
    # sun8i-a33.dtsi unchanged
    for src in ALL_SOURCES:
        assert forbidden not in _code(src)


# D12 (task 12.1): the official 1.32 V points; overclock-and-factory-settings 2.3: the
# factory extremity_freq (FEX dvfs_table LV2), 1344 MHz at 1.46 V, for the overclock mode
CPU_OFFICIAL_UV = {1_104_000_000: 1_320_000, 1_200_000_000: 1_320_000}
CPU_OC_HZ, CPU_OC_UV = 1_344_000_000, 1_460_000
CPU_EXPECTED_UV = {**CPU_OFFICIAL_UV, CPU_OC_HZ: CPU_OC_UV}
CPU_EXTRA_OPPS = tuple(CPU_EXPECTED_UV)
CPU_MAX_HZ = CPU_OC_HZ
CPU_MAX_UV = CPU_OC_UV
CPU_NORMAL_MAX_HZ = 1_200_000_000   # the cap lume-power applies outside the overclock mode


def _cpu_opps() -> dict[int, list[int]]:
    table = _node("cpu0_opp_table")
    return {int(hz): [int(v) for v in uv.split()] for hz, uv in re.findall(
        r"opp-(\d+)\s*\{[^}]*?opp-microvolt = <([^>]+)>;[^}]*\}", table)}


def test_cpu_1344_mhz_is_the_factory_point_at_1v46():
    opps = _cpu_opps()
    assert opps[CPU_OC_HZ] == [CPU_OC_UV]
    # only the factory point may exceed 1200 MHz, and nothing above 1344 MHz
    assert [hz for hz in opps if hz > CPU_NORMAL_MAX_HZ] == [CPU_OC_HZ]
    assert max(opps) == CPU_OC_HZ
    # the official points keep their voltages
    assert {hz: uv for hz, uv in opps.items() if hz in CPU_OFFICIAL_UV} == {
        hz: [uv] for hz, uv in CPU_OFFICIAL_UV.items()}
    # AXP223 DCDC3: 600-1860 mV in 20 mV steps; 1.46 V is an exact step inside the range
    assert 600_000 <= CPU_OC_UV <= 1_860_000 and (CPU_OC_UV - 600_000) % 20_000 == 0
    # no turbo or suspend tricks around the new point
    assert "turbo-mode" not in _code(DTSI) and "opp-suspend" not in _code(DTSI)


def test_cpu_opps_only_add_the_official_and_factory_points():
    # D12 (task 12.1) and overclock-and-factory-settings 2.3: 1104 and 1200 MHz at 1.32 V and
    # 1344 MHz at 1.46 V are added in the common DTSI; no variant DTS or extra
    # &cpu0_opp_table block may alter OPPs
    for name in VARIANTS:
        assert "cpu0_opp_table" not in _code((DTS_DIR / name).read_text()), name
    assert len(re.findall(r"&cpu0_opp_table\b", _code(DTSI))) == 1

    table = _node("cpu0_opp_table")
    opp_pattern = re.compile(r"opp-(\d+)\s*\{\s*([^}]*)\}\s*;")
    opps = opp_pattern.findall(table)
    assert [int(hz) for hz, _ in opps] == list(CPU_EXTRA_OPPS)
    assert not opp_pattern.sub("", table).strip()

    all_opp_nodes = [
        int(hz) for src in ALL_SOURCES for hz in re.findall(r"\bopp-(\d+)\s*\{", _code(src))
    ]
    assert sorted(all_opp_nodes) == sorted([*CPU_EXTRA_OPPS,
                                            *(int(hz) for hz in (*GPU_OPPS, GPU_TOP))])

    dcdc3 = _node("reg_dcdc3")
    dcdc3_min = int(re.search(r"regulator-min-microvolt = <(\d+)>", dcdc3).group(1))
    dcdc3_max = int(re.search(r"regulator-max-microvolt = <(\d+)>", dcdc3).group(1))
    assert dcdc3_max == CPU_MAX_UV

    for hz_str, body in opps:
        hz = int(hz_str)
        assert hz <= CPU_MAX_HZ
        hz_match = re.search(r"opp-hz = /bits/ 64 <(\d+)>;", body)
        assert hz_match and int(hz_match.group(1)) == hz, (hz, body)
        assert "clock-latency-ns = <244144>;" in body
        uv_match = re.search(r"opp-microvolt = <([^>]+)>;", body)
        assert uv_match, f"opp-microvolt missing for {hz}"
        volts = [int(v) for v in uv_match.group(1).split()]
        assert len(volts) in (1, 3)
        assert all(dcdc3_min <= uv <= CPU_MAX_UV and uv <= dcdc3_max for uv in volts), (hz, volts)
        assert volts == [CPU_EXPECTED_UV[hz]], (hz, volts)
        assert len([ln for ln in body.strip().splitlines() if ln.strip()]) == 3


GPU_OPPS = ("144000000", "240000000", "384000000")   # sun8i-a33.dtsi, unchanged


def test_gpu_supply_is_vdd_sys():
    # task 9.10: the Mali sits on vdd-sys (dcdc2), 1.10 V as in the factory firmware
    assert _node("mali").strip() == "mali-supply = <&reg_dcdc2>;"
    assert 'regulator-name = "vdd-sys"' in _node("reg_dcdc2")


def test_dcdc2_voltage_cannot_change():
    # no voltage range on dcdc2: the GPU OPP requests can only confirm the current
    # voltage, so vdd-sys (the whole system domain) never moves with the GPU clock
    dcdc2 = _node("reg_dcdc2")
    assert "regulator-min-microvolt" not in dcdc2
    assert "regulator-max-microvolt" not in dcdc2


GPU_TOP = "408000000"  # lume-gpu 5.7: the factory firmware's mali_extreme_freq (gpu.md)


def test_gpu_opps_only_gain_the_same_voltage():
    table = _node("mali_opp_table")
    opps = re.findall(r"opp-(\d+) \{\s*([^}]*)\}", table)
    assert [hz for hz, _ in opps] == [*GPU_OPPS, GPU_TOP]    # only the factory's top point is new
    for hz, body in opps:
        lines = [ln.strip() for ln in body.strip().splitlines() if ln.strip()]
        assert "opp-microvolt = <1100000 1000000 1200000>;" in lines, hz
        if hz in GPU_OPPS:  # the upstream points keep their opp-hz from sun8i-a33.dtsi
            assert lines == ["opp-microvolt = <1100000 1000000 1200000>;"], hz
        else:  # the new point: the factory's 408 MHz at its 1.10 V, never above
            assert lines == [f"opp-hz = /bits/ 64 <{hz}>;",
                             "opp-microvolt = <1100000 1000000 1200000>;"], hz
            assert int(hz) % 24_000_000 == 0 and int(hz) <= 408_000_000  # pll-gpu = 24 MHz x N


WAKE_PROPS = ("wakeup-source", "enable-sdio-wakeup", "gpio-key,wakeup", "linux,wakeup")


def test_only_the_power_key_wakes():
    # device-fixes D11, task 8.1: the power key (axp221-pek, no DT node) is a wakeup source by
    # its driver and woke the GA36 10 of 10 times in the J1 without an overlay; nothing in the
    # tree may add another one (volume keys, gamepad, card, USB), and neither may the
    # experiment variants appended at the end of each DTS (6.3)
    sources = ALL_SOURCES + [p.read_text() for p in
                             (REPO_ROOT / "kernel/variants/ga36").glob("*/board.dtsi")]
    for src in sources:
        for prop in WAKE_PROPS:
            assert prop not in _code(src), prop
    # the drivers keep the switches lume-sleep turns off: no-wakeup flags would hide them
    conf = (REPO_ROOT / "aports/lume-power/files/usr/share/lume/sleep/ga36.conf").read_text()
    nowake = re.findall(r"^nowake (\S+)\s*(?:#.*)?$", conf, re.M)
    assert nowake == ["class/power_supply/axp20x-usb", "class/power_supply/axp20x-battery",
                      "bus/platform/devices/1f00000.rtc"]
    assert not any(re.search(r"pek|rsb|3a3", p) for p in nowake)


def test_memory_is_512mib_fallback():
    # Fallback like goodluckOS: the vendor U-Boot passes the real DRAM size by ATAG and the
    # kernel (ARM_ATAG_DTB_COMPAT) writes it over this; one node only, in the common dtsi
    nodes = [m for src in ALL_SOURCES for m in re.findall(r"memory@\w+ \{[^}]*\}", _code(src))]
    assert len(nodes) == 1
    assert 'device_type = "memory";' in nodes[0]
    assert "reg = <0x40000000 0x20000000>;" in nodes[0]
