"""lume_tool.ppsspp_bench: the PPSSPP backend benchmark (psp-n64-portmaster 2.15)."""
import subprocess

from lume_tool import ppsspp_bench as pb


def test_bench_settings_pick_the_backend_and_draw_every_frame():
    assert pb.bench_settings("gl") == {"GraphicsBackend": "0 (OPENGL)", "FrameSkip": "0",
                                       "AutoFrameSkip": "False", "iShowStatusFlags": "0"}
    assert pb.bench_settings("vulkan")["GraphicsBackend"] == "3 (VULKAN)"


def test_set_ini_keys_replaces_and_adds_in_the_section():
    text = ("[General]\nFirstRun = False\n[Graphics]\nGraphicsBackend = 0 (OPENGL)\n"
            "FrameSkip = 2\n[Sound]\nExtraAudioBuffering = True\n")
    out = pb.set_ini_keys(text, {"GraphicsBackend": "3 (VULKAN)", "FrameSkip": "0",
                                 "iShowStatusFlags": "0"})
    assert out == ("[General]\nFirstRun = False\n[Graphics]\nGraphicsBackend = 3 (VULKAN)\n"
                   "FrameSkip = 0\niShowStatusFlags = 0\n[Sound]\nExtraAudioBuffering = True\n")
    # a file with no [Graphics] gets one
    assert pb.set_ini_keys("[General]\nA = 1\n", {"FrameSkip": "0"}) == (
        "[General]\nA = 1\n[Graphics]\nFrameSkip = 0\n")


def _sample(uptime, flips, emu, render, vulkan=0):
    return (f"alive 1\nuptime {uptime}\nflips {flips}\n"
            f"thread EmuThread {emu} + 0\nthread PPSSPPSDL {render // 2} + {render - render // 2}\n"
            f"thread SDLAudioP2 5 + 1\nvulkan {vulkan}\ncpu_khz 1296000\ngpu_hz 480000000\n")


def test_measure_gives_fps_and_thread_cpu():
    a = pb.parse_sample(_sample(100.0, 1000, 500, 800))
    b = pb.parse_sample(_sample(130.0, 1900, 1850, 3290, vulkan=2))
    m = pb.measure(a, b)
    assert m == {"alive": True, "seconds": 30.0, "fps": 30.0, "emu_cpu": 45.0,
                 "render_cpu": 83.0, "vulkan_driver": True, "renderer": "gl",
                 "cpu_khz": 1296000, "gpu_hz": 480000000}


def test_the_renderer_is_told_by_the_vulkan_render_thread_not_the_mapped_driver():
    """PPSSPP maps libvulkan at every start to test it (2026-12-13): only VulkanRenderMan says
    the Vulkan backend draws."""
    assert pb.renderer({"PPSSPPSDL": 1, "EmuThread": 2}) == "gl"
    assert pb.renderer({"PPSSPPSDL": 1, "VulkanRenderMan": 3}) == "vulkan"


def test_parse_sets():
    assert pb.parse_sets(["SoftwareSkinning=False", " HardwareTessellation = True"]) == {
        "SoftwareSkinning": "False", "HardwareTessellation": "True"}
    import pytest

    for bad in ("NoEquals", "bad key=1", "=1"):
        with pytest.raises(ValueError):
            pb.parse_sets([bad])


def test_the_overlay_keeps_the_backend_of_the_ini_and_stays_valid_sh(tmp_path):
    """On a copy of the real ppsspp-run: the line that sets GraphicsBackend from the board becomes
    `:`, nothing else changes, and the script still parses."""
    from pathlib import Path

    real = Path(__file__).resolve().parents[2] / "aports/lume-games/files/usr/libexec/lume/ppsspp-run"
    copy = tmp_path / "ppsspp-run"
    copy.write_text(real.read_text())
    cmd = (pb.KEEP_BACKEND_COMMAND.split(" && mount --bind")[0]
           .replace(pb.RUN_SCRIPT, str(real)).replace(pb.RUN_OVERLAY, str(copy))
           .split(" ; ", 1)[1].replace(f"cp {real} {copy} && ", ""))
    assert subprocess.run(["sh", "-c", cmd]).returncode == 0
    before, after = real.read_text().splitlines(), copy.read_text().splitlines()
    changed = [(a, b) for a, b in zip(before, after) if a != b]
    assert len(before) == len(after) and len(changed) == 1
    assert "GraphicsBackend = $backend" in changed[0][0] and changed[0][1].strip().startswith(":")


