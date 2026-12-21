"""lume-gpu 4.13: shader pre-compilation on the console (lume_tool.gpu_precompile).

The trigger and the cancel are tested on the PC: the job script runs under the PC's sh with
fake replayers (shell scripts that record their arguments), and the console is a fake remote.
"""
from __future__ import annotations

import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool import gpu_corpus as gc
from lume_tool import gpu_precompile as gp
from lume_tool import shader_ttff

H = [f"{i:064x}" for i in range(1, 40)]


def _manifest(n_gles: int = 20, foz: dict | None = None) -> gc.Manifest:
    m = gc.Manifest()
    for i in range(n_gles):
        use = {"origin": "core", "class": "n64" if i % 2 else "ps1", "core": "core-a"}
        m.shaders[H[i]] = gc.Shader(H[i], "gles", ["vertex", "fragment"], [use])
    m.shaders[H[30]] = gc.Shader(H[30], "vulkan", ["fragment"], [{"origin": "ppsspp",
                                                                  "class": "psp"}])
    for h, (g, c) in (foz or {H[31]: (35, 3)}).items():
        m.foz[h] = gc.Foz(h, [H[30]], g, c, [{"origin": "ppsspp", "class": "psp"}])
    return m


# --- the environment and the plan ------------------------------------------------------------


def test_cache_env_is_the_one_of_lume_session():
    env = dict(gp.session_cache_env())
    assert env["MESA_SHADER_CACHE_DIR"] == "/storage/.cache/mesa" == shader_ttff.CACHE_DIR
    assert set(env) == {"MESA_SHADER_CACHE_DIR", "MESA_SHADER_CACHE_MAX_SIZE",
                        "MESA_DISK_CACHE_DATABASE", "MESA_DISK_CACHE_DATABASE_NUM_PARTS"}
    with pytest.raises(gp.PrecompileError):
        gp.session_cache_env("export FOO=1\n")


def test_plan_batches_gles_and_splits_databases_into_pipeline_ranges():
    plan = gp.make_plan(_manifest(), "r36s")
    gles = [s for s in plan.steps if s.kind == "gles"]
    vk = [s for s in plan.steps if s.kind == "vulkan"]
    assert [s.weight for s in gles] == [16, 4]
    assert [s.graphics for s in vk] == [(0, 16), (16, 32), (32, 35), (0, 0)]
    assert [s.compute for s in vk] == [(0, 0), (0, 0), (0, 0), (0, 3)]
    assert plan.total == 20 + 35 + 3
    assert plan.gles == sorted(H[:20]) and plan.databases == [H[31]]
    # the vulkan modules are replayed through their databases, never alone
    assert H[30] not in plan.gles


def test_plan_of_the_ga36_has_no_vulkan_and_the_selection_filters():
    assert all(s.kind == "gles" for s in gp.make_plan(_manifest(), "ga36").steps)
    n64 = gp.make_plan(_manifest(), "r36s", cls="n64")
    assert n64.databases == [] and len(n64.gles) == 10
    psp = gp.make_plan(_manifest(), "r36s", cls="psp")
    assert psp.gles == [] and psp.databases == [H[31]]
    assert gp.make_plan(_manifest(), "r36s", core="other").steps == []
    # the digest (the stamp's corpus) follows the selection
    assert n64.digest() != psp.digest() != gp.make_plan(_manifest(), "r36s").digest()
    assert n64.digest() == gp.make_plan(_manifest(), "r36s", cls="n64").digest()
    with pytest.raises(gp.PrecompileError):
        gp.make_plan(_manifest(), "vm")


# --- the job, run on the PC with fake replayers ----------------------------------------------


FAKE = """#!/bin/sh
echo "$(basename "$0") $*" >> {calls}
{extra}
exit {rc}
"""


def _job(tmp_path: Path, plan: gp.Plan, gles_extra: str = "", gles_rc: int = 0,
         fossilize: bool = True) -> tuple[subprocess.CompletedProcess, Path, Path]:
    base, state = tmp_path / "dev", tmp_path / "state"
    calls = tmp_path / "calls"
    arch = gp.BOARDS[plan.board].arch
    g = base / arch / "root" / gp.REPLAY_BIN
    g.parent.mkdir(parents=True)
    g.write_text(FAKE.format(calls=calls, extra=gles_extra, rc=gles_rc))
    g.chmod(0o755)
    f = tmp_path / "fossilize-replay"
    if fossilize:
        f.write_text(FAKE.format(calls=calls, extra="", rc=0))
        f.chmod(0o755)
    script = gp.job_script(plan, "26.1.6-r101", base=str(base), state=str(state), nice=0,
                           cache_env=[("MESA_SHADER_CACHE_DIR", str(tmp_path / "cache"))],
                           fossilize=str(f), game_check='[ -e "$S/game" ]')
    job = tmp_path / "job.sh"
    job.write_text(script)
    r = subprocess.run(["sh", str(job)], capture_output=True, text=True, timeout=60)
    return r, state, base


