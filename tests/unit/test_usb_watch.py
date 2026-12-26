"""tests/device/usb_watch.py and its collector (usb-link-stability 1.1): the verdict of a round.

The logs are made up in the form the PC and the consoles write them; no real serial, MAC or name."""
import json
import os
import re
import signal
import subprocess
import sys
import time
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import usb_watch as uw  # noqa: E402

START = 1800000000.0
BOOTED = START - 1000.0       # console uptime 1000 s at the start of the round
R36S = "Lume R36S"


# --- building logs ---------------------------------------------------------------------------------

def pc(*lines, end=True):
    body = [f"{START + t:.6f} kernel: {text}" for t, text in lines]
    return "\n".join(body + ([uw.PC_LOG_END] if end else [])) + "\n"


def attach(t, port="5-1.4", product=R36S):
    return [(t, f"usb {port}: new high-speed USB device number 16 using xhci_hcd"),
            (t + 0.1, f"usb {port}: New USB device strings: Mfr=1, Product=2, SerialNumber=3"),
            (t + 0.11, f"usb {port}: Product: {product}")]


def gone(t, port="5-1.4"):
    return (t, f"usb {port}: USB disconnect, device number 16")


def watchdog(t, ms=5000):
    return (t, "cdc_ncm 5-1.4:1.1 enp9s0f4u1u4i1: NETDEV WATCHDOG: CPU: 1: transmit queue 0 timed "
               f"out {ms} ms")


def line(up, state="configured", vbus=1, irq=500, rxb=100, gadget="ff300000.usb", role="device",
         changes=1, wall=None):
    wall = int(BOOTED + up) if wall is None else wall
    return (f"sample up={up:.2f} wall={wall} state={state} gadget={gadget} carrier=1 "
            f"changes={changes} rxb={rxb} txb=9 rxp=1 txp=1 vbus={vbus} role={role} irq={irq} .")


def console(seconds, *spans, end=True, **base):
    """One sample per second; `spans` are (from, to, fields) in seconds of the round. The interrupt
    and receive counters grow by themselves unless a span fixes them."""
    out = ["collector version=1 udc=ff300000.usb limit=65 interval=1 up=1000.00 wall=0"]
    for i in range(seconds + 1):
        fields = {"irq": 500 + i, "rxb": 100 + i, **base}
        for a, b, f in spans:
            if a <= i <= b:
                fields.update(f)
        out.append(line(1000 + i, **fields))
    return "\n".join(out + ([f"end reason=limit up={1000 + seconds}.00"] if end else [])) + "\n"


def round_(pc_text, console_text, seconds=60, port="5-1.4", offset=BOOTED, product=R36S):
    meta = {"console": "r36s", "product": product, "label": "test", "port": port, "start": START,
            "end": START + seconds, "offset": offset, "wall_offset": 0.0, "clock_error": 0.4}
    log = None if console_text is None else uw.parse_console(console_text, offset)
    return uw.judge(uw.Round(meta, uw.parse_pc(pc_text, product, port), log, []))


HUNG = {"state": "not_attached", "irq": 777, "rxb": 1}
NO_ANSWER = [gone(5), (8, "usb 5-1.4: new high-speed USB device number 19 using xhci_hcd"),
             (13, "usb 5-1.4: device descriptor read/64, error -110"),
             (29, "usb 5-1.4: device descriptor read/64, error -110"),
             (31, "usb 5-1-port4: attempt power cycle"),
             (43, "usb 5-1.4: device not accepting address 21, error -62"),
             (44, "usb 5-1-port4: unable to enumerate USB device")]


# --- the verdicts ----------------------------------------------------------------------------------

def test_clean():
    r = round_(pc(), console(60))
    assert (r.verdict, r.sure, r.no_link) == ("clean", True, 0)


def test_the_hang_measured_on_the_r36s():
    r = round_(pc(*NO_ANSWER), console(60, (5, 60, HUNG)))
    assert (r.verdict, r.sure) == ("controller-hung", True)
    assert r.count("no-answer") == 3 and r.count("disconnect") == 1
    assert r.no_link == pytest.approx(55)
    assert "no interrupt" in r.reasons[0]