def test_the_overlay_can_give_the_app_a_state_file(tmp_path):
    """8.4, 2026-12-17: the system's load key did not reach 1.18.1/1.19.3; --state= reaches every
    version. On a copy of the real ppsspp-run: the app line gets the option, the script parses."""
    from pathlib import Path

    import pytest

    real = Path(__file__).resolve().parents[2] / "aports/lume-games/files/usr/libexec/lume/ppsspp-run"
    copy = tmp_path / "ppsspp-run"
    copy.write_text(real.read_text())
    state = "/storage/saves/psp/ppsspp/PSP/PPSSPP_STATE/X_1.00_0.ppst"
    cmd = (pb.keep_backend_command(state).split(" && mount --bind")[0]
           .replace(pb.RUN_SCRIPT, str(real)).replace(pb.RUN_OVERLAY, str(copy))
           .split(" ; ", 1)[1].replace(f"cp {real} {copy} && ", ""))
    assert subprocess.run(["sh", "-c", cmd]).returncode == 0
    changed = [(a, b) for a, b in zip(real.read_text().splitlines(), copy.read_text().splitlines())
               if a != b]
    assert len(changed) == 2
    assert changed[1][1] == f'set -- ./PPSSPPSDL --fullscreen --state={state} "$rom"'
    for bad in ("relative.ppst", "/a b.ppst", "/a';reboot;'.ppst"):
        with pytest.raises(ValueError):
            pb.keep_backend_command(bad)
    assert "--state=" not in pb.KEEP_BACKEND_COMMAND


def test_a_game_that_ended_is_not_measured():
    a = pb.parse_sample(_sample(1.0, 1, 1, 1))
    assert pb.measure(a, pb.parse_sample("alive 0\n")) == {"alive": False}


def test_the_sample_command_runs_on_a_console_without_the_app(tmp_path):
    # a POSIX sh; with no PPSSPPSDL running (a pidof that finds nothing) it only says so
    pidof = tmp_path / "pidof"
    pidof.write_text("#!/bin/sh\nexit 1\n")
    pidof.chmod(0o755)
    out = subprocess.run(["/bin/sh", "-c", pb.SAMPLE_COMMAND], capture_output=True, text=True,
                         env={"PATH": f"{tmp_path}:/usr/bin:/bin"})
    assert pb.parse_sample(out.stdout)["alive"] is False


def test_open_script_is_a_valid_device_script(tmp_path):
    from lume_tool import scripts

    p = tmp_path / "open.toml"
    p.write_text(pb.open_script(2))
    s = scripts.load(p)
    assert [st.type for st in s.steps] == ["home", "open_game", "sh"]


def test_the_table_has_no_game_name():
    rows = pb.table([{"game": 1, "backend": "gl", "result": pb.measure(
        pb.parse_sample(_sample(0.0, 0, 0, 0)), pb.parse_sample(_sample(10.0, 300, 500, 900)))},
                     {"game": 2, "build": "1202", "backend": "vulkan",
                      "result": {"alive": False}}])
    assert "| psp#1 | - | gl | 30.0 | 50.0 | 90.0 | 1296 | 480 |  |" in rows
    assert "| psp#2 | 1202 | vulkan | — |" in rows


def test_open_script_can_load_the_save_state(tmp_path):
    from lume_tool import scripts

    p = tmp_path / "open.toml"
    p.write_text(pb.open_script(3, load_after=20))
    s = scripts.load(p)
    assert [st.type for st in s.steps] == ["home", "open_game", "sh", "sh", "keys"]
    assert "fn+l1" in p.read_text()