def _status(state: Path) -> gp.Status:
    return gp.parse_status((state / "status").read_text())


def test_the_game_check_reads_the_contract_state_or_the_old_path(tmp_path):
    check = gp.GAME_CHECK.replace("/run/lume", str(tmp_path))
    game = lambda: subprocess.run(["sh", "-c", check], capture_output=True, text=True)  # noqa: E731
    r = game()
    assert r.returncode != 0 and r.stderr == "", "no service: no game and no error"
    # an image from before lume-integration 3.2: power.state only
    (tmp_path / "power.state").write_text("console r36s\nscenario game\ncurrent game\n")
    assert game().returncode == 0
    # this build: power/state, and power.state a link to it
    (tmp_path / "power.state").unlink()
    (tmp_path / "power").mkdir()
    (tmp_path / "power/state").write_text("version 1\npid 1\nconsole r36s\nscenario menu\ncurrent menu\n")
    (tmp_path / "power.state").symlink_to("power/state")
    assert game().returncode != 0
    (tmp_path / "power/state").write_text("version 1\npid 1\nconsole r36s\nscenario game\ncurrent game\n")
    assert game().returncode == 0


def test_job_script_is_valid_posix_sh():
    script = gp.job_script(gp.make_plan(_manifest(), "r36s"), "26.1.6-r101")
    assert subprocess.run(["sh", "-n", "-c", script]).returncode == 0
    assert "export MESA_SHADER_CACHE_DIR=/storage/.cache/mesa" in script
    assert "export PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1" in script
    # a game is the power service's `game` scenario, never `pidof lume-run` (the session
    # supervisor, always running: no job ever started on the R36S, 2026-12-14)
    # its state of the channel contract, or the path of an image from before it (3.2)
    assert "grep -qxs 'scenario game' /run/lume/power/state /run/lume/power.state" in script
    assert "pidof lume-run" not in script
    assert "pidof lume-run" not in gp.facts_command()
    assert "scenario game" in gp.facts_command()
    ga36 = gp.job_script(gp.make_plan(_manifest(), "ga36"), "x")
    assert "export LIMA_DEBUG=precompile" in ga36 and '"$F"' not in ga36
    with pytest.raises(gp.PrecompileError):
        gp.job_script(gp.make_plan(_manifest(), "r36s", core="other"), "x")


def test_job_runs_every_step_with_progress_and_writes_the_stamp(tmp_path):
    plan = gp.make_plan(_manifest(), "r36s")
    r, state, base = _job(tmp_path, plan)
    assert r.returncode == gp.EXIT["done"], r.stderr
    st = _status(state)
    assert (st.state, st.done, st.total, st.errors) == ("done", plan.total, plan.total, 0)
    calls = (tmp_path / "calls").read_text().splitlines()
    assert len(calls) == len(plan.steps)
    assert calls[0].startswith("gles-shader-replay ") and calls[0].count(".shader_test") == 16
    corpus = f"{base}/corpus-r36s"
    assert calls[2] == (f"fossilize-replay --num-threads 4 --graphics-pipeline-range 0 16 "
                        f"--compute-pipeline-range 0 0 {corpus}/vulkan/{H[31]}.foz")
    assert calls[-1].endswith(f"--graphics-pipeline-range 0 0 --compute-pipeline-range 0 3 "
                              f"{corpus}/vulkan/{H[31]}.foz")
    assert (base / "stamp-r36s").read_text() == gp.stamp_text("26.1.6-r101", plan)
    assert not (state / "pid").exists() and (tmp_path / "cache").is_dir()