def test_a_hang_without_the_interrupt_count_is_only_probable():
    r = round_(pc(*NO_ANSWER), console(60, (5, 60, {**HUNG, "irq": "-"})))
    assert (r.verdict, r.sure) == ("controller-hung", False)
    assert "probable, not proved" in uw.summary(r)


@pytest.mark.parametrize("fields,why", [
    ({"state": "not_attached"}, "still took interrupts"),
    ({**HUNG, "vbus": 0}, "did not see VBUS"),
    ({**HUNG, "gadget": "-"}, "not bound"),
    ({**HUNG, "role": "host"}, "host role"),
    ({"state": "configured", "irq": 777}, "UDC was configured"),
])
def test_no_answer_is_not_a_hang_by_itself(fields, why):
    r = round_(pc(*NO_ANSWER[1:]), console(60, (0, 60, fields)))
    assert r.verdict == "inconclusive"
    assert why in " ".join(r.reasons)


def test_no_answer_without_the_console_side_is_inconclusive():
    r = round_(pc(*NO_ANSWER), None)
    assert r.verdict == "inconclusive"
    assert "no console data" in " ".join(r.reasons)


@pytest.mark.parametrize("fields,verdict,why", [
    ({"irq": 777, "rxb": 1}, "controller-hung", "no interrupt"),
    ({"rxb": 1}, "inconclusive", "network function is not receiving"),
    ({}, "inconclusive", "still receiving"),
])
def test_transmit_timeouts_with_the_udc_still_configured(fields, verdict, why):
    r = round_(pc(watchdog(20), watchdog(30)), console(60, (10, 60, fields)))
    assert (r.verdict, r.sure) == (verdict, False)
    assert why in r.reasons[0]
    assert "NETDEV WATCHDOG): 2" in uw.summary(r)


def test_signal_errors_with_the_cable_in_place():
    lines = [gone(10), (10.2, "usb 5-1.4: device descriptor read/64, error -71"),
             (10.4, "usb 5-1-port4: Cannot enable. Maybe the USB cable is bad?"), *attach(11)]
    r = round_(pc(*lines), console(60, (10, 10, {"state": "not_attached"})))
    assert (r.verdict, r.sure) == ("signal-error", True)
    assert r.count("signal") == 2


def test_cable_removed():
    r = round_(pc(gone(20), *attach(30)),
               console(60, (20, 29, {"state": "not_attached", "vbus": 0})))
    assert (r.verdict, r.removed) == ("cable-removed", 1)
    assert r.no_link == pytest.approx(10.11)


def test_a_signal_error_while_plugging_in_may_be_the_hand():
    r = round_(pc(gone(20), (29.5, "usb 5-1-port4: Cannot enable. Maybe the USB cable is bad?"),
                  *attach(30)), console(60, (20, 29, {"state": "not_attached", "vbus": 0})))
    assert r.verdict == "inconclusive"
    assert "may be the hand" in " ".join(r.reasons)


@pytest.mark.parametrize("back,why", [(20.3, "too few console samples"), (30, "VBUS still on")])
def test_an_unexplained_disconnection_is_inconclusive(back, why):
    r = round_(pc(gone(20.1), *attach(back)), console(60))
    assert r.verdict == "inconclusive"
    assert why in r.reasons[0]


def test_vbus_without_a_pc_is_not_called_a_hang():
    r = round_(pc(), console(60, (0, 60, HUNG)), port="")
    assert r.verdict == "inconclusive"
    assert "only the charger" in " ".join(r.reasons)


def test_the_console_side_alone_can_spoil_a_clean_round():
    r = round_(pc(), console(60, (20, 22, {"state": "suspended"})))
    assert r.verdict == "inconclusive" and "configured state" in r.reasons[0]


# --- cut logs --------------------------------------------------------------------------------------

def test_a_console_log_cut_in_the_middle_is_not_clean():
    text = console(60)
    cut = text[:text.index("sample up=1030.00") + 40]
    r = round_(pc(), cut)
    assert r.verdict == "inconclusive"
    assert "no console samples from" in r.reasons[0]
    assert r.console.broken == 1 and len(r.console.samples) == 30
    assert any("no end" in n for n in r.notes)


