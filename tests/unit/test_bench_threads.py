"""lume bench threads (lume-gpu 5.14, D16): per-core and per-thread load, and the inventory."""

import re
from pathlib import Path

import pytest

from lume_tool import bench_formats as bf
from lume_tool import bench_threads as bt

ROOT = Path(__file__).resolve().parents[2]
CFG = ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume"


def _task(tid: int, comm: str, utime: int, stime: int, cpu: int) -> str:
    # fields 3..52 after the comm; utime=14, stime=15, processor=39 (1-based)
    rest = ["S"] + ["0"] * 49
    rest[11], rest[12], rest[36] = str(utime), str(stime), str(cpu)
    return f"{tid} ({comm}) " + " ".join(rest)


def _cpu(name: str, user: int, idle: int) -> str:
    return f"{name} {user} 0 0 {idle} 0 0 0 0 0 0"


def _dump(uptime: float, cpus: list[tuple[int, int]], tasks: list[str], idx: int) -> str:
    total_user = sum(u for u, _ in cpus)
    total_idle = sum(i for _, i in cpus)
    lines = [f"{bt.MARK} sample {idx} {uptime}", _cpu("cpu", total_user, total_idle)]
    lines += [_cpu(f"cpu{i}", u, i_) for i, (u, i_) in enumerate(cpus)]
    lines.append(f"{bt.MARK} tasks")
    lines += tasks
    return "\n".join(lines)


def _two_samples() -> str:
    # 4 cores, 1000 ticks per core between the samples; core 0 busy 90%, core 3 idle
    a = _dump(100.0, [(0, 0)] * 4,
              [_task(10, "retroarch", 100, 0, 0), _task(11, "RetroArch video", 0, 0, 1),
               _task(12, "alsa (thread)", 0, 0, 2), _task(13, "short lived", 5, 0, 1)], 0)
    b = _dump(110.0, [(900, 100), (300, 700), (50, 950), (0, 1000)],
              [_task(10, "retroarch", 950, 0, 0), _task(11, "RetroArch video", 200, 50, 1),
               _task(12, "alsa (thread)", 40, 0, 2), _task(14, "born later", 10, 0, 3)], 1)
    return a + "\n" + b + f"\n{bt.MARK} end\n"


def test_per_core_and_per_thread_load():
    a, b = bt.parse_samples(_two_samples())
    res = bt.analyse(a, b)
    assert res.seconds == 10.0
    assert res.cores == [90.0, 30.0, 5.0, 0.0]  # the idle core reads 0
    by = {t.name: t for t in res.threads}
    assert by["retroarch"].pct == 85.0 and by["retroarch"].cpu == 0
    assert by["RetroArch video"].pct == 25.0 and by["RetroArch video"].cpu == 1
    # a comm with spaces and parentheses is parsed whole, then cleaned
    assert by["alsa _thread_"].pct == 4.0
    # first in the list: the heaviest thread
    assert res.threads[0].name == "retroarch"


def test_thread_that_ends_between_samples_and_one_that_starts():
    a, b = bt.parse_samples(_two_samples())
    res = bt.analyse(a, b)
    by = {t.name: t for t in res.threads}
    assert by["short lived"].state == "ended" and by["short lived"].pct == 0.0
    # a thread only in the second sample has no baseline: not reported
    assert "born later" not in by


def test_no_game_running():
    with pytest.raises(bt.ThreadsError, match="no game"):
        bt.parse_samples(f"{bt.MARK} nogame\n")


def test_task_stat_with_bad_lines():
    assert bt.parse_task_stat("garbage") is None
    assert bt.parse_task_stat("12 (x) S 1 2") is None  # too short
    assert bt.parse_task_stat(_task(7, "a) (b", 3, 4, 2)) == (7, "a) (b", 7, 2)


def test_record_has_no_names_and_freezes_the_format():
    res = bt.analyse(*bt.parse_samples(_two_samples()))
    rec = bt.build_record("ga36", res)
    assert rec["kind"] == "thread-load" and rec["schema_version"] == bf.SCHEMA_VERSION
    assert set(rec) == {"schema_version", "kind", "console", "seconds", "cores_pct", "threads"}
    assert set(rec["threads"][0]) == {"thread", "pct_of_one_core", "cpu", "state"}
    # a thread name that looks like a ROM file is refused by the no-names rule
    res.threads[0].name = "game.sfc"
    with pytest.raises(bf.FormatError):
        bt.build_record("ga36", res)


def test_clean_name_keeps_only_safe_characters():
    assert bt.clean_name("Emu Thread") == "Emu Thread"
    assert bt.clean_name("a\tbéc") == "a_b_c"
    assert len(bt.clean_name("x" * 40)) == 15


def test_console_script_only_reads_proc():
    script = bt.sample_script(5)
    assert "sleep 5" in script
    assert "game_pid retroarch PPSSPPSDL" in script
    assert "cmdline" not in script  # the command line carries the ROM path
    for bad in (">", "rm ", "mkdir", "tee", "echo 1"):
        body = script.replace(f'echo "{bt.MARK}', "")
        assert bad not in body.replace("2>/dev/null", ""), bad
    assert "pid=42" in bt.sample_script(1, 42)


def test_inventory_matches_what_the_image_ships():
    by = {(o.core, o.key): o for o in bt.THREAD_OPTIONS}
    ga36 = (CFG / "retroarch-ga36.cfg").read_text()
    r36s = (CFG / "retroarch-r36s.cfg").read_text()
    assert re.search(r'^video_threaded = "true"', ga36, re.M)
    assert re.search(r'^video_threaded = "true"', r36s, re.M)
    keys = (CFG / "retroarch-core.keys").read_text()
    assert not re.search(r"^\S+ video_threaded=", keys, re.M)       # every system, the PS1 too (10.6)
    assert "pcsx_rearmed" not in by[("retroarch", "video_threaded")].lume
    assert 'audio_driver = "alsathread"' in (CFG / "retroarch-lume.cfg").read_text()
    opt = (CFG / "factory/retroarch/config/Mupen64Plus-Next/Mupen64Plus-Next.opt").read_text()
    assert 'mupen64plus-ThreadedRenderer = "True"' in opt
    assert by[("mupen64plus_next", "mupen64plus-ThreadedRenderer")].lume.startswith("True")
    # every heavy core of the dynarec check has an inventory line
    from lume_tool import bench_dynarec
    cores = {o.core for o in bt.THREAD_OPTIONS}
    for e in bench_dynarec.TABLE:
        if e.core not in ("picodrive", "gpsp"):  # light cores: no thread option to list
            assert e.core in cores, e.core


def test_inventory_markdown_has_every_option():
    md = bt.inventory_markdown()
    for o in bt.THREAD_OPTIONS:
        assert o.core in md and o.key.strip("()") in md


def test_threads_doc_is_up_to_date():
    doc = ROOT / "docs/benchmark/threads.md"
    assert doc.read_text(encoding="utf-8") == bt.inventory_markdown(), \
        "run: lume bench threads --inventory"