def test_builds_take_turns_per_game():
    assert pb.plan([2], ["1204", "1202"], ["vulkan"], 2) == [
        (2, "1204", "vulkan"), (2, "1202", "vulkan"), (2, "1204", "vulkan"),
        (2, "1202", "vulkan")]
    assert pb.plan([1, 2], [None], ["gl", "vulkan"], 1) == [
        (1, None, "gl"), (1, None, "vulkan"), (2, None, "gl"), (2, None, "vulkan")]


def test_press_times():
    assert pb.press_times(90, 5) == 18
    assert pb.press_times(4, 5) == 0
    assert pb.press_times(90, 0) == 0


def test_select_build_refuses_a_bad_tag():
    import pytest
    with pytest.raises(ValueError):
        pb.select_build_command("x; rm -rf /")


def _fake_app(tmp_path, monkeypatch):
    app, builds = tmp_path / "app", tmp_path / "builds"
    (app / "assets").mkdir(parents=True)
    (app / "assets" / "of").write_text("image")
    (app / "PPSSPPSDL").write_text("image")
    builds.mkdir()
    monkeypatch.setattr(pb, "APP_DIR", str(app))
    monkeypatch.setattr(pb, "BUILDS_DIR", str(builds))
    monkeypatch.setattr(pb, "NOTES_DIR", str(tmp_path / "notes"))
    return app, builds


def _exe(path, text="build"):
    path.write_text(text)
    path.chmod(0o755)


def _console(tmp_path, script):
    """Runs `script` with real mounts in a mount space of its own; `sleep` is short, and PPSSPP is
    open while the file `open` exists."""
    import os
    import subprocess
    import pytest
    if subprocess.run(["unshare", "-rm", "true"], capture_output=True).returncode:
        pytest.skip("no private mount space here")
    stubs = tmp_path / "stubs"
    stubs.mkdir(exist_ok=True)
    _exe(stubs / "sleep", "#!/bin/sh\nexec /usr/bin/sleep 0.1\n")
    _exe(stubs / "pidof", f"#!/bin/sh\n[ -e {tmp_path}/open ]\n")
    r = subprocess.run(["unshare", "-rm", "sh", "-c", script], capture_output=True, text=True, timeout=20,
                       env={**os.environ, "PATH": f"{stubs}:{os.environ['PATH']}"})
    return r.stdout.split("\n")[:-1]


def _sub(command):
    return f"sh -c '{command.replace(chr(39), chr(39) + chr(92) + chr(39) * 2)}'"


def test_a_build_covers_the_app_and_the_image_file_comes_back(tmp_path, monkeypatch):
    app, builds = _fake_app(tmp_path, monkeypatch)
    _exe(builds / "PPSSPPSDL.1171")
    see = f"cat {app}/PPSSPPSDL; echo; cat {app}/assets/of; echo"
    assert _console(tmp_path, f"{_sub(pb.select_build_command('1171'))}; echo $?; {see}; "
                              f"{_sub(pb.select_build_command('1171'))}; grep -c {app} /proc/mounts; "
                              f"{_sub(pb.restore_build_command())}; {see}; grep -c {app} /proc/mounts") == [
        "0", "build", "image", "1", "image", "image", "image", "0"]
    assert not (app / "PPSSPPSDL").is_symlink()


def test_a_version_folder_brings_its_own_assets(tmp_path, monkeypatch):
    # psp-n64-portmaster 8.2: <tag>/PPSSPPSDL beside that version's assets
    app, builds = _fake_app(tmp_path, monkeypatch)
    (builds / "154" / "assets").mkdir(parents=True)
    (builds / "154" / "assets" / "of").write_text("154")
    _exe(builds / "154" / "PPSSPPSDL")
    see = f"cat {app}/PPSSPPSDL; echo; cat {app}/assets/of; echo"
    assert _console(tmp_path, f"{_sub(pb.select_build_command('154'))}; {see}; {_sub(pb.select_build_command('image'))}; "
                              f"echo $?; {see}") == ["build", "154", "0", "image", "image"]