def test_a_pc_log_cut_in_the_middle_is_not_clean():
    r = round_(pc(end=False), console(60))
    assert r.verdict == "inconclusive" and "PC log is cut" in r.reasons[0]


def test_a_hang_is_still_seen_in_a_cut_console_log():
    text = console(60, (5, 60, HUNG))
    r = round_(pc(*NO_ANSWER), text[:text.index("sample up=1050.00") + 15])
    assert r.verdict == "controller-hung"


# --- whose port it is ------------------------------------------------------------------------------

def test_errors_of_other_devices_are_left_out():
    lines = [*attach(3, "5-1.3", "Wireless Device"), (4, "usbhid 5-1.3:1.1: can't add hid device: -71"),
             gone(5, "5-1.3"), *attach(6, "5-2", "Lume GA36"),
             (7, "usb usb5-port2: Cannot enable. Maybe the USB cable is bad?"), gone(8, "5-2")]
    r = round_(pc(*lines), console(60))
    assert r.verdict == "clean" and not r.pc.events


def test_errors_before_the_name_go_to_the_device_that_names_itself():
    log = uw.parse_pc(pc((1, "usb usb5-port2: Cannot enable. Maybe the USB cable is bad?"),
                         *attach(2, "5-2")), R36S)
    assert [e.kind for e in log.events] == ["signal", "other", "other", "up"]


def test_a_port_without_a_name_counts_only_while_the_console_is_missing():
    stray = (30, "usb 1-7: device descriptor read/64, error -71")
    assert round_(pc(stray), console(60)).verdict == "clean"
    r = round_(pc(gone(20), stray), console(60, (20, 60, {"state": "not_attached"})))
    assert r.verdict == "signal-error" and "1-7" in r.notes[0]


def test_the_hub_going_away_is_told():
    r = round_(pc(gone(20, "5-1"), gone(20.01)), console(60))
    assert r.count("hub") == 1 and r.count("disconnect") == 1
    assert any("hub itself" in n for n in r.notes)


# --- clocks ----------------------------------------------------------------------------------------

def test_the_console_clock_may_be_wrong():
    """The console thinks it is 1970: the samples follow its uptime, the events its clock offset."""
    text = re.sub(r"wall=\d+", "wall=5000", console(60, (5, 60, HUNG)))
    assert round_(pc(*NO_ANSWER), text).verdict == "controller-hung"
    events = uw.parse_events("1970-01-01T00:23:20 7 usb OK network: down on usb0\n"
                             "1970-01-01T00:23:21 7 usb OK ssh: login accepted: x\n"
                             "1970-01-01T00:23:21 7 game OK not ours\n",
                             wall_offset=START - 5000, zone="-0300")
    assert events == [(START - 5000 + 1400 + 10800, "usb OK network: down on usb0")]


def test_a_wrong_offset_would_miss_the_hang():
    text = console(60, (5, 60, HUNG))
    assert round_(pc(*NO_ANSWER), text, offset=BOOTED + 500).verdict == "inconclusive"


def test_a_clock_set_during_the_round_is_noted():
    text = console(60).replace(line(1040, irq=540, rxb=140), line(1040, irq=540, rxb=140, wall=5))
    r = round_(pc(), text)
    assert r.verdict == "clean" and any("clock was set" in n for n in r.notes)


# --- files -----------------------------------------------------------------------------------------

def test_nothing_personal_is_kept():
    raw = pc(*attach(1), (2, "usb 5-1.4: SerialNumber: 0xdeadbeef"),
             (3, "cdc_ncm 5-1.4:1.1: MAC-Address: 06:00:00:00:00:01"),
             *attach(4, "5-2", "Private Thing"), (5, "tool[123]: segfault at 0"), end=False)
    kept = uw.scrub_pc(raw, (R36S,))
    for secret in ("deadbeef", "06:00:00", "Private", "segfault"):
        assert secret not in kept
    assert kept.endswith(uw.PC_LOG_END + "\n") and "Product: Lume R36S" in kept
    assert uw.scrub("bound to x, serial 0x1a2b on 10.55.1.2") == "bound to x, serial (removed) on 10.55.x.y"


