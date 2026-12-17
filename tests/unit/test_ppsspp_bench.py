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


def test_select_build_renames_a_link_over_the_binary(tmp_path):
    cmd = pb.select_build_command("1202")
    assert "/run/ppsspp-builds/PPSSPPSDL.1202" in cmd
    assert "ln -sfn /usr/lib/ppsspp-standalone/assets /run/ppsspp-builds/assets" in cmd
    assert cmd.endswith("mv -f /usr/lib/ppsspp-standalone/PPSSPPSDL.new "
                        "/usr/lib/ppsspp-standalone/PPSSPPSDL")
    import pytest
    with pytest.raises(ValueError):
        pb.select_build_command("x; rm -rf /")


def _fake_app(tmp_path, monkeypatch):
    app, builds = tmp_path / "app", tmp_path / "builds"
    (app / "assets").mkdir(parents=True)
    (app / "PPSSPPSDL").write_text("image")
    builds.mkdir()
    monkeypatch.setattr(pb, "APP_DIR", str(app))
    monkeypatch.setattr(pb, "BUILDS_DIR", str(builds))
    return app, builds


def _exe(path):
    path.write_text("#!/bin/sh\n")
    path.chmod(0o755)


def test_select_build_takes_a_version_folder_with_its_own_assets(tmp_path, monkeypatch):
    # psp-n64-portmaster 8.2: <tag>/PPSSPPSDL beside that version's assets
    import os
    import subprocess
    app, builds = _fake_app(tmp_path, monkeypatch)
    (builds / "154" / "assets").mkdir(parents=True)
    _exe(builds / "154" / "PPSSPPSDL")
    assert subprocess.run(["sh", "-c", pb.select_build_command("154")]).returncode == 0
    assert os.readlink(app / "PPSSPPSDL") == str(builds / "154" / "PPSSPPSDL")
    assert not (builds / "assets").exists(), "a version folder brings its own assets"


def test_select_build_keeps_the_flat_layout_with_the_image_assets(tmp_path, monkeypatch):
    import os
    import subprocess
    app, builds = _fake_app(tmp_path, monkeypatch)
    _exe(builds / "PPSSPPSDL.1171")
    assert subprocess.run(["sh", "-c", pb.select_build_command("1171")]).returncode == 0
    assert os.readlink(app / "PPSSPPSDL") == str(builds / "PPSSPPSDL.1171")
    assert os.readlink(builds / "assets") == str(app / "assets")


def test_select_build_fails_without_the_build_and_leaves_the_app(tmp_path, monkeypatch):
    import subprocess
    app, builds = _fake_app(tmp_path, monkeypatch)
    assert subprocess.run(["sh", "-c", pb.select_build_command("999")]).returncode != 0
    assert (app / "PPSSPPSDL").read_text() == "image"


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
