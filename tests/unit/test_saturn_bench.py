"""The measuring plan of the Saturn proofs (saturn-emulator 1.2): plans, commands, the reader of
the measurement with sample and broken outputs, the report, and that no name or path gets in."""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

import pytest

from lume_tool import catalog, saturn_bench as sb, tuning

REPO = Path(__file__).resolve().parents[2]
PLANS = [REPO / f"tests/device/tuning/saturn-{c}.toml" for c in sb.CONSOLES]
R36S = sb.load_plan(PLANS[0])
GA36 = sb.load_plan(PLANS[1])


def stat_line(tid: int, comm: str, ticks: int, cpu: int) -> str:
    rest = ["0"] * 40
    rest[0], rest[11], rest[36] = "R", str(ticks), str(cpu)
    return f"{tid} ({comm}) " + " ".join(rest)


def threads_block(n: int, up: float, busy: int, total: int, ticks: int) -> str:
    cpus = "".join(f"cpu{i} {busy} 0 0 {total - busy} 0 0 0 0\n" for i in range(4))
    return (f"@@lume-threads sample {n} {up}\n{cpus}@@lume-threads tasks\n"
            f"{stat_line(10, 'yabasanshiro', ticks, 2)}\n{stat_line(11, 'SDLAudioDev1', ticks // 4, 0)}\n"
            "@@lume-threads end\n")


def stats(n: int = 10, fps: int = 59, under=lambda i: 0, extra: str = " vdp1=30 skip=4") -> str:
    return "".join(f"LUME-SATURN-STATS fps={fps} std=60{extra} under={under(i)}\n"
                   for i in range(n))


def output(lines: str | None = None, gpu_max: int = 480_000_000, cpumax: int = 1_296_000,
           threads: bool = True, seconds: int = 10) -> str:
    text = "pid 42\n"
    if threads:
        text += threads_block(0, 100.0, 100, 1000, 0)
    text += f"snap start 100.0\nflips 7 1000\ntis policy0 1200000 0\n"
    text += "".join(f"sat-gpu 400000000 {gpu_max}\nsat-cpumax {cpumax}\n" for _ in range(seconds))
    text += f"snap end {100.0 + seconds}\nflips 7 {1000 + 30 * seconds}\ntis policy0 1200000 500\n"
    if threads:
        text += threads_block(1, 100.0 + seconds, 600, 2000, 500)
    return text + (stats(seconds) if lines is None else lines)


METRICS = ("@header uptime_s,frontend,fps,fps_nominal,temp_soc_c,cpu0_pct\n"
           "101,game,,,55.0,10\n105,game,,,57.0,10\n")


def read(plan=R36S, cond=None, text=None, metrics=METRICS, refresh=59.02):
    return sb.read_run(plan, cond or plan.base, output() if text is None else text, metrics,
                       refresh)


# --- plans ------------------------------------------------------------------------------

def test_the_plans_cover_the_variants_of_the_tasks():
    r = {v.name: v for v in R36S.variants}
    assert not R36S.base.overclock and R36S.base.disc == "chd" and not R36S.base.frameskip
    assert r["skip"].frameskip and not r["skip"].overclock
    assert r["gpu-520"].overclock and r["disc-cue"].disc == "cue" and not r["threads-off"].threads
    g = {(v.overclock, v.frameskip, v.threads) for v in (GA36.base, *GA36.variants)}
    assert {(o, s, True) for o in (False, True) for s in (False, True)} <= g
    assert (False, False, False) in g


@pytest.mark.parametrize("plan", PLANS, ids=lambda p: p.stem)
def test_dry_run_of_the_driver_needs_no_console(plan):
    r = subprocess.run([sys.executable, str(REPO / "tests/device/saturn_ab.py"), plan.stem,
                        "--dry-run", "--games", "1,2", "--map", "/nonexistent"],
                       capture_output=True, text=True, cwd=REPO,
                       env={"PYTHONPATH": f"{REPO / 'src'}:{REPO}", "PATH": "/usr/bin:/bin"})
    assert r.returncode == 0, r.stderr
    assert "game #2" in r.stdout and "A2 base" in r.stdout


def test_threads_off_of_the_standalone_needs_the_switch():
    assert "threads-off" not in [c.name for c in sb.selected(R36S, False)]
    assert "threads-off" in [c.name for c in sb.selected(R36S, True)]
    assert "skipped: threads-off" in sb.format_dry_run(R36S, [1], False)


@pytest.mark.parametrize("patch", [
    {"base": {"disc": "iso"}},
    {"variant": [{"name": "x", "rom": "y"}]},
    {"variant": [{"name": "Some Game.chd", "overclock": True}]},
    {"variant": [{"name": "same", "overclock": False}]},
    {"program": "/home/x/y z"},
])
def test_plan_refuses(patch):
    data = {"console": "r36s", "core": "yabasanshiro", "process": "yabasanshiro",
            "program": "/usr/bin/yabasanshiro", **patch}
    with pytest.raises((tuning.TuningError, ValueError)):
        sb.validate_plan(data)


