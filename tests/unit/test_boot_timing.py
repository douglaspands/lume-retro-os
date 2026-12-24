"""tests/device/boot_timing.py (fast-boot 1.2): sample logs, a fake console, no ssh."""
import json
import subprocess
import sys

import pytest

from lume_tool.paths import REPO_ROOT

sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import boot_timing as bt  # noqa: E402

TIMES = {"initramfs": "1.24", "root": "3.03", "roms": "3.20", "services": "3.90",
         "frontend": "9.13", "first-frame": "11.87"}


def boot_log(n=7, console="ga36", boot_id=None, build="20261223-182842", steps=None,
             dmesg=(), section=True):
    steps = {**TIMES, **(steps or {})}
    lines = [f"== Lume Retro OS: boot {n} (2026-12-23 10:00:00 UTC)", f"== console: {console}",
             f"== boot_id: {boot_id or f'id-{n}'}", "== cmdline: quiet", ""]
    if section:
        lines += ["== boot steps (seconds from the kernel start)",
                  *(f"{k} {v}" for k, v in steps.items()), ""]
    lines += ["== kernel (dmesg)",
              "[    0.000000] Booting Linux on physical CPU 0x0",
              f"[    2.070000] lume: slots: {console}/SLOTS (build {build})",
              "[    2.080000] lume: ROMS clean: check skipped (flags 0x0000)",
              "[    3.200000] lume: ROMS mounted at /storage",
              *dmesg, "", "== services (OpenRC)", " * Starting seatd ... [ ok ]", "",
              "== hardware summary", "secret hardware"]
    return "\n".join(lines) + "\n"


def card(tmp_path, logs: dict, events=()):
    """A fake /storage/logs; returns (logs dir, run dir)."""
    root, run = tmp_path / "logs", tmp_path / "run"
    (root / "boot").mkdir(parents=True)
    run.mkdir()
    for n, text in logs.items():
        (root / "boot" / f"boot-{n}.log").write_text(text)
    (root / "events.log").write_text("".join(f"{e}\n" for e in events))
    return root, run


def fetch(tmp_path, logs, console="ga36", last=10, number=None, events=()):
    root, run = card(tmp_path, logs, events)
    script = bt.fetch_script(console, last, number, str(root), str(run))
    r = subprocess.run(["sh", "-c", script], capture_output=True, text=True, check=True)
    return r.stdout


# ---- reading the logs ----------------------------------------------------------------------

def test_a_complete_boot_has_the_six_steps_and_no_flag(tmp_path):
    out = fetch(tmp_path, {7: boot_log()},
                events=["2026-12-23T10:00:00 7 boot OK completed: frontend in 9.13s from kernel",
                        "2026-12-23T10:05:00 7 game OK opened: core=x content=Secret Game"])
    assert "Secret" not in out and "seatd" not in out and "secret hardware" not in out
    [s] = bt.parse_fetch(out)
    assert (s.boot, s.boot_id, s.console, s.build) == (7, "id-7", "ga36", "20261223-182842")
    assert s.steps["first-frame"] == 11.87 and s.steps["initramfs"] == 1.24
    assert s.flags == []


@pytest.mark.parametrize("steps, flags", [
    ({"roms": "-"}, ["no-roms"]),
    ({"first-frame": "none"}, ["no-first-frame"]),
    ({"first-frame": "-", "frontend": "-"}, ["no-first-frame", "no-frontend"]),
])
def test_missing_marks_flag_the_boot(tmp_path, steps, flags):
    [s] = bt.parse_fetch(fetch(tmp_path, {7: boot_log(steps=steps)}))
    assert s.flags == flags
    assert all(s.steps[name] is None for name in steps)


def test_an_old_log_without_the_section(tmp_path):
    [s] = bt.parse_fetch(fetch(tmp_path, {7: boot_log(section=False)}))
    assert s.flags == ["no-boot-steps"]
    assert set(s.steps.values()) == {None}