def test_a_round_folder_is_judged_again_from_its_files(tmp_path, capsys):
    meta = {"console": "r36s", "product": R36S, "label": "hub, idle", "port": "5-1.4", "start": START,
            "end": START + 60, "offset": BOOTED, "wall_offset": 0.0, "clock_error": 0.4, "zone": "+0000"}
    (tmp_path / "meta.json").write_text(json.dumps(meta))
    (tmp_path / "pc.log").write_text(uw.scrub_pc(pc(*NO_ANSWER), (R36S,)))
    (tmp_path / "console.log").write_text(console(60, (5, 60, HUNG)) + "dump reason=not-attached up=1010.00\n")
    assert uw.main(["summary", str(tmp_path)]) == 1
    out = capsys.readouterr().out
    assert "VERDICT: the console's controller hung\n" in out and "registers dumped: not-attached" in out
    assert "VERDICT" in (tmp_path / "summary.txt").read_text()


def test_an_unreadable_pc_log_is_an_error_not_a_clean_round():
    def run(argv, **kw):
        return subprocess.CompletedProcess(argv, 1, "", "")
    with pytest.raises(uw.RoundError):
        uw.read_pc_log(1, 2, run)


@pytest.mark.parametrize("seconds", ["5", "901", "x"])
def test_the_length_of_a_round_is_limited(seconds):
    with pytest.raises(SystemExit):
        uw.main(["run", "--console", "r36s", "--seconds", seconds])


# --- a whole round, with a made-up console ---------------------------------------------------------

class FakeRemote:
    """Answers what a console would; `boots` are the boot ids it says, the last one from then on."""

    def __init__(self, log="", boots=("boot-a",)):
        self.log, self.boots, self.commands = log, list(boots), []

    def run(self, cmd, stdin=None):
        self.commands.append(cmd)
        if cmd == uw.CLOCK:
            boot = self.boots.pop(0) if len(self.boots) > 1 else self.boots[0]
            return f"1000.00 {int(time.time())} -0300\n{boot}\n"
        if "setsid" in cmd:
            return "started\n"
        if cmd.startswith("cat /run/lume-usb-watch/") or cmd.startswith("cat /storage/logs/usb-watch"):
            return self.log
        return ""


@pytest.fixture
def pc_side(monkeypatch, tmp_path):
    def use(remote, back=True):
        monkeypatch.setattr(uw, "quiet_remote", lambda host: remote)
        monkeypatch.setattr(uw, "find_port", lambda product: "5-1.4")
        monkeypatch.setattr(uw, "read_pc_log", lambda a, b: "")
        monkeypatch.setattr(uw, "ROUNDS", tmp_path)
        monkeypatch.setattr(uw.push, "identify_at", lambda host: "r36s")
        monkeypatch.setattr(uw.dev, "wait_for_console", lambda host, timeout: back)
        monkeypatch.setattr(uw.time, "sleep", lambda s: None)
        return lambda *more: uw.main(["run", "--console", "r36s", "--host", "192.0.2.1",
                                      "--seconds", "60", *more])
    return use


def test_a_round_ends_with_its_summary_and_cleans_the_console(pc_side, capsys):
    remote = FakeRemote(console(61))
    assert pc_side(remote)() == 0
    assert "VERDICT: clean" in capsys.readouterr().out
    assert any(c.startswith("rm -f /run/lume-usb-watch/usb-watch-") for c in remote.commands)


def test_a_dead_link_leaves_the_round_to_be_collected_after_a_reboot(pc_side, tmp_path, capsys):
    remote = FakeRemote(console(61, end=False), boots=("boot-a", "boot-b"))
    assert pc_side(remote, back=False)("--card") == 1
    out = capsys.readouterr().out
    folder = next(tmp_path.iterdir())
    assert f"collect {folder}" in out and "RAM" not in out and "no console data" in out
    assert uw.main(["collect", str(folder), "--host", "192.0.2.1"]) == 0
    assert any("rm -f /storage/logs/usb-watch-" in c for c in remote.commands)


