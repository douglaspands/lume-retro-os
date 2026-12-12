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
                 "render_cpu": 83.0, "vulkan_driver": True, "cpu_khz": 1296000,
                 "gpu_hz": 480000000}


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
