"""Tests for the power profile validator (openspec game-governor, node 1.1).

The library is POSIX shell, so every test runs it with `sh` against a fake sysfs tree.
"""

import subprocess
from pathlib import Path

from lume_tool.paths import REPO_ROOT

LIB = REPO_ROOT / "aports/lume-power/files/usr/libexec/lume/power-profiles.sh"

GA36_FREQS = "120000 240000 408000 600000 816000 1008000"


def make_sysfs(root: Path, freqs=GA36_FREQS, governors="performance schedutil ondemand", cores=4,
               gpu="144000000 288000000 432000000") -> Path:
    cpufreq = root / "devices/system/cpu/cpu0/cpufreq"
    cpufreq.mkdir(parents=True)
    (cpufreq / "scaling_available_frequencies").write_text(freqs + "\n")
    (cpufreq / "scaling_available_governors").write_text(governors + "\n")
    for n in range(1, cores):
        (root / f"devices/system/cpu/cpu{n}").mkdir(parents=True)
    # files that are not cores must not be counted
    (root / "devices/system/cpu/cpufreq").mkdir(exist_ok=True)
    (root / "devices/system/cpu/online").write_text("0-3\n")
    if gpu:
        gd = root / "class/devfreq/1c40000.gpu"
        gd.mkdir(parents=True)
        (gd / "available_frequencies").write_text(gpu + "\n")
    return root


def run(sysfs: Path, call: str):
    script = f'PP_SYS="{sysfs}"; . "{LIB}"; {call}'
    p = subprocess.run(["sh", "-c", script], capture_output=True, text=True)
    return p.returncode, p.stdout, p.stderr


def write(path: Path, text: str) -> Path:
    path.write_text(text)
    return path


VALID = """\
# a comment
profile boot    governor=performance
profile menu    governor=schedutil min=120000 max=816000 cores=2 gpu_max=144000000   # trailing
profile idle    governor=schedutil min=120000 max=408000 cores=1
profile light   governor=schedutil min=600000 max=1008000 cores=2
profile heavy   governor=performance cores=4
profile game    governor=schedutil cores=4
profile ond     governor=ondemand min=816000 max=1008000 cores=4 up_threshold=30 sampling_down_factor=10 controller=load
limit game_min=600000
class nes light
class psx heavy
core snes9x2005_plus ond
battery warn=5 critical=3
"""


def lines(out: str):
    return out.splitlines()


def test_valid_file_is_accepted_and_floor_added_to_game_profiles(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID)
    rc, out, err = run(sys, f'pp_load "{img}"')
    assert rc == 0, err
    got = lines(out)
    assert "profile image boot governor=performance" in got
    # not a game profile: no floor added
    assert "profile image menu governor=schedutil min=120000 max=816000 cores=2 gpu_max=144000000" in got
    # game profiles without min get the floor
    assert "profile image heavy governor=performance cores=4 min=600000" in got
    assert "profile image game governor=schedutil cores=4 min=600000" in got
    # explicit min above the floor stays
    assert "profile image ond governor=ondemand min=816000 max=1008000 cores=4 up_threshold=30 sampling_down_factor=10 controller=load" in got
    assert "limit image game_min=600000" in got
    assert "class image nes light" in got
    assert "core image snes9x2005_plus ond" in got
    assert "battery image warn=5 critical=3" in got
    assert not any(line.startswith("refused") for line in got)
    assert err == ""