def test_private_map(tmp_path):
    f = tmp_path / "saturn.toml"
    f.write_text('[chd]\n1 = 3\n2 = 5\n[cue]\n1 = 4\n[args]\n1 = "-x"\n')
    games = sb.load_games(f)
    assert games.numbers() == [1, 2] and games.position("cue", 1) == 4
    assert games.position("cue", 2) is None and games.args == {1: "-x"}
    f.write_text("[chd]\nfoo = 1\n")
    with pytest.raises(tuning.TuningError):
        sb.load_games(f)


# --- commands ---------------------------------------------------------------------------

def shell_ok(command: str) -> bool:
    return subprocess.run(["sh", "-n", "-c", command]).returncode == 0


def test_the_console_commands_are_valid_shell():
    for plan in (R36S, GA36):
        assert shell_ok(sb.apply_command(plan, plan.base, "a 'b'"))
        assert shell_ok(sb.setup_command(plan))
    assert shell_ok(sb.RESTORE_COMMAND) and shell_ok(sb.CLEANUP_COMMAND)
    for process in sb.PROCESSES:
        assert shell_ok(sb.sampler_command(process, 120))


def test_clocks_go_through_power_conf_and_no_clock_is_written():
    cmd = sb.apply_command(R36S, R36S.variants[0])
    assert "overclock_system saturn on" in cmd and "lume-power reload" in cmd
    assert "scaling_" not in cmd and "devfreq" not in cmd


def test_core_variant_sets_every_option_of_the_condition():
    assert dict(sb.core_variant(GA36, GA36.base).options) == {
        "yabause_frameskip": "disabled", "yabause_numthreads": "4"}


def test_experiment_runner_is_valid_for_the_launcher(tmp_path):
    files = sb.probe_files(R36S)
    runner = tmp_path / "r.toml"
    runner.write_text(files[sb.RUNNER_FILE])
    import tomllib
    catalog.validate_runner(tomllib.loads(runner.read_text()))
    run = files[f"{sb.PROBE_DIR}/run.sh"]
    assert shell_ok(run) and "-nf" in run
    assert list(sb.probe_files(GA36)) == [sb.SYSTEM_FILE]


def test_tuning_sampler_is_unchanged_without_extras():
    assert "__EXTRA" not in tuning.sampler_command("retroarch", 5)
    with pytest.raises(tuning.TuningError):
        tuning.validate_plan({"consoles": ["r36s"], "core": [
            {"core": "a", "system": "saturn", "position": 1, "process": "yabasanshiro"}]})


def test_the_sampler_runs_and_its_output_is_read(tmp_path):
    """The console script under sh, with a shell function standing for pidof: only the stats
    lines written inside the window leave the log, and nothing else of them."""
    log = tmp_path / "frontend.log"
    log.write_text("LUME-SATURN-STATS fps=1 std=60 under=0\n")
    script = sb.sampler_command("yabasanshiro", 2).replace(sb.FRONTEND_LOG, str(log))
    line = "LUME-SATURN-STATS fps=60 std=60 vdp1=30 skip=0"
    writer = (f"(sleep 0.5; echo 'private title {line} under=0' >> {log}; sleep 0.7; "
              f"echo '{line} under=1 /a/path' >> {log}) &\n")
    r = subprocess.run(["sh", "-c", "pidof() { echo $$; }\nreadlink() { echo /usr/bin/yabasanshiro; }\n" + writer + script],
                       capture_output=True, text=True, timeout=30)
    assert "private" not in r.stdout and "/a/path" not in r.stdout
    rows = sb.parse_stats(r.stdout)
    assert [x["fps"] for x in rows] == [60, 60] and sb.underruns(rows) == 1
    load = sb.parse_threads(r.stdout)
    assert load is not None and load.cores and load.threads


# --- reading ----------------------------------------------------------------------------

