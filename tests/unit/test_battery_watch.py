"""battery-tracking D3: the battery watch over the cable (parsing and the summary)."""
from lume_tool import battery_watch as bw


def test_parse_the_rk817_line():
    r = bw.parse("uptime=375.57 status=Discharging capacity=70 voltage=3841210 current=-260236 "
                 "charge=2209168 full=3156000 boot=366")
    assert r == {"uptime_s": "375.57", "status": "Discharging", "capacity": "70",
                 "voltage_mv": "3841", "current_ma": "-260", "charge_mah": "2209",
                 "charge_full_mah": "3156", "boot": "366", "answered": "1"}


def test_parse_without_a_coulomb_counter():
    r = bw.parse("uptime=1.0 status=Discharging capacity=50 voltage=3800000 current=-300000 "
                 "charge= full= boot=7")
    assert r["charge_mah"] == "" and r["charge_full_mah"] == "" and r["voltage_mv"] == "3800"


def _row(t, cap, mv, mah, answered="1"):
    return {"time": t, "uptime_s": "1", "status": "Discharging", "capacity": cap,
            "voltage_mv": mv, "current_ma": "-400", "charge_mah": mah, "charge_full_mah": "3156",
            "boot": "366", "answered": answered}


def test_summary_of_a_discharge_that_ends_in_a_cut():
    rows = [_row("t0", "70", "3841", "2209"), _row("t1", "3", "3402", "95"),
            _row("t2", "", "", "", answered="0")]
    s = bw.summarize(rows, gone_at="t2", back_at="")
    assert s["readings"] == 2 and s["counted_mah"] == 2114
    assert s["last_mv"] == "3402" and s["min_mv"] == 3402 and s["came_back_at"] == ""


def test_the_remote_command_names_no_game():
    assert "roms" not in bw.REMOTE and "content" not in bw.REMOTE