def test_a_log_lost_in_ram_is_told(pc_side, tmp_path, capsys):
    assert pc_side(FakeRemote(""))() == 1
    out = capsys.readouterr().out
    assert "the console restarted" in out and "VERDICT: inconclusive" in out


# --- the collector, under a shell with a made-up /sys ----------------------------------------------

def put(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


@pytest.fixture
def tree(tmp_path):
    s, udc = tmp_path / "sys", "ff300000.usb"
    put(s / f"class/udc/{udc}/state", "configured\n")
    put(s / "kernel/config/usb_gadget/lume/UDC", udc + "\n")
    put(s / "kernel/config/usb_gadget/lume/functions/ncm.usb0/ifname", "usb0\n")
    for name, v in {"carrier": 1, "carrier_changes": 3, "statistics/rx_bytes": 11,
                    "statistics/tx_bytes": 12, "statistics/rx_packets": 13,
                    "statistics/tx_packets": 14}.items():
        put(s / "class/net/usb0" / name, f"{v}\n")
    put(s / "class/power_supply/battery/type", "Battery\n")
    put(s / "class/power_supply/charger/type", "USB\n")
    put(s / "class/power_supply/charger/online", "1\n")
    put(s / f"class/usb_role/{udc}-role-switch/role", "device\n")
    put(tmp_path / "proc/interrupts", "           CPU0       CPU1\n"
        " 61:          9          9     GICv3  93 Level     other\n"
        f" 62:        100         23     GICv3  94 Level     {udc}, {udc}, dwc2_hsotg:usb1\n")
    d = s / f"kernel/debug/usb/{udc}"
    for name in ("state", "ep0", "ep1in", "regdump", "testmode", "fifo", "params"):
        put(d / name, f"content of {name}\n")
    put(d / "dr_mode", "otg\n")
    return tmp_path


def collector(tree, **env):
    base = {"PATH": os.environ["PATH"], "SYS": str(tree / "sys"), "PROC": str(tree / "proc"),
            "OUT": str(tree / "out.log"), "DMESG": "true", "SYNC": "true",
            "LIMIT": "2"}
    return subprocess.Popen(["/bin/sh", str(uw.COLLECTOR)], env={**base, **env},
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT)


def output(tree):
    return (tree / "out.log").read_text()


def test_the_collector_samples_and_stops_at_its_limit(tree):
    began = time.monotonic()
    p = collector(tree)
    assert p.wait(timeout=10) == 0 and p.stdout.read() == b""
    assert 1 <= time.monotonic() - began < 6
    log = uw.parse_console(output(tree), 0)
    assert log.end == "limit" and log.broken == 0 and 2 <= len(log.samples) <= 4
    s = log.samples[0]
    assert (s.state, s.gadget, s.carrier, s.changes, s.rxb, s.txb, s.vbus, s.role, s.irq) == (
        "configured", "ff300000.usb", 1, 3, 11, 12, 1, "device", 123)
    assert not (tree / "out.log.pid").exists()


def test_the_collector_stops_even_if_the_uptime_does_not_move(tree):
    put(tree / "uptime", "50.00 1.00\n")
    p = collector(tree, UPTIME_FILE=str(tree / "uptime"))
    assert p.wait(timeout=10) == 0
    assert output(tree).count("sample up=50.00") == 3


def test_the_collector_stops_when_asked(tree):
    p = collector(tree, LIMIT="60")
    pid = tree / "out.log.pid"
    deadline = time.monotonic() + 5
    while "sample" not in (output(tree) if (tree / "out.log").exists() else ""):
        assert time.monotonic() < deadline
        time.sleep(0.05)
    assert int(pid.read_text()) == p.pid
    p.send_signal(signal.SIGHUP)        # the ssh session went away: goes on
    time.sleep(0.2)
    assert p.poll() is None
    p.terminate()
    assert p.wait(timeout=5) == 0
    assert uw.parse_console(output(tree), 0).end == "stopped" and not pid.exists()


def test_a_suspected_hang_dumps_only_the_safe_registers(tree):
    put(tree / "sys/class/udc/ff300000.usb/state", "not attached\n")
    collector(tree, HANG_AFTER="0", AGAIN_AFTER="1", LIMIT="3").wait(timeout=10)
    text = output(tree)
    assert text.count("dump reason=not-attached") == 2
    assert "state=not_attached" in text
    read = {ln.split()[1] for ln in text.splitlines() if ln.startswith("reg ")}
    assert read == {"state", "ep0", "ep1in", "regdump"}


@pytest.mark.parametrize("path,value", [
    ("class/power_supply/charger/online", "0"),
    ("kernel/config/usb_gadget/lume/UDC", ""),
    ("class/usb_role/ff300000.usb-role-switch/role", "host"),
])
def test_no_dump_without_the_signs_of_a_hang(tree, path, value):
    put(tree / "sys/class/udc/ff300000.usb/state", "not attached\n")
    put(tree / "sys" / path, value + "\n")
    collector(tree, HANG_AFTER="0", LIMIT="1").wait(timeout=10)
    assert "dump" not in output(tree)


def test_a_link_with_no_interrupts_is_dumped_too(tree):
    collector(tree, QUIET_AFTER="0", LIMIT="1").wait(timeout=10)
    assert "dump reason=no-interrupts" in output(tree)


def test_the_musb_dump_reads_only_regdump(tree):
    udc = "musb-hdrc.2.auto"
    (tree / "sys/class/udc/ff300000.usb").rename(tree / f"sys/class/udc/{udc}")
    put(tree / f"sys/class/udc/{udc}/state", "not attached\n")
    for name in ("regdump", "testmode", "softconnect"):
        put(tree / f"sys/kernel/debug/usb/{udc}" / name, f"{name}\n")
    collector(tree, HANG_AFTER="0", LIMIT="1").wait(timeout=10)
    assert {ln for ln in output(tree).splitlines() if ln.startswith("reg ")} == {"reg regdump regdump"}


def test_no_register_is_read_with_the_dwc2_clock_off(tree):
    put(tree / "sys/kernel/debug/usb/ff300000.usb/dr_mode", "peripheral\n")
    put(tree / "sys/kernel/config/usb_gadget/lume/UDC", "\n")
    collector(tree, QUIET_AFTER="0", LIMIT="1").wait(timeout=10)
    text = output(tree)
    assert "clock may be off" in text and "content of" not in text


def test_the_collector_survives_an_empty_sys(tmp_path):
    (tmp_path / "sys").mkdir()
    assert collector(tmp_path, LIMIT="1").wait(timeout=10) == 0
    s = uw.parse_console(output(tmp_path), 0).samples[0]
    assert (s.state, s.vbus, s.irq, s.role) == ("-", None, None, "-")


def test_the_collector_writes_to_nothing_but_its_own_files():
    code = [ln for ln in uw.COLLECTOR.read_text().splitlines() if not ln.lstrip().startswith("#")]
    targets = {t for ln in code for t in re.findall(r"(?<![0-9<])>>?\s*(\"[^\"]*\"|[^\s&|;)]+)", ln)}
    assert targets == {'"$PIDFILE"', '"$OUT"'}
    assert not [ln for ln in code if "testmode" in ln or "softconnect" in ln]


def test_the_clock_command_answers_what_a_round_needs():
    r = subprocess.run(["/bin/sh", "-c", uw.CLOCK], text=True, capture_output=True)
    clock, boot = r.stdout.splitlines()
    assert re.fullmatch(r"\d+\.\d+ \d+ [+-]\d{4}", clock) and boot


def test_the_start_command_is_detached_and_valid_shell():
    cmd = uw.start_command("/run/lume-usb-watch/usb-watch-x.log", 60)
    r = subprocess.run(["/bin/sh", "-n"], input=cmd, text=True, capture_output=True)
    assert r.returncode == 0, r.stderr
    assert "setsid sh /run/lume-usb-watch/usb-watch-x.sh" in cmd and "LIMIT=65" in cmd