def test_read_a_whole_run_of_the_standalone():
    s = read(text=output(stats(10, under=lambda i: i // 4)))
    assert s.speed == pytest.approx(59 / 59.02)
    assert (s.game_fps, s.rendered_fps, s.shown_fps) == (30, 55, 30)
    assert s.sound_failures == 2 and s.sound_source == "contador do emulador"
    assert s.cpu_mhz == 1200 and s.gpu_mhz == 400 and s.temp_c == pytest.approx(56)
    assert s.cores == (50, 50, 50, 50)
    assert s.threads[0] == ("yabasanshiro", 50.0, 2) and s.threads[1][2] == 0
    assert s.notes == ()


@pytest.mark.parametrize("lines", ["", "LUME-SATURN-STATS fps=\nLUME-SATURN-STATS std=60\n",
                                   "garbage fps=60\n", "sat-nolog\n", stats(3)])
def test_missing_or_incomplete_statistics_are_not_measured(lines):
    s = read(text=output(lines))
    assert s.speed is None and s.game_fps is None and s.rendered_fps is None
    assert s.sound_failures is None and s.notes
    assert s.shown_fps == 30                    # the panel count does not depend on them


def test_a_missing_field_is_none_not_zero():
    s = read(text=output(stats(10, extra="").replace(" under=0", "")))
    assert s.speed is not None and s.game_fps is None and s.rendered_fps is None
    assert s.sound_failures is None and "falhas de som não medidas" in s.notes


def test_one_broken_line_loses_only_its_field():
    lines = stats(9) + "LUME-SATURN-STATS fps=59 std=60 vdp1=3x skip=4 under=0\n"
    s = read(text=output(lines))
    assert s.speed is not None and s.game_fps is None and s.rendered_fps == 55


def test_underruns_survive_a_restarted_counter():
    assert sb.underruns([{"under": 5}, {"under": 7}, {"under": 1}]) == 3
    assert sb.underruns([{"under": 5}]) is None
    assert sb.underruns([{"under": 5}, {}]) is None


def test_missing_threads_gpu_and_metrics():
    text = output(threads=False).replace("sat-gpu", "other")
    s = read(text=text, metrics="")
    assert s.cores is None and s.threads is None and s.gpu_mhz is None and s.temp_c is None
    assert "teto de GPU não lido" in s.notes and "carga por thread não lida" in s.notes


def test_a_ceiling_that_was_not_applied_is_reported():
    on = R36S.variants[0]
    assert "teto de GPU em 480 MHz, pedido 520" in read(cond=on).notes
    assert read(cond=on, text=output(gpu_max=520_000_000)).notes == ()
    s = read(plan=GA36, cond=GA36.base, text=output(cpumax=1_344_000))
    assert "teto de CPU em 1344 MHz, pedido 1200" in s.notes


def test_retroarch_takes_speed_and_sound_from_the_system():
    metrics = ("@header uptime_s,frontend,fps,fps_nominal\n101,game,30,60\n")
    s = read(plan=GA36, text=output("", cpumax=1_200_000), metrics=metrics, refresh=None)
    assert s.speed == pytest.approx(0.5) and s.sound_failures is None
    assert s.game_fps is None


def test_a_window_without_snapshots_is_an_error():
    with pytest.raises(tuning.TuningError):
        read(text="pid 1\nsnap start 1\n")


# --- report -----------------------------------------------------------------------------

def record(label, cond, sample, status="ok", session="2027-01-02T100000", game=1):
    return sb.Record(session, "b1", "r36s", "yabasanshiro", game, label, cond, sample, status)


def test_records_and_report(tmp_path):
    path = tmp_path / "r.jsonl"
    a = read()
    for r in (record("A1", R36S.base, a), record("B", R36S.variants[0], a),
              record("B", R36S.variants[1], None, "not-open"), record("A2", R36S.base, a)):
        sb.save_record(path, r)
    path.write_text(path.read_text() + "{broken\n")
    records = sb.load_records(path)
    assert len(records) == 4 and records[0].sample == a
    rows = [dict(zip(sb.COLUMNS, r)) for r in sb.report_rows(records)]
    assert [r["variante"] for r in rows] == ["base", "gpu-520", "disc-cue"]
    assert rows[0]["acima de 80%"] == "sim" and rows[0]["quadros do jogo/s"] == "30.0"
    assert rows[2]["velocidade"] == "-" and rows[2]["observação"] == "não abriu"
    assert "| 0.0% |" not in sb.report(records)


def test_one_a_run_without_a_number_gives_none_not_the_other():
    a = read()
    ref = sb.both(a, sb.Sample())
    assert ref.speed is None and ref.sound_failures is None and ref.cores is None
    rows = sb.report_rows([record("A1", R36S.base, a)])
    assert rows[0][-1] == "medição incompleta"


def test_report_refuses_a_path():
    with pytest.raises(tuning.TuningError):
        sb.check_privacy(["/storage/roms"])


# --- privacy of the files ---------------------------------------------------------------

FILES = [*PLANS, REPO / "src/lume_tool/saturn_bench.py", REPO / "tests/device/saturn_ab.py",
         Path(__file__)]


def target_names() -> list[str]:
    """The names of the games the change targets, read from its own documents so that no name is
    written here (empty once the change is archived elsewhere)."""
    names = []
    for design in REPO.glob("openspec/changes/**/*saturn-emulator/design.md"):
        table = False
        for line in design.read_text(encoding="utf-8").splitlines():
            if line.startswith("| Jogo-alvo"):
                table = True
            elif table and line.startswith("| ") and not line.startswith("|---"):
                names.append(line.split("|")[1].strip())
            elif table and not line.startswith("|"):
                table = False
    return names


def test_no_game_name_in_the_files():
    names = target_names()
    words = {w.lower() for n in names for w in re.findall(r"[A-Za-z]{5,}", n)} - {"saturn"}
    for path in FILES:
        text = path.read_text(encoding="utf-8").lower()
        for name in names:
            assert name.lower() not in text, path.name
        for word in words:
            assert not re.search(rf"\b{word}\b", text), f"{path.name}: {word}"


@pytest.mark.parametrize("plan", PLANS, ids=lambda p: p.stem)
def test_no_disc_or_bios_path_in_the_plans(plan):
    text = plan.read_text(encoding="utf-8")
    assert not re.search(r"\.(chd|cue|bin|iso|m3u|ccd|mds)\b|/storage|/roms|\bbios\b", text, re.I)