def test_clock_outside_the_table_refuses_the_profile(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", "profile light governor=schedutil min=600000 max=1000000\nprofile boot governor=performance\n")
    rc, out, err = run(sys, f'pp_load "{img}"')
    assert rc == 1
    assert "refused image profile light max=1000000 not in the clock table" in out
    assert not any(line.startswith("profile image light") for line in lines(out))
    assert "profile image boot governor=performance" in lines(out)  # the rest still loads
    assert "rejected profile light" in err


def test_governor_not_available_and_cores_range(tmp_path):
    sys = make_sysfs(tmp_path / "sys", governors="performance schedutil")
    img = write(tmp_path / "x.conf", "profile a governor=ondemand\nprofile b cores=5\nprofile c cores=0\nprofile d gpu_max=1\nprofile e bogus=1\nprofile f cores=4\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 1
    got = lines(out)
    assert "refused image profile a governor ondemand not available" in got
    assert "refused image profile b cores=5 out of range 1..4" in got
    assert "refused image profile c cores=0 out of range 1..4" in got
    assert "refused image profile d gpu_max=1 not in the devfreq table" in got
    assert "refused image profile e unknown key bogus" in got
    assert "profile image f cores=4" in got


def test_unknown_line_is_reported_and_skipped(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf", "turbo on\nprofile boot governor=performance\n")
    rc, out, err = run(sys, f'pp_load "{img}"')
    assert rc == 1
    assert "refused image turbo - unknown line turbo" in lines(out)
    assert "profile image boot governor=performance" in lines(out)
    assert "FAIL" in err


def test_card_overrides_lines_and_a_refused_card_line_keeps_the_image(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID)
    card = write(
        tmp_path / "power.conf",
        "profile light governor=ondemand min=816000 max=1008000 cores=3\n"  # valid override
        "profile heavy governor=performance min=240000\n"  # below the floor: refused
        "class nes game\n"
        "idle after=300\n"
        "enabled 0\n",
    )
    rc, out, err = run(sys, f'pp_load "{img}" "{card}"')
    assert rc == 1
    got = lines(out)
    assert "profile card light governor=ondemand min=816000 max=1008000 cores=3" in got
    assert not any(line.startswith("profile image light") for line in got)
    assert "refused card profile heavy min 240000 below game floor 600000" in got
    assert "profile image heavy governor=performance cores=4 min=600000" in got  # image stands
    assert "class card nes game" in got
    assert not any(line.startswith("class image nes") for line in got)
    assert "class image psx heavy" in got
    assert "idle card after=300" in got
    assert "enabled card 0" in got


def test_missing_card_file_is_not_an_error(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID)
    rc, _, _ = run(sys, f'pp_load "{img}" "{tmp_path}/none.conf"')
    assert rc == 0


def test_game_profile_min_below_floor_is_refused_and_class_falls_back(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", "limit game_min=600000\nprofile low governor=schedutil min=240000\nclass nes low\nprofile menu min=120000\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 1
    got = lines(out)
    assert "refused image profile low min 240000 below game floor 600000" in got
    assert "refused image class nes profile low is refused or unknown" in got
    assert "profile image menu min=120000" in got  # menu is not a game profile
    # max below the floor is refused too
    img2 = write(tmp_path / "b.conf", "limit game_min=600000\nprofile game max=408000\n")
    _, out2, _ = run(sys, f'pp_load "{img2}"')
    assert "refused image profile game max 408000 below game floor 600000" in lines(out2)


def test_limit_in_the_card_file_is_ignored(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", "limit game_min=600000\nprofile game governor=schedutil\n")
    card = write(tmp_path / "power.conf", "limit game_min=120000\n")
    rc, out, err = run(sys, f'pp_load "{img}" "{card}"')
    assert rc == 1
    got = lines(out)
    assert "refused card limit - limit is only accepted in the image file" in got
    assert "limit image game_min=600000" in got
    assert "profile image game governor=schedutil min=600000" in got
    assert "FAIL" in err
    rc, floor, _ = run(sys, f'pp_floor "{img}"')
    assert floor.strip() == "600000"


def test_game_min_not_an_opp_refuses_the_file_and_falls_back_to_the_largest_opp(tmp_path):
    sys = make_sysfs(tmp_path / "sys", freqs="120000 240000 408000 504000 648000 1008000")
    img = write(tmp_path / "ga36.conf", "limit game_min=600000\nprofile boot governor=performance\n")
    rc, out, err = run(sys, f'pp_load "{img}"')
    assert rc == 2
    assert lines(out) == ["refused image limit game_min game_min 600000 is not an OPP"]
    assert "whole file refused" in err
    _, floor, _ = run(sys, f'pp_floor "{img}"')
    assert floor.strip() == "504000"  # largest OPP <= 600000


def test_no_limit_means_no_floor(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "r36s.conf", "profile game governor=schedutil\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 0
    assert lines(out) == ["profile image game governor=schedutil"]
    _, floor, _ = run(sys, f'pp_floor "{img}"')
    assert floor.strip() == ""


def test_floor_from_cpuinfo_range_when_there_is_no_table(tmp_path):
    sys = tmp_path / "sys"
    cf = sys / "devices/system/cpu/cpu0/cpufreq"
    cf.mkdir(parents=True)
    (cf / "cpuinfo_min_freq").write_text("120000\n")
    (cf / "cpuinfo_max_freq").write_text("1008000\n")
    (cf / "scaling_available_governors").write_text("schedutil\n")
    img = write(tmp_path / "x.conf", "limit game_min=600000\nprofile game governor=schedutil\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 0
    assert "profile image game governor=schedutil min=600000" in lines(out)


def test_unreadable_image_file(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    rc, out, _ = run(sys, f'pp_load "{tmp_path}/missing.conf"')
    assert rc == 2
    assert out.strip() == "refused image file - unreadable"


def test_enabled_and_idle_values_are_checked(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    card = write(tmp_path / "power.conf", "enabled 2\nidle after=abc\nbattery warn=3 critical=5\n")
    img = write(tmp_path / "x.conf", "profile boot governor=performance\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{card}"')
    assert rc == 1
    got = lines(out)
    assert "refused card enabled - enabled needs 0 or 1" in got
    assert "refused card idle - idle needs after=<seconds>" in got
    assert any(x.startswith("refused card battery -") for x in got)


def test_battery_critical_mv_is_optional_and_checked(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf", "profile boot governor=performance\n"
                "battery warn=10 critical=5 critical_mv=3450\n")
    for card, ok in (("battery warn=10 critical=5\n", True),
                     ("battery warn=10 critical=5 critical_mv=0\n", True),
                     ("battery warn=10 critical=5 critical_mv=3000\n", True),
                     ("battery warn=10 critical=5 critical_mv=4000\n", True),
                     ("battery warn=10 critical=5 critical_mv=2999\n", False),
                     ("battery warn=10 critical=5 critical_mv=4001\n", False),
                     ("battery warn=10 critical=5 critical_mv=3.4\n", False),
                     ("battery warn=10 critical=5 critical_mv=\n", False),
                     ("battery warn=10 critical=5 critical_v=3450\n", False),
                     ("battery warn=10 critical=5 ir_mohm=0\n", True),
                     ("battery warn=10 critical=5 critical_mv=3450 ir_mohm=110\n", True),
                     ("battery warn=10 critical=5 ir_mohm=500\n", True),
                     ("battery warn=10 critical=5 ir_mohm=501\n", False),
                     ("battery warn=10 critical=5 ir_mohm=-5\n", False),
                     ("battery warn=10 critical=5 ir_mohm=0110\n", False),
                     ("battery warn=10 critical=5 ir_mohm=\n", False)):
        c = write(tmp_path / "power.conf", card)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        got = lines(out)
        if ok:
            assert rc == 0 and f"battery card {card.split(' ', 1)[1].strip()}" in got, (card, got)
        else:
            assert rc == 1, card
            assert ("refused card battery - battery needs warn=<0..100> critical=<=warn> "
                    "[critical_mv=<0|3000..4000>] [ir_mohm=<0..500>] [shutdown=on|off]") in got, (card, got)
            # the image line stays in force
            assert "battery image warn=10 critical=5 critical_mv=3450" in got, (card, got)


def test_overclock_on_off_is_checked(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf", "profile boot governor=performance\noverclock off\n")
    for card, ok in (("overclock on\n", True),
                     ("overclock off\n", True),
                     ("overclock on # fast\n", True),
                     ("overclock\n", False),
                     ("overclock yes\n", False),
                     ("overclock ON\n", False),
                     ("overclock 1\n", False),
                     ("overclock on off\n", False),
                     ("overclock mode=on\n", False)):
        c = write(tmp_path / "power.conf", card)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        got = lines(out)
        if ok:
            assert rc == 0 and f"overclock card {card.split()[1]}" in got, (card, got)
        else:
            assert rc == 1, card
            assert "refused card overclock - overclock needs on|off" in got, (card, got)
            # the image line stays in force
            assert "overclock image off" in got, (card, got)
    # the image file is validated the same way
    bad = write(tmp_path / "bad.conf", "profile boot governor=performance\noverclock maybe\n")
    rc, out, _ = run(sys, f'pp_load "{bad}"')
    assert rc == 1 and "refused image overclock - overclock needs on|off" in lines(out)


GK1 = "0123456789abcdef"
GK2 = "fedcba9876543210"


def test_overclock_game_key_and_value_are_checked(tmp_path):
    """overclock-and-factory-settings 6.2: `overclock_game <key> on|off`."""
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf", "profile boot governor=performance\n")
    for card, ok in ((f"overclock_game {GK1} on\n", True),
                     (f"overclock_game {GK1} off\n", True),
                     (f"overclock_game {GK1} on # fast\n", True)):
        c = write(tmp_path / "power.conf", card)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        assert rc == 0 and f"overclock_game card {GK1} {card.split()[2]}" in lines(out), (card, lines(out))
    for card, why in ((f"overclock_game {GK1} yes\n", "overclock_game needs <key> on|off"),
                      (f"overclock_game {GK1} ON\n", "overclock_game needs <key> on|off"),
                      (f"overclock_game {GK1}\n", "overclock_game needs <key> on|off"),
                      (f"overclock_game {GK1} on off\n", "overclock_game needs <key> on|off"),
                      ("overclock_game\n", "overclock_game needs <key> on|off"),
                      ("overclock_game on\n", "overclock_game needs <key> on|off"),
                      ("overclock_game 0123456789ABCDEF on\n", "overclock_game key 0123456789ABCDEF is not 16 hex digits"),
                      ("overclock_game 0123456789abcde on\n", "overclock_game key 0123456789abcde is not 16 hex digits"),
                      (f"overclock_game {GK1}0 on\n", f"overclock_game key {GK1}0 is not 16 hex digits"),
                      ("overclock_game my-game on\n", "overclock_game key my-game is not 16 hex digits")):
        c = write(tmp_path / "power.conf", card)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        got = lines(out)
        assert rc == 1, card
        assert any(l.startswith("refused card overclock_game ") and l.endswith(why) for l in got), (card, got)
        assert not any(l.startswith("overclock_game ") for l in got), (card, got)
    # the image file is validated the same way
    bad = write(tmp_path / "bad.conf", f"profile boot governor=performance\noverclock_game {GK1} maybe\n")
    rc, out, _ = run(sys, f'pp_load "{bad}"')
    assert rc == 1 and f"refused image overclock_game {GK1} overclock_game needs <key> on|off" in lines(out)


def test_overclock_game_is_per_key_and_the_card_wins(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf",
                f"profile boot governor=performance\noverclock off\noverclock_game {GK1} off\noverclock_game {GK2} on\n")
    card = write(tmp_path / "power.conf", f"overclock_game {GK1} on\noverclock_game {GK1} off\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{card}"')
    got = lines(out)
    assert rc == 0, got
    # card over image for the same key; the first line of a key wins inside a file; other keys stay
    assert f"overclock_game card {GK1} on" in got
    assert f"overclock_game card {GK1} off" not in got
    assert f"overclock_game image {GK1} off" not in got
    assert f"overclock_game image {GK2} on" in got
    # the global line is not touched by the game lines
    assert "overclock image off" in got
    # a refused card line leaves the image line of the same game in force
    bad = write(tmp_path / "bad.conf", f"overclock_game {GK1} maybe\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{bad}"')
    got = lines(out)
    assert rc == 1 and f"overclock_game image {GK1} off" in got, got


def test_overclock_system_lines_are_checked_and_the_card_wins(tmp_path):
    """overclock-and-factory-settings 9.1 (D10): `overclock_system <system> on|off`."""
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf", "profile boot governor=performance\noverclock off\n"
                                     "overclock_system psp on\noverclock_system n64 on\n")
    card = write(tmp_path / "power.conf", "overclock_system psp off\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{card}"')
    got = lines(out)
    assert rc == 0, got
    assert "overclock_system card psp off" in got and "overclock_system image psp on" not in got
    assert "overclock_system image n64 on" in got and "overclock image off" in got
    for bad, why in (("overclock_system psp\n", "overclock_system needs <system> on|off"),
                     ("overclock_system psp ON\n", "overclock_system needs <system> on|off"),
                     ("overclock_system a=b on\n", "overclock_system a=b is not a system name")):
        c = write(tmp_path / "bad.conf", bad)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        got = lines(out)
        assert rc == 1 and any(l.startswith("refused card overclock_system ") and l.endswith(why) for l in got), got
        assert "overclock_system image psp on" in got    # the image's line stays in force
    # both consoles: on for the N64 (the user, 2026-12-19); the R36S for the PSP and the Saturn too
    # (2026-12-28), the GA36 without the PSP (2026-12-29), and nothing else
    for console, psp, saturn in (("ga36", "off", []),
                                 ("r36s", "on", ["overclock_system image saturn on"])):
        conf = REPO_ROOT / "aports/lume-power/files/usr/share/lume/power" / f"{console}.conf"
        rc, out, _ = run(sys, f'pp_state {console} "{conf}"')
        got = [l for l in lines(out) if l.startswith("overclock")]
        assert sorted(got) == ["overclock image off", "overclock_system image n64 on",
                               f"overclock_system image psp {psp}", *saturn], (console, got)


def test_overclock_in_the_state_defaults_to_off(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID)
    rc, out, _ = run(sys, f'pp_state ga36 "{img}"')
    assert rc == 0 and "overclock default off" in lines(out)
    card = write(tmp_path / "power.conf", "overclock on\n")
    rc, out, _ = run(sys, f'pp_state ga36 "{img}" "{card}"')
    got = lines(out)
    assert "overclock card on" in got and "overclock default off" not in got


def test_performance_lines_are_checked(tmp_path):
    """overclock-and-factory-settings 8.2 (D9): `performance on|off`, `performance_system
    <system> on|off` and `performance_game <key> on|off`."""
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf", "profile boot governor=performance\nperformance off\n")
    for card, rec in (("performance on\n", "performance card on"),
                      ("performance off # cool\n", "performance card off"),
                      ("performance_system psp on\n", "performance_system card psp on"),
                      ("performance_system n64 off\n", "performance_system card n64 off"),
                      (f"performance_game {GK1} on\n", f"performance_game card {GK1} on"),
                      (f"performance_game {GK1} off\n", f"performance_game card {GK1} off")):
        c = write(tmp_path / "power.conf", card)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        assert rc == 0 and rec in lines(out), (card, lines(out))
    for card, kind, why in (("performance\n", "performance", "performance needs on|off"),
                            ("performance yes\n", "performance", "performance needs on|off"),
                            ("performance ON\n", "performance", "performance needs on|off"),
                            ("performance on off\n", "performance", "performance needs on|off"),
                            ("performance_system psp\n", "performance_system", "performance_system needs <system> on|off"),
                            ("performance_system psp ON\n", "performance_system", "performance_system needs <system> on|off"),
                            ("performance_system on\n", "performance_system", "performance_system needs <system> on|off"),
                            ("performance_system a=b on\n", "performance_system", "performance_system a=b is not a system name"),
                            (f"performance_game {GK1}\n", "performance_game", "performance_game needs <key> on|off"),
                            (f"performance_game {GK1} yes\n", "performance_game", "performance_game needs <key> on|off"),
                            ("performance_game my-game on\n", "performance_game", "performance_game key my-game is not 16 hex digits"),
                            ("performance_game 0123456789ABCDEF on\n", "performance_game", "performance_game key 0123456789ABCDEF is not 16 hex digits")):
        c = write(tmp_path / "power.conf", card)
        rc, out, _ = run(sys, f'pp_load "{img}" "{c}"')
        got = lines(out)
        assert rc == 1, card
        assert any(l.startswith(f"refused card {kind} ") and l.endswith(why) for l in got), (card, got)
        assert not any(l.startswith(f"{kind} card ") for l in got), (card, got)
        # the image's global line stays in force
        assert "performance image off" in got, (card, got)
    # the image file is validated the same way
    bad = write(tmp_path / "bad.conf", "profile boot governor=performance\nperformance maybe\n")
    rc, out, _ = run(sys, f'pp_load "{bad}"')
    assert rc == 1 and "refused image performance - performance needs on|off" in lines(out)


def test_performance_lines_are_per_item_and_the_card_wins(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf",
                "profile boot governor=performance\nperformance off\nperformance_system psp off\n"
                f"performance_system n64 on\nperformance_game {GK1} off\n")
    card = write(tmp_path / "power.conf",
                 f"performance on\nperformance_system psp on\nperformance_system psp off\nperformance_game {GK1} on\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{card}"')
    got = lines(out)
    assert rc == 0, got
    # card over image per item; the first line of an item wins inside a file; other items stay
    assert "performance card on" in got and "performance image off" not in got
    assert "performance_system card psp on" in got
    assert "performance_system card psp off" not in got and "performance_system image psp off" not in got
    assert "performance_system image n64 on" in got
    assert f"performance_game card {GK1} on" in got and f"performance_game image {GK1} off" not in got
    # a refused card line leaves the image line of the same item in force
    bad = write(tmp_path / "bad.conf", "performance_system psp maybe\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{bad}"')
    assert rc == 1 and "performance_system image psp off" in lines(out)


def test_performance_in_the_state_defaults_to_off(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID)
    rc, out, _ = run(sys, f'pp_state ga36 "{img}"')
    assert rc == 0 and "performance default off" in lines(out)
    card = write(tmp_path / "power.conf", "performance on\nperformance_system psp off\n")
    rc, out, _ = run(sys, f'pp_state ga36 "{img}" "{card}"')
    got = lines(out)
    assert "performance card on" in got and "performance default off" not in got
    assert "performance_system card psp off" in got
    # the image files of both consoles bring `performance off`
    for console in ("ga36", "r36s"):
        conf = REPO_ROOT / "aports/lume-power/files/usr/share/lume/power" / f"{console}.conf"
        rc, out, _ = run(sys, f'pp_state {console} "{conf}"')
        assert "performance image off" in lines(out), console


def test_overclock_ceilings_are_points_of_the_table(tmp_path):
    """overclock-and-factory-settings 2.4: max_oc and gpu_max_oc, checked like max and gpu_max."""
    sys = make_sysfs(tmp_path / "sys", freqs=GA36_FREQS + " 1200000 1344000",
                     gpu="144000000 288000000 432000000 520000000")
    img = write(tmp_path / "x.conf",
                "limit game_min=600000\n"
                "profile game controller=auto max_oc=1344000\n"
                "profile heavy min=1008000 gpu_max_oc=520000000\n"
                "profile a max_oc=1300000\n"
                "profile b gpu_max_oc=500000000\n"
                "profile c max_oc=fast\n"
                "profile d min=1200000 max_oc=1008000\n"
                "profile e gpu_min=432000000 gpu_max_oc=288000000\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 1
    got = lines(out)
    assert "profile image game controller=auto max_oc=1344000 min=600000" in got
    assert "profile image heavy min=1008000 gpu_max_oc=520000000" in got
    assert "refused image profile a max_oc=1300000 not in the clock table" in got
    assert "refused image profile b gpu_max_oc=500000000 not in the devfreq table" in got
    assert "refused image profile c max_oc=fast is not a number" in got
    assert "refused image profile d min 1200000 above max_oc 1008000" in got
    assert "refused image profile e gpu_min 432000000 above gpu_max_oc 288000000" in got


def test_overclock_points_per_console(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    for console, want in (("ga36", "1344000|"), ("r36s", "|520000000"), ("vm", "|")):
        rc, out, _ = run(sys, f'pp_oc_points {console}; echo "$_PP_OC_CPU|$_PP_OC_GPU"')
        assert rc == 0 and out.strip() == want, console


def test_gpu_min_and_controller_auto(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "x.conf",
                "profile a controller=auto gpu_min=144000000 gpu_max=432000000\n"
                "profile b gpu_min=1\n"
                "profile c gpu_min=432000000 gpu_max=144000000\n"
                "profile d controller=turbo\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 1
    got = lines(out)
    assert "profile image a controller=auto gpu_min=144000000 gpu_max=432000000" in got
    assert "refused image profile b gpu_min=1 not in the devfreq table" in got
    assert "refused image profile c gpu_min 432000000 above gpu_max 144000000" in got
    assert "refused image profile d controller=turbo unknown" in got


def test_scheduling_keys_are_optional_and_checked(tmp_path):
    """lume-gpu D11 item 5: game_cpus, uclamp_*, irq, background, background_cpus."""
    sys = make_sysfs(tmp_path / "sys")
    ok = ("game_cpus=3 uclamp_min=256 uclamp_max=1024 irq=mmc0@0-2 irq=1c40000.gpu@0,1 "
          "background=logd,udevd background_cpus=0-2")
    img = write(tmp_path / "x.conf",
                f"profile ok {ok}\n"
                "profile list game_cpus=0,2-3\n"
                "profile b1 game_cpus=4\n"
                "profile b2 game_cpus=2-1\n"
                "profile b3 game_cpus=01\n"
                "profile b4 game_cpus=a\n"
                "profile b5 uclamp_min=1025\n"
                "profile b6 uclamp_min=600 uclamp_max=500\n"
                "profile rt rt_min=0\n"
                "profile rt1 rt_min=1025\n"
                "profile rt2 rt_min=\n"
                "profile b7 irq=mmc0\n"
                "profile b8 irq=mmc0@9\n"
                "profile b9 background=logd\n"
                "profile b10 background_cpus=0\n"
                "profile b11 background=,logd background_cpus=0\n"
                "profile b12 cores=2 game_cpus=3\n"
                "profile b13 cores=2 irq=mmc0@0-2\n"
                "profile c2 cores=2 game_cpus=1 irq=mmc0@0 background=logd background_cpus=0\n")
    rc, out, _ = run(sys, f'pp_load "{img}"')
    assert rc == 1
    got = lines(out)
    assert f"profile image ok {ok}" in got
    assert "profile image list game_cpus=0,2-3" in got
    assert "profile image c2 cores=2 game_cpus=1 irq=mmc0@0 background=logd background_cpus=0" in got
    assert "refused image profile b1 game_cpus=4 is not a list of CPUs 0..3" in got
    assert "refused image profile b2 game_cpus=2-1 is not a list of CPUs 0..3" in got
    assert "refused image profile b3 game_cpus=01 is not a list of CPUs 0..3" in got
    assert "refused image profile b4 game_cpus=a is not a list of CPUs 0..3" in got
    assert "refused image profile b5 uclamp_min=1025 out of range 0..1024" in got
    assert "refused image profile b6 uclamp_min 600 above uclamp_max 500" in got
    assert "profile image rt rt_min=0" in got
    assert "refused image profile rt1 rt_min=1025 out of range 0..1024" in got
    assert "refused image profile rt2 rt_min= out of range 0..1024" in got
    assert "refused image profile b7 irq=mmc0 needs <name>@<cpus>" in got
    assert "refused image profile b8 irq=mmc0@9 is not a list of CPUs 0..3" in got
    assert "refused image profile b9 background and background_cpus go together" in got
    assert "refused image profile b10 background and background_cpus go together" in got
    assert "refused image profile b11 background=,logd needs <comm>[,<comm>...]" in got
    assert "refused image profile b12 game_cpus=3 uses a CPU above cores=2" in got
    assert "refused image profile b13 irq=mmc0@0-2 uses a CPU above cores=2" in got
    assert sum(line.startswith("refused") for line in got) == 15


def test_cpu_list_to_affinity_mask(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    for cpus, mask in (("0", "1"), ("3", "8"), ("0-3", "f"), ("0,2-3", "d"), ("1,1", "2")):
        rc, out, _ = run(sys, f'pp_cpulist {cpus} 4 && echo "$_PP_MASK"')
        assert (rc, out.strip()) == (0, mask), cpus


KEY = "0123456789abcdef"


def test_game_lines_only_on_the_card_with_a_hex_key(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID + f"game {KEY} heavy\n")
    card = write(tmp_path / "power.conf",
                 f"profile mine min=240000\ngame {KEY} light\n"
                 "game Some-Game-Name light\ngame fedcba9876543210 nope\n"
                 "game 1111222233334444 mine\n")
    rc, out, _ = run(sys, f'pp_load "{img}" "{card}"')
    assert rc == 1
    got = lines(out)
    assert f"game card {KEY} light" in got
    assert f"refused image game {KEY} game is only accepted in the card file" not in got  # card won
    assert "refused card game Some-Game-Name game key Some-Game-Name is not 16 hex digits" in got
    assert "refused card game fedcba9876543210 profile nope is refused or unknown" in got
    # a profile used by a game line is a game profile: the floor applies
    assert "refused card profile mine min 240000 below game floor 600000" in got
    img2 = write(tmp_path / "b.conf", VALID + f"game {KEY} heavy\n")
    _, out2, _ = run(sys, f'pp_load "{img2}"')
    assert f"refused image game {KEY} game is only accepted in the card file" in lines(out2)


def test_state_header_and_records(tmp_path):
    sys = make_sysfs(tmp_path / "sys")
    img = write(tmp_path / "ga36.conf", VALID)
    card = write(tmp_path / "power.conf", "idle after=300\nprofile heavy min=240000\n")
    rc, out, _ = run(sys, f'PP_SCENARIO=game PP_PROFILE=light pp_state ga36 "{img}" "{card}"')
    assert rc == 0
    got = lines(out)
    assert got[0] == "console ga36"
    assert "enabled default 1" in got
    assert f"cpu_freqs {GA36_FREQS}" in got
    assert "cpu_governors performance schedutil ondemand" in got
    assert "cpu_cores 4" in got
    assert "gpu_freqs 144000000 288000000 432000000" in got
    assert "game_min 600000" in got
    assert "idle card after=300" in got
    assert "idle default after=120" not in got
    assert "refused card profile heavy min 240000 below game floor 600000" in got
    assert got[-2:] == ["scenario game", "current light"]