def test_cancel_stops_after_the_step_in_flight(tmp_path):
    plan = gp.make_plan(_manifest(), "r36s")
    # the first replayer call asks for the cancel (as `lume gpu precompile cancel` would)
    r, state, base = _job(tmp_path, plan, gles_extra=f'touch {tmp_path}/state/cancel')
    assert r.returncode == gp.EXIT["cancelled"]
    st = _status(state)
    assert (st.state, st.done) == ("cancelled", plan.steps[0].weight)
    assert len((tmp_path / "calls").read_text().splitlines()) == 1
    assert not (base / "stamp-r36s").exists()       # an incomplete run leaves no stamp
    assert not (state / "pid").exists() and not (state / "cancel").exists()


def test_a_game_starting_interrupts_the_job(tmp_path):
    plan = gp.make_plan(_manifest(), "ga36")
    r, state, base = _job(tmp_path, plan, gles_extra=f'touch {tmp_path}/state/game')
    assert r.returncode == gp.EXIT["interrupted"]
    assert _status(state).state == "interrupted"
    assert not (base / "stamp-ga36").exists()


def test_failed_steps_are_counted_and_the_run_goes_on(tmp_path):
    plan = gp.make_plan(_manifest(), "ga36")
    r, state, _ = _job(tmp_path, plan, gles_rc=1)
    assert r.returncode == 0
    st = _status(state)
    assert (st.state, st.done, st.errors) == ("done", 20, 2)


def test_job_without_its_replayer_fails_at_once(tmp_path):
    plan = gp.make_plan(_manifest(), "r36s")
    r, state, _ = _job(tmp_path, plan, fossilize=False)
    assert r.returncode == gp.EXIT["failed"]
    assert _status(state).state == "failed"
    assert not (tmp_path / "calls").exists()


# --- the trigger -----------------------------------------------------------------------------


def _facts(**kw) -> gp.Facts:
    f = dict(board="r36s", uptime_s=3600, game=False, running=False, battery="Discharging",
             mesa="26.1.6-r101", stamp={}, replayer=True, fossilize=True)
    f.update(kw)
    return gp.Facts(**f)


def test_demand_runs_unless_a_game_or_a_job_runs_or_a_tool_is_missing():
    plan = gp.make_plan(_manifest(), "r36s")
    assert gp.decide(_facts(), plan) is None
    assert "game" in gp.decide(_facts(game=True), plan)
    assert "already running" in gp.decide(_facts(running=True), plan)
    assert "install" in gp.decide(_facts(replayer=False), plan)
    assert "layer-install" in gp.decide(_facts(fossilize=False), plan)
    assert "ga36" in gp.decide(_facts(board="ga36"), plan)
    # a GLES-only selection does not need Fossilize
    assert gp.decide(_facts(fossilize=False), gp.make_plan(_manifest(), "r36s", cls="n64")) is None
    # demand ignores the battery, the uptime and the stamp
    stamp = {"mesa": "26.1.6-r101", "corpus": plan.digest()}
    assert gp.decide(_facts(uptime_s=30, stamp=stamp), plan) is None


def test_idle_needs_charging_distance_from_boot_and_a_change():
    plan = gp.make_plan(_manifest(), "r36s")
    stamp = {"mesa": "26.1.6-r101", "corpus": plan.digest()}
    ok = dict(battery="Charging")
    assert gp.decide(_facts(**ok), plan, "idle") is None                # never ran
    assert "charging" in gp.decide(_facts(), plan, "idle")
    assert gp.decide(_facts(battery="Full"), plan, "idle") is None
    assert "up for" in gp.decide(_facts(uptime_s=gp.IDLE_MIN_UPTIME_S - 1, **ok), plan, "idle")
    assert "nothing changed" in gp.decide(_facts(stamp=stamp, **ok), plan, "idle")
    # a new Mesa, or a new corpus (a new core's capture), makes it stale
    assert gp.decide(_facts(stamp={**stamp, "mesa": "26.1.5-r100"}, **ok), plan, "idle") is None
    assert gp.decide(_facts(stamp={**stamp, "corpus": "0" * 64}, **ok), plan, "idle") is None
    assert "game" in gp.decide(_facts(game=True, **ok), plan, "idle")
    with pytest.raises(gp.PrecompileError):
        gp.decide(_facts(), plan, "boot")


