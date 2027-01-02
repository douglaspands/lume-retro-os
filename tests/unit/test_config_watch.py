"""tests/device/config_watch.py, and that the benches leave the user's configuration as it is."""

import io
import os
import subprocess
import sys
import tarfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/device"))

import config_watch as cw  # noqa: E402
import driver_ab  # noqa: E402
import open_loop  # noqa: E402

CFG = b'a = "1"\nvideo_vsync = "true"\n'
FRONTEND = ROOT / "aports/lume-core/files/usr/libexec/lume/frontends/retroarch"
GAME = "/storage/roms/psx/game.chd"


def both(cfg: bytes = CFG, **more: bytes) -> dict[str, bytes]:
    out = {f"{cw.RAM}/retroarch.cfg": cfg, f"{cw.CARD}/retroarch.cfg": cfg}
    return {**out, **{k.replace("__", "/"): v for k, v in more.items()}}


def test_same_and_other_order():
    assert cw.compare(both(), both(b'video_vsync = "true"\na = "1"\n')) == []


def test_a_key_of_the_test_is_told_without_its_value():
    said = cw.compare(both(), both(CFG + b'fps_show = "secret"\n'))
    assert said == ["in RAM: retroarch.cfg: fps_show", "on the card: retroarch.cfg: fps_show"]


def test_a_number_that_retroarch_rounded_is_the_same():
    assert cw.compare(both(b'r = "59.021553"\n'), both(b'r = "59.021554"\n')) == []
    assert cw.compare(both(b'r = "59.02"\n'), both(b'r = "59.03"\n'))
    assert cw.compare(both(b'r = "0"\n'), both(b'r = "1"\n')) and cw.compare(both(b'r = "a"\n'), both(b'r = "1"\n'))


def test_only_on_one_side():
    after = both()
    after[f"{cw.CARD}/retroarch.cfg"] = b'a = "2"\nvideo_vsync = "true"\n'
    assert cw.compare(both(), after) == ["on the card: retroarch.cfg: a",
                                         "RAM and the card are not the same any more: retroarch.cfg: a"]


def test_a_difference_of_before_is_not_of_the_test():
    before = both()
    before[f"{cw.CARD}/retroarch.cfg"] = b'a = "0"\n'
    assert cw.compare(before, dict(before)) == []


def test_values_still_to_be_given_back_after_a_crash():
    after = both(b'a = "9"\nvideo_vsync = "true"\nslot = "4"\n')
    after[cw.RESTORE] = b'a = "1"\n#unset slot\n'
    assert cw.compare(both(), after) == []


def test_the_name_of_a_game_is_not_told():
    after = both()
    after[f"{cw.RAM}/config/Core/Some Game.opt"] = b'x = "1"\n'
    after[f"{cw.RAM}/config/Core/Core.opt"] = b'x = "1"\n'
    said = "\n".join(cw.compare(both(), after))
    assert "Some Game" not in said and "a file of a game or of a folder: new" in said and "Core/Core.opt: new" in said


def test_no_configuration_and_extra():
    assert "in RAM: no configuration found" in cw.compare(both(), {})
    assert cw.compare(both(), {**both(), cw.EXTRA: b""}) == ["the extra configuration of the tests is not the one of the start"]


def pack(found: dict[str, bytes]) -> bytes:
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w") as tar:
        for name, data in found.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    return out.getvalue()


def test_the_logs_are_left_out():
    assert set(cw.files(pack(both(**{f"{cw.RAM}/logs/x.log": b"1"})))) == set(both())


def console(tmp_path: Path):
    """The command of the console, on a folder of the PC."""
    for name, data in both().items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_bytes(data)
    return lambda cmd: ["sh", "-c", cmd.replace("cd / ;", f"cd {tmp_path} ;").replace("sleep 4", "true")]