@pytest.mark.parametrize("line, flag", [
    ("lume: ROMS dirty: checked: clean (flags 0x0002 VolumeDirty)", "card-check"),
    ("lume: ROMS requested: BOOT checked: clean", "card-check"),
    ("lume: ROMS partition created", "card-check"),
    ("lume: ROMS clean: check skipped (flags 0x0000) (before kexec)", "dtb-switch"),
    ("lume: restarting the kernel with the chosen device tree", "dtb-switch"),
    ("lume-bootsel: before kexec: selected x", "dtb-switch"),
    ("lume: ERROR: failed to mount slot modules", "init-error"),
])
def test_dmesg_flags(tmp_path, line, flag):
    [s] = bt.parse_fetch(fetch(tmp_path, {7: boot_log(dmesg=[f"[    2.5] {line}"])}))
    assert s.flags == [flag]


def test_fail_events_of_that_boot_only_and_only_their_category(tmp_path):
    out = fetch(tmp_path, {7: boot_log()},
                events=["t 6 service FAIL x failed to start", "t 7 kernel FAIL 2 error message(s)",
                        "t 7 game FAIL nes exit=1 secret", "t 7 kernel FAIL again"])
    assert "secret" not in out
    [s] = bt.parse_fetch(out)
    assert s.flags == ["fail:game", "fail:kernel"]
    assert bt.excluded_by(s, {"kernel", "game"}) == []
    assert bt.excluded_by(s, {"kernel"}) == ["fail:game"]


def test_only_the_console_asked_for_and_the_last_ones(tmp_path):
    logs = {3: boot_log(3), 4: boot_log(4, console="r36s"), 9: boot_log(9), 12: boot_log(12),
            13: boot_log(13, console="r36s")}
    samples = bt.parse_fetch(fetch(tmp_path, logs, last=2))
    assert [s.boot for s in samples] == [12, 9]
    assert {s.console for s in samples} == {"ga36"}


def test_a_boot_id_counts_once_and_a_cut_answer_is_refused(tmp_path):
    out = fetch(tmp_path, {7: boot_log(7, boot_id="same"), 8: boot_log(8, boot_id="same")})

    class Card:
        def run(self, cmd):
            return out

    assert [s.boot for s in bt.read_boots(Card(), "ga36", 5)] == [8]
    with pytest.raises(bt.SeriesError):
        bt.parse_fetch(out.replace("@@end\n", ""))


# ---- the reboot series ---------------------------------------------------------------------

class Console:
    """Reboot: away for two probes, then boot n + step with a new boot_id and log."""

    def __init__(self, n=10, step=1, comes_back=True, log_console="ga36", new_boot=True):
        self.n, self.step, self.comes_back, self.new_boot = n, step, comes_back, new_boot
        self.log_console = log_console
        self.away = 0
        self.reboots = 0
        self.clock = 0.0

    def now(self):
        return self.clock

    def sleep(self, s):
        self.clock += s

    def answers(self):
        if self.away:
            self.away -= 1
            return False
        return self.comes_back or not self.reboots

    def run(self, cmd):
        if cmd == bt.REBOOT:
            self.reboots += 1
            self.away = 2
            if self.new_boot:
                self.n += self.step
            return ""
        if cmd == bt.IDENTITY:
            return f"{self.n}\nid-{self.n}\n"
        if cmd == bt.push.BOOT_STATUS:
            return f"{self.n}\nB1\nt {self.n} boot OK completed: frontend in 9s from kernel\n"
        if cmd == bt.push.IDENTIFY:
            return "ga36\narmv7l\n"
        if cmd.endswith("/bootlog 2>/dev/null || true"):
            return "/storage/logs/boot/x.log\n"
        assert f"boot-{self.n}.log" in cmd or f"for n in {self.n};" in cmd
        body = boot_log(self.n, console=self.log_console, build="B1")
        return f"@@boot {self.n}\n{body.split('== services')[0]}@@fails\n@@end\n"


def series(console, boots=3):
    saved = []
    samples, error = bt.run_series(console, "ga36", boots, 5, console.sleep, console.now,
                                   out=lambda s: None, save=lambda s: saved.append(len(s)))
    return samples, error, saved


def test_run_reboots_and_reads_each_new_boot():
    samples, error, saved = series(Console())
    assert error == ""
    assert [(s.boot, s.boot_id, s.build) for s in samples] == [
        (11, "id-11", "B1"), (12, "id-12", "B1"), (13, "id-13", "B1")]
    assert [s.flags for s in samples] == [[], [], []]
    assert saved == [1, 2, 3]