def test_facts_from_the_console():
    text = "\n".join(["board=r36s", "uptime=1234", "game=0", "running=1",
                      "battery=Charging", "mesa=26.1.6-r101", "stamp.mesa=26.1.6-r100",
                      "stamp.corpus=abc", "replayer.aarch64=1", "fossilize=1", ""])
    f = gp.parse_facts(text)
    assert (f.board, f.uptime_s, f.game, f.running, f.battery, f.mesa) == (
        "r36s", 1234, False, True, "Charging", "26.1.6-r101")
    assert f.stamp == {"mesa": "26.1.6-r100", "corpus": "abc"} and f.replayer and f.fossilize
    # the GA36 looks at its own arch
    assert not gp.parse_facts("board=ga36\nreplayer.aarch64=1\n").replayer
    with pytest.raises(gp.PrecompileError):
        gp.parse_facts("board=\n")


@pytest.mark.parametrize("cmd", [gp.facts_command(), gp.status_command(), gp.cancel_command()])
def test_console_commands_are_valid_posix_sh(cmd):
    assert subprocess.run(["sh", "-n", "-c", cmd]).returncode == 0


def test_facts_command_runs_on_a_plain_system():
    """On the PC (no /etc/lume/board, no lume-run) the command still ends and parses up to the
    board check."""
    r = subprocess.run(["sh", "-c", gp.facts_command(base="/nonexistent", state="/nonexistent")],
                       capture_output=True, text=True, timeout=30)
    assert r.returncode == 0 and "board=" in r.stdout and "game=" in r.stdout


def test_status_reading():
    assert gp.parse_status("").state == "none"
    run = "state=running\ndone=5\ntotal=20\nerrors=1\nstarted=1\nupdated=2\n"
    st = gp.parse_status(run + "alive=1\n")
    assert (st.state, st.percent, st.errors) == ("running", 25, 1)
    assert "25% (5/20)" in st.line()
    assert gp.parse_status(run).state == "lost"         # running, but the job is gone
    with pytest.raises(gp.PrecompileError):
        gp.parse_status("state=weird\n")


# --- the PC side, with a fake console --------------------------------------------------------


class _Remote:
    def __init__(self, facts: str = "board=ga36\nuptime=900\ngame=0\nrunning=0\n"
                                    "mesa=26.1.6-r101\nreplayer.armv7=1\n", statuses=()):
        self.facts, self.statuses, self.calls, self.stdin = facts, list(statuses), [], {}

    def run(self, cmd, stdin=None):
        self.calls.append(cmd)
        if stdin is not None:
            self.stdin[cmd] = Path(stdin).read_bytes()
        if cmd.startswith("b=$(cat /etc/lume/board"):
            return self.facts
        if cmd.startswith("cat /run/lume/gpu-precompile/status"):
            return self.statuses.pop(0) if self.statuses else "state=done\n"
        if cmd.startswith("p=$(cat /run/lume/gpu-precompile/pid"):
            return "asked\n"
        return ""


def _store(tmp_path: Path, m: gc.Manifest) -> Path:
    store = tmp_path / "store"
    (store / "gles").mkdir(parents=True)
    (store / "vulkan").mkdir()
    for h, s in m.shaders.items():
        if s.api == "gles":
            (store / "gles" / f"{h}.shader_test").write_text("[require]\nGLSL ES >= 1.00\n")
    for h in m.foz:
        (store / "vulkan" / f"{h}.foz").write_bytes(b"foz")
    return store


def test_start_sends_the_corpus_and_the_job_then_detaches(tmp_path):
    m = _manifest()
    plan = gp.make_plan(m, "ga36")
    r = _Remote()
    why = gp.start(r, plan, _store(tmp_path, m), scratch=tmp_path / "scratch",
                   cache_env=[("MESA_SHADER_CACHE_DIR", "/storage/.cache/mesa")], out=lambda *_: None)
    assert why is None
    send = next(c for c in r.calls if "tar -xof - -C /storage/.lume-gpu/precompile/corpus-ga36" in c)
    assert send.startswith("rm -rf /storage/.lume-gpu/precompile/corpus-ga36")
    with tarfile.open(tmp_path / "scratch" / "corpus-ga36.tar") as tf:
        assert sorted(tf.getnames()) == sorted(f"gles/{h}.shader_test" for h in plan.gles)
    job = next(v for c, v in r.stdin.items() if "job-ga36.sh" in c).decode()
    assert "LIMA_DEBUG=precompile" in job and "mesa=26.1.6-r101" in job
    assert r.calls[-1] == "nohup sh /storage/.lume-gpu/precompile/job-ga36.sh </dev/null >/dev/null 2>&1 &"