def test_from_the_start_to_the_end(tmp_path, capsys):
    argv = console(tmp_path / "console")
    watch = cw.ConfigWatch(argv, "ga36", tmp_path / "kept")
    assert cw.files(watch.kept.read_bytes()) == both() and str(watch.kept) in capsys.readouterr().out
    assert watch.end()
    (tmp_path / "console" / cw.CARD / "retroarch.cfg").write_bytes(CFG + b'fps_show = "true"\n')
    assert not watch.end() and "fps_show" in capsys.readouterr().out
    assert watch.end(playing=True) and "compare the configuration later" in capsys.readouterr().out


def test_nothing_starts_without_the_copy(tmp_path):
    argv = console(tmp_path / "console")
    (tmp_path / "console" / cw.CARD / "retroarch.cfg").unlink()
    with pytest.raises(RuntimeError, match="nothing was done"):
        cw.ConfigWatch(argv, "ga36", tmp_path / "kept")


# The emulator as RetroArch does it: the last --config is the one it reads and saves on exit.
EMULATOR = """#!/bin/sh
prev= ; for a in "$@" ; do [ "$prev" = --config ] && cfg=$a ; prev=$a ; done
echo "$cfg" > {seen}
echo 'saved_by_the_test = "1"' >> "$cfg"
exit {code}
"""


@pytest.mark.parametrize("code", [0, 139])
@pytest.mark.parametrize("bench", ["driver_ab", "open_loop"])
def test_the_benches_write_only_their_copy(tmp_path, bench, code):
    """The frontend of the image, the start script of the bench and an emulator that saves its configuration."""
    work, seen, bin_, home = (tmp_path / x for x in ("work", "seen", "bin", "home"))
    for folder in (work / "bin-A", bin_, home, tmp_path / "card"):
        folder.mkdir(parents=True)
    keys = {"savefile_directory": f"{work}/saves", "test_key": "1"}
    if bench == "driver_ab":
        text = driver_ab.start_script("A", keys, False)
    else:
        text = open_loop.launch_script("A", keys)
        (work / "mine").write_text("game.chd\n")
    text = text.replace(driver_ab.WORK, str(work)).replace(f"export LD_PRELOAD={work}/crash_note.so\n", "")
    for path, content in ((bin_ / "retroarch", text), (work / "bin-A/retroarch", EMULATOR.format(seen=seen, code=code))):
        path.write_text(content)
        path.chmod(0o755)
    env = {**os.environ, "HOME": str(home), "XDG_RUNTIME_DIR": str(tmp_path), "PATH": f"{bin_}:{os.environ['PATH']}",
           "LUME_SHARE": str(ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume"), "LUME_LAUNCHER": "1",
           "LUME_EXTRA_CFG": str(tmp_path / "none"), "LUME_RESTORE": str(tmp_path / "card/restore.cfg"),
           "LUME_FACTORY_APPLIED": str(tmp_path / "card/applied"), "LUME_SETTINGS": str(tmp_path / "none")}
    cfg = home / ".config/retroarch/retroarch.cfg"

    def run(*more: str) -> int:
        return subprocess.run(["sh", str(FRONTEND), *more, "-L", "/usr/lib/libretro/pcsx_rearmed_lume_libretro.so", GAME],
                              env=env, check=False).returncode

    subprocess.run(["sh", str(FRONTEND)], env={**env, "LUME_MERGE_ONLY": "1"}, check=True)
    before = cw.keys(cfg.read_bytes())
    assert run("--lume-set", "aspect_ratio_index=22") == code
    assert seen.read_text().strip() == f"{work}/config.cfg"
    assert "saved_by_the_test" in (work / "config.cfg").read_text() and "test_key" in (work / "config.cfg").read_text()
    after = cw.keys(cfg.read_bytes())
    # the keys the frontend itself gives every game opened by the launcher
    allowed = {"menu_show_load_content_animation", "quit_press_twice", "lume_language_from_launcher"}
    assert {k for k in before.keys() | after.keys() if before.get(k) != after.get(k)} <= allowed
    assert not (tmp_path / "card/restore.cfg").exists()