def test_a_boot_number_that_jumps_is_flagged():
    samples, error, _ = series(Console(step=2), boots=2)
    assert error == ""
    assert [s.boot for s in samples] == [12, 14]
    assert all("boot-number-jump" in s.flags for s in samples)


def test_the_series_stops_when_the_console_does_not_come_back():
    console = Console(comes_back=False)
    samples, error, _ = series(console)
    assert samples == [] and console.reboots == 1
    assert "did not come back" in error and "reboot 1/3" in error
    assert console.clock < 600


def test_a_repeated_boot_is_never_counted():
    samples, error, _ = series(Console(new_boot=False))
    assert samples == [] and "still runs boot 10" in error


def test_a_log_of_another_console_is_not_counted():
    class Other(Console):
        def run(self, cmd):
            out = super().run(cmd)
            return out.replace("boot_id: id-", "boot_id: other-")

    samples, error, _ = series(Other())
    assert samples == [] and "another boot" in error


# ---- statistics and comparison -------------------------------------------------------------

def sample(n, frontend, first, build="A", flags=()):
    steps = {"initramfs": 1.0, "root": 2.0, "roms": 2.5, "services": 3.0, "frontend": frontend,
             "first-frame": first}
    return bt.Sample(n, f"id-{n}", "ga36", build, steps, list(flags))


def data(frontends, build="A", console="ga36"):
    return {"console": console, "samples": [vars(sample(i, f, f + 2, build))
                                            for i, f in enumerate(frontends)]}


def test_report_medians_leave_out_flagged_boots():
    samples = [sample(1, 9.0, 11.0), sample(2, 10.0, 12.0), sample(3, 12.0, 14.0),
               sample(4, 40.0, 50.0, flags=["card-check"])]
    text = bt.report("ga36", samples, set())
    assert "3 of 4 boots comparable (boots 1, 2, 3)" in text
    assert "left out: boot 4: card-check" in text
    row = next(l for l in text.splitlines() if l.strip().startswith("frontend"))
    assert row.split() == ["frontend", "10.00", "9.00", "12.00", "7.00", "6.00", "9.00"]


def test_the_rule_of_the_comparison():
    base = [10.0, 10.2, 10.4]
    assert bt.verdict(base, [9.0, 9.1, 9.2]).endswith("faster")
    assert bt.verdict(base, [11.0, 11.1, 11.2]).endswith("slower")
    assert bt.verdict(base, [9.9, 10.0, 10.1]).endswith("within variation")
    # the larger spread of the two counts
    assert bt.verdict(base, [8.0, 9.1, 10.3]).endswith("within variation")
    assert bt.verdict(base[:2], base) == "too few boots"


def test_compare_two_files():
    text = bt.compare(data([10.0, 10.1, 10.2]), data([8.0, 8.1, 8.2], "B"), set())
    rows = {l.split()[0]: l for l in text.splitlines()[3:]}
    assert "-2.00 (variation 0.20) faster" in rows["frontend"]
    assert "within variation" in rows["roms"]
    with pytest.raises(bt.SeriesError, match="different consoles"):
        bt.compare(data([1.0]), data([1.0], console="r36s"), set())
    mixed = data([10.0])
    mixed["samples"] += data([9.0], "B")["samples"]
    with pytest.raises(bt.SeriesError, match="several builds"):
        bt.compare(mixed, data([1.0]), set())
    assert "a = build B" in bt.compare(mixed, data([1.0]), set(), build_a="B")


def test_read_writes_the_file_and_compare_reads_it(tmp_path, capsys):
    out = fetch(tmp_path, {n: boot_log(n) for n in (1, 2, 3)})

    class Card:
        def __init__(self, host):
            pass

        def run(self, cmd):
            return "ga36\narmv7l\n" if cmd == bt.push.IDENTIFY else out

    path = tmp_path / "a.json"
    assert bt.main(["read", "--host", "x", "--last", "3", "--out", str(path)], Card) == 0
    saved = json.loads(path.read_text())
    assert [s["boot"] for s in saved["samples"]] == [1, 2, 3]
    assert "lume:" not in path.read_text()
    assert bt.main(["compare", str(path), str(path)]) == 0
    assert "within variation" in capsys.readouterr().out