def test_start_refused_sends_nothing(tmp_path):
    m = _manifest()
    r = _Remote(facts="board=ga36\ngame=1\nreplayer.armv7=1\n")
    why = gp.start(r, gp.make_plan(m, "ga36"), _store(tmp_path, m), scratch=tmp_path)
    assert "game" in why and len(r.calls) == 1


def test_corpus_tar_caps_the_vulkan_databases_and_needs_every_file(tmp_path, monkeypatch):
    from lume_tool import gpu_foz

    m = _manifest()
    plan = gp.make_plan(m, "r36s")
    store = _store(tmp_path, m)
    monkeypatch.setattr(gpu_foz, "cap_api_version", lambda data, v: data + b"-capped-%d" % v)
    out = gp.corpus_tar(plan, store, tmp_path / "c.tar", (1, 0))
    with tarfile.open(out) as tf:
        assert tf.extractfile(f"vulkan/{H[31]}.foz").read() == b"foz-capped-%d" % (1 << 22)
    (store / "gles" / f"{H[0]}.shader_test").unlink()
    with pytest.raises(gp.PrecompileError, match="1 corpus files"):
        gp.corpus_tar(plan, store, tmp_path / "c.tar", (1, 0))


def test_wait_prints_progress_and_ctrl_c_cancels_once():
    run = "state=running\ndone={}\ntotal=20\nerrors=0\nalive=1\n"
    r = _Remote(statuses=[run.format(0), run.format(8), "state=cancelled\ndone=8\ntotal=20\n"])
    lines, cancels = [], []
    sleeps = iter([KeyboardInterrupt, None, None])

    def sleep(_):
        e = next(sleeps)
        if e:
            raise e()

    st = gp.wait(r, out=lines.append, sleep=sleep, on_interrupt=lambda: cancels.append(1))
    assert st.state == "cancelled" and cancels == [1]
    assert any("0% (0/20)" in ln for ln in lines) and any("40% (8/20)" in ln for ln in lines)
    assert any(ln.startswith("cancelling") for ln in lines)


def test_wait_gives_a_just_started_job_time_to_write_its_status():
    # R36S, 2026-12-14: the wait read "no run" right after the start and gave up, while the job
    # then replayed all 89 units in 7 s
    run = "state=running\ndone=3\ntotal=89\nerrors=0\nalive=1\n"
    r = _Remote(statuses=["", "", run, "state=done\ndone=89\ntotal=89\nerrors=0\n"])
    lines = []
    st = gp.wait(r, out=lines.append, sleep=lambda _: None, poll=2.0)
    assert st.state == "done" and st.done == 89
    assert not any("no run" in ln for ln in lines)
    # a job that never writes anything ends as "none" once the grace is over
    r = _Remote(statuses=[""] * 40)
    st = gp.wait(r, out=lambda *_: None, sleep=lambda _: None, poll=2.0, start_grace=6.0)
    assert st.state == "none"


def test_cancel_asks_the_running_job():
    r = _Remote()
    assert gp.cancel(r)
    assert "touch /run/lume/gpu-precompile/cancel" in r.calls[0]


def test_cli_plan_and_parser(tmp_path, capsys):
    import argparse

    m = _manifest()
    path = tmp_path / "manifest.toml"
    gc.save_manifest(path, m)
    ap = argparse.ArgumentParser()
    gc.add_parser(ap.add_subparsers(dest="command"))
    args = ap.parse_args(["gpu", "precompile", "plan", "--board", "r36s", "--manifest", str(path)])
    assert gc.main_gpu(args) == 0
    assert "20 GLES shaders, 1 Fossilize databases" in capsys.readouterr().out
    args = ap.parse_args(["gpu", "precompile", "run", "--when", "idle"])
    assert args.when == "idle" and args.nice == gp.DEFAULT_NICE


def test_the_replayer_stays_out_of_every_image():
    from lume_tool.packages import is_test_only
    from lume_tool.paths import REPO_ROOT

    apkbuild = REPO_ROOT / "aports" / gp.REPLAY_PACKAGE / "APKBUILD"
    assert is_test_only(apkbuild)
    image = (REPO_ROOT / "rootfs/packages.txt").read_text()
    assert gp.REPLAY_PACKAGE not in image
    text = apkbuild.read_text()
    assert 'arch="armv7 aarch64"' in text
    assert {b.arch for b in gp.BOARDS.values()} == {"armv7", "aarch64"}