def test_select_build_fails_without_the_build_and_leaves_the_app(tmp_path, monkeypatch):
    app, builds = _fake_app(tmp_path, monkeypatch)
    _exe(builds / "PPSSPPSDL.1171")
    assert _console(tmp_path, f"{_sub(pb.select_build_command('1171'))}; {_sub(pb.select_build_command('999'))}; echo $?; "
                              f"cat {app}/PPSSPPSDL; echo") == ["1", "image"]


def test_the_check_sees_a_link_and_a_changed_file(tmp_path, monkeypatch):
    app, builds = _fake_app(tmp_path, monkeypatch)
    _exe(builds / "PPSSPPSDL.1171")
    got = _console(tmp_path, f"{_sub(pb.select_build_command('1171'))}; {_sub(pb.restore_build_command())}; "
                             f"echo other > {app}/PPSSPPSDL; {_sub(pb.restore_build_command())}; "
                             f"ln -sf {builds}/PPSSPPSDL.1171 {app}/PPSSPPSDL; {_sub(pb.restore_build_command())}; "
                             f"{_sub(pb.select_build_command('1171'))}; echo $?")
    assert got == ["image", "the file is not the one of before the bench",
                   "a link of an old bench is in its place: restart the console", "1"]


def test_the_guard_puts_the_app_back_only_when_the_bench_is_gone_and_ppsspp_closed(tmp_path, monkeypatch):
    app, builds = _fake_app(tmp_path, monkeypatch)
    _exe(builds / "PPSSPPSDL.1171")
    see, wait = f"cat {app}/PPSSPPSDL; echo", "/usr/bin/sleep 0.6"
    old = f"touch -d '2 hours ago' {tmp_path}/notes/lease"
    assert _console(tmp_path, f"{_sub(pb.select_build_command('1171'))}; {wait}; {see}; touch {tmp_path}/open; {old}; {wait}; {see}; "
                              f"rm {tmp_path}/open; {wait}; {see}; {wait}; kill -0 $(cat {tmp_path}/notes/guard.pid) 2>/dev/null; echo $?") == [
        "build", "build", "image", "1"]


def test_restore_build_raises_without_the_proof(monkeypatch):
    import pytest
    monkeypatch.setattr(pb, "run_capture", lambda host, command: "image\n")
    pb.restore_build("h")
    monkeypatch.setattr(pb, "run_capture", lambda host, command: "the file is missing\n")
    with pytest.raises(pb.DevError, match="missing"):
        pb.restore_build("h")


def test_the_app_comes_back_even_when_ppsspp_does_not_close(tmp_path, monkeypatch):
    done = []

    def stuck(host):
        raise pb.DevError("did not close")

    monkeypatch.setattr(pb, "REPO_ROOT", tmp_path)
    monkeypatch.setattr(pb, "run_capture", lambda host, command: "")
    monkeypatch.setattr(pb, "run_one", lambda *a, **k: {"alive": False})
    monkeypatch.setattr(pb, "_close_app", stuck)
    monkeypatch.setattr(pb, "restore_build", done.append)
    assert pb.main(["--host", "h", "--games", "1", "--backends", "gl", "--builds", "1171"]) == 1
    assert done == ["h"]


def test_take_shots_names_each_capture_and_keeps_going_after_a_failure(tmp_path, monkeypatch):
    from lume_tool import dev

    calls = []

    def fake_shot(host, out):
        calls.append(out.name)
        if out.name == "shot2.png":
            raise dev.DevError("no screen")
        return 0

    monkeypatch.setattr(dev, "cmd_shot", fake_shot)
    monkeypatch.setattr(pb.time, "sleep", lambda s: None)
    got = pb.take_shots("10.55.0.1", tmp_path, 3, 5)
    assert calls == ["shot1.png", "shot2.png", "shot3.png"]
    assert got[0].endswith("shot1.png") and got[1].startswith("error:") and got[2].endswith("shot3.png")
