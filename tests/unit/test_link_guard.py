"""tests/device/link_guard.py: a match plays on copies in RAM, and the games of the user run as always."""
import os
import struct
import subprocess
import sys
import time
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "tests/device"))

import link_guard  # noqa: E402
import link_match  # noqa: E402
import link_suite  # noqa: E402

FRONTEND = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/frontends/retroarch"
SHARE = REPO_ROOT / "aports/lume-retroarch-cfg/files/usr/share/lume"
# what it was given, then what RetroArch does with it: writes the settings back
FAKE = """#!/bin/sh
cfg= ; prev=
for a in "$@" ; do [ "$prev" = --config ] && cfg=$a ; prev=$a ; done
echo "args=$*"
echo "cfg=$cfg"
grep -E '^(savefile|savestate|rgui_config|input_remapping)_directory|^run_ahead_enabled|^netplay_public' "$cfg"
echo 'left_by_the_game = "true"' >> "$cfg"
"""
GAME = "Some 'Quoted' Game (USA).sfc"


@pytest.fixture
def console(tmp_path, monkeypatch):
    """A Console whose shell is this PC's: a card, the RetroArch settings and the real frontend script."""
    root = tmp_path / "root"
    ra = root / "home/.config/retroarch"
    (ra / "config/Some Core").mkdir(parents=True)
    (ra / "retroarch.cfg").write_text('mine = "1"\nrun_ahead_enabled = "true"\n')
    (ra / "config/Some Core/Some Core.opt").write_text('a = "1"\n')
    for folder in ("card/saves/snes", "card/states/snes", "bin", "run"):
        (root / folder).mkdir(parents=True)
    (root / "card/saves/snes" / GAME.replace(".sfc", ".srm")).write_text("before")
    (root / "card/saves/snes/Another.srm").write_text("another")
    for name, text in {"retroarch": FAKE, "chown": "#!/bin/sh\n", "umount": "#!/bin/sh\n",
                       "mount": f'#!/bin/sh\necho "$*" >> {root}/mounts\n'}.items():
        (root / "bin" / name).write_text(text)
        (root / "bin" / name).chmod(0o755)
    script = root / "frontend"
    script.write_text(FRONTEND.read_text())
    script.chmod(0o755)
    work = root / "work"
    for name, value in {"WORK": work, "SCRIPT": script, "RAM_CFG": ra / "retroarch.cfg", "OPTIONS": ra / "config",
                        "OPTIONS_COPY": work / "home/config", "EXTRA": root / "extra", "APPLIED": root / "card/applied"}.items():
        monkeypatch.setattr(link_match, name, str(value))
    env = {"PATH": f"{root}/bin:{os.environ['PATH']}", "HOME": str(root / "home"), "XDG_RUNTIME_DIR": str(root / "run"),
           "LUME_SHARE": str(SHARE), "BOARD_FILE": str(root / "board"), "LUME_RESTORE": str(root / "card/restore.cfg"),
           "LUME_FACTORY_APPLIED": str(root / "card/applied"), "LUME_EXTRA_CFG": str(root / "extra"),
           "LUME_SETTINGS": str(root / "card/settings.toml")}

    def run(argv):
        return subprocess.run(argv, env=env, capture_output=True, text=True, check=True).stdout

    c = object.__new__(link_match.Console)
    c.name, c.system, c.use_core, c.path, c.stem, c.pos = "R36S", "snes", None, f"snes/{GAME}", GAME.removesuffix(".sfc"), 1
    c.root, c.work, c.ra = root, work, ra
    c.sh = lambda cmd: run(["/bin/sh", "-c", cmd.replace("/storage2", f"{root}/card2").replace("/storage", f"{root}/card")
                           .replace(f"{root}/card/system", "/storage/system")])
    c._ssh = lambda cmd: ["/bin/sh", "-c", cmd]
    c.arch = lambda: "aarch64"
    c.in_game = lambda: False
    c.launch = lambda *args: run([str(work / "frontend"), *args])
    c._run = lambda toml: True
    return c


def _tree(folder: Path) -> dict:
    return {str(p.relative_to(folder)): p.read_bytes() for p in folder.rglob("*") if p.is_file()}


def test_a_match_plays_on_copies_and_leaves_the_card_and_the_settings_as_they_were(console, monkeypatch):
    c = console
    monkeypatch.chdir(c.root)
    (c.root / "cache/tmp").mkdir(parents=True)
    card, settings = _tree(c.root / "card"), _tree(c.ra)
    c.prepare("--host --port 55435 --nick R36S")
    assert (c.root / "mounts").read_text().split() == ["--bind", f"{c.work}/frontend", str(c.root / "frontend")]
    # the save of the game, and only it, in the folder RetroArch looks in
    assert _tree(c.work / "saves") == {f"snes/{c.stem}.srm": b"before"}
    assert c.open()
    # what the launcher gives: a game of card 2 even brings its own folders
    out = c.launch("--lume-set", "savefile_directory=/storage2/saves", "-L", "/x/some_libretro.so", f"/storage/roms/snes/{GAME}")
    assert "--verbose --host --port 55435 --nick R36S -L /x/some_libretro.so" in out
    assert f"cfg={c.work}/home/retroarch.cfg" in out
    for key, folder in {"savefile": "saves", "savestate": "states", "rgui_config": "home/config",
                        "input_remapping": "home/config/remaps"}.items():
        assert f'{key}_directory = "{c.work}/{folder}"' in out
    assert 'run_ahead_enabled = "false"' in out and 'netplay_public_announce = "false"' in out
    assert not (c.work / "user").exists() and not (c.work / "mine").exists()
    assert _tree(c.root / "card") == card and _tree(c.ra) == settings
    c.alone()
    c.restore()
    assert not c.work.exists() and _tree(c.root / "card") == card and _tree(c.ra) == settings


@pytest.mark.parametrize("mark", ["", "\n"])
def test_a_game_of_the_user_runs_as_always_and_stops_the_match(console, mark):
    c = console
    given = ("-L", "/x/some_libretro.so", f"/storage/roms/snes/{GAME}")
    c.prepare("--host --port 55435 --nick R36S")
    if mark:
        (c.work / "mine").write_text(mark)
    out = c.launch(*given)
    assert f"--verbose {' '.join(given)}" in out and "--host" not in out
    assert f"cfg={c.ra}/retroarch.cfg" in out
    assert 'savefile_directory = "/storage/saves"' in out and 'run_ahead_enabled = "true"' in out
    assert (c.work / "user").exists() and not (c.work / "mine").exists()
    with pytest.raises(link_match.SomebodyPlays, match="somebody opened a game"):
        c.alone()
    assert not c.ours()


def test_another_game_than_the_one_asked_for_does_not_start(console):
    c = console
    c.prepare("--host --port 55435 --nick R36S")
    (c.work / "mine").write_text("Another.sfc\n")
    with pytest.raises(subprocess.CalledProcessError) as e:
        c.launch("-L", "/x/some_libretro.so", f"/storage/roms/snes/{GAME}")
    assert not e.value.stdout
    assert not (c.work / "user").exists() and not (c.work / "mine").exists()
    with pytest.raises(link_match.WrongGame, match="another game"):
        c.alone()
    # the next opening, of the user, is as always
    assert "--host" not in c.launch("-L", "/x/some_libretro.so", f"/storage/roms/snes/{GAME}")


def test_the_mark_is_of_one_opening(console, monkeypatch):
    c = console
    monkeypatch.chdir(c.root)
    (c.root / "cache/tmp").mkdir(parents=True)
    c.prepare("")
    c.open()
    game = f"/storage/roms/snes/{GAME}"
    assert f"cfg={c.work}/home/" in c.launch(game)
    assert f"cfg={c.ra}/" in c.launch(game)


def test_the_core_options_go_into_the_copy(console):
    c = console
    c.prepare("")
    c.set_core_options("Some Core", ['a = "2"', 'b = "3"'])
    assert (c.ra / "config/Some Core/Some Core.opt").read_text() == 'a = "1"\n'
    text = (c.work / "home/config/Some Core/Some Core.opt").read_text()
    assert 'a = "2"' in text and 'b = "3"' in text and 'a = "1"' not in text


def test_an_open_game_is_never_closed(console):
    c = console
    c.in_game = lambda: True
    c._run = lambda toml: pytest.fail("it sent something to the console")
    assert "left alone" in c.go_home()
    assert c.close() is False
    with pytest.raises(link_match.SomebodyPlays):
        c.prepare("")
    assert not c.work.exists()


def test_a_frontend_script_with_another_shape_is_refused():
    with pytest.raises(SystemExit, match="keeps the configuration"):
        link_guard.in_ram("exec retroarch\n", "/w")
    with pytest.raises(SystemExit, match="starts RetroArch"):
        link_guard.in_ram("USER_CFG=$HOME/.config/retroarch/retroarch.cfg\n", "/w")


def test_a_button_of_a_person_stops_the_match_and_one_of_the_test_does_not(console, tmp_path):
    press = struct.pack("<QQHHi", 1, 0, 1, 0x130, 1)
    events = tmp_path / "events"
    events.write_bytes(press)
    for sending, stops in ((0, True), (1, False)):
        touch = link_guard.Touch(["cat", str(events)], 64)
        touch.sending = sending
        touch.start()
        touch.join(10)
        touch.ended = False      # a console's device has no end
        console.touch = touch
        if stops:
            with pytest.raises(link_match.SomebodyPlays, match="button"):
                console.alone()
        else:
            console.alone()
        touch.stop()
    touch.ended = True
    with pytest.raises(link_match.SomebodyPlays, match="watched"):
        console.alone()


def test_the_saves_of_the_cards_are_compared_by_size_and_time():
    before = link_guard.card_files("10 5 /storage/saves/a b.srm\n3 1 /storage2/states/c.state\n")
    assert before == {"/storage/saves/a b.srm": "10 5", "/storage2/states/c.state": "3 1"}
    assert link_guard.card_files("") == {}
    pets = [link_guard.card_files(f"9 {when} /storage/saves/tamagotchi/a.tama\n") for when in (5, 7)]
    assert pets[0] == pets[1] != {}


STATS = "[INFO] [Netplay] Lume stats: {} frames, {} rollbacks replaying {} frames in {} ms, stalled {} (latency 1, server 2, fast 0), input latency {}, frame 9000 us."


def test_the_game_frames_come_from_the_netplay_lines():
    lines = [STATS.format(120, 9, 9, 900, 90, 3), STATS.format(300, 10, 20, 200, 5, 2), "[Netplay] other",
             STATS.format(290, 0, 0, 0, 0, 1)]
    n = link_match.netplay_stats(lines)
    assert (n.fps, n.rollbacks, n.replay_ms, n.stalled, n.latency) == (59.0, 1.0, 20.0, 0.5, 1)
    assert link_match.netplay_stats(lines[:1]).fps == 24.0      # one line only: better than nothing
    assert link_match.netplay_stats(["[Netplay] Connected"]) is None
    assert link_suite._netplay(lines) == "59.0 fps, 20 ms/s again, 0.5 stalled/s, lat 1"
    assert link_suite._netplay([]) == "-"


def test_the_periods_without_sound_are_those_of_the_hold():
    assert link_match.audio_short("audio_short=12\n") == 12 and link_match.audio_short("") is None
    assert link_suite._sound((3, 8)) == "5"
    for unknown in ((None, 8), (3, None), (8, 3)):       # 8 -> 3: the game opened again
        assert link_suite._sound(unknown) == "-"


def test_the_suite_ends_when_somebody_plays(tmp_path, monkeypatch, capsys):
    config = tmp_path / "suite.toml"
    config.write_text("".join(f'[systems.{s}.{c}]\ngame = "x"\n' for s in ("nes", "snes") for c in ("r36s", "ga36")))
    played = []

    def match(args):
        played.append(args.system)
        raise link_match.SomebodyPlays("R36S: somebody opened a game")
    monkeypatch.setattr(link_match, "run_match", match)
    monkeypatch.setattr(link_suite, "nobody_watches", lambda: None)
    monkeypatch.setattr(link_suite, "suite_cards", lambda: {"10.0.0.1": {"a": "1 1"}})
    monkeypatch.setattr(link_suite, "card_state", lambda host: {"a": "1 1"})
    code = link_suite.main(["run", "--config", str(config), "--only", "nes", "--only", "snes",
                            "--report", str(tmp_path / "report.txt")])
    assert code == 1 and len(played) == 1
    assert "all as they were" in capsys.readouterr().out


@pytest.mark.parametrize("free, heat, error, note, why", [
    (60, 79, False, None, ""), (59, 50, False, None, "memory"), (900, 80, False, None, "heat"),
    (900, 50, True, None, "card"), (59, 80, False, "user", "heat"), (900, 80, False, "mine", "heat")])
def test_a_console_unwell_ends_the_match_and_never_a_game_of_the_user(tmp_path, free, heat, error, note, why):
    work, tools = tmp_path / "work", tmp_path / "bin"
    work.mkdir()
    tools.mkdir()
    if note:
        (work / note).write_text("")
    old = "[1.0] mmc1: error -110 whilst initialising SDIO card"       # there from the boot: not counted
    game = subprocess.Popen(["sleep", "30"])
    try:
        (tmp_path / "meminfo").write_text(f"MemTotal: 999999 kB\nMemAvailable: {free * 1024} kB\n")
        for n, t in enumerate((40000, heat * 1000)):
            (tmp_path / f"thermal_zone{n}").mkdir()
            (tmp_path / f"thermal_zone{n}/temp").write_text(f"{t}\n")
        new = "echo '[9.0] I/O error, dev mmcblk0, sector 8'" if error else ":"
        for name, text in {"pidof": f"echo {game.pid}",
                           "dmesg": f"echo '{old}' ; if [ -e {tmp_path}/asked ] ; then {new} ; fi ; : > {tmp_path}/asked"}.items():
            (tools / name).write_text(f"#!/bin/sh\n{text}\n")
            (tools / name).chmod(0o755)
        text = (link_guard.health_loop(str(work), 60).replace("/proc/meminfo", str(tmp_path / "meminfo"))
                .replace("/sys/class/thermal", str(tmp_path)).replace("7200", "1"))
        health = link_guard.Health(["sh", "-c", f"PATH={tools}:$PATH ; {text}"])
        health.start()
        health.join(10)
        health.stop()
        assert (health.lowest, health.hottest, health.why) == (free, heat, why)
        assert bool(health.trouble()) == (why != "memory")      # "": the loop of this test has an end
        if why and not note:
            assert game.wait(5) != 0
        else:
            assert game.poll() is None
    finally:
        game.kill()
        game.wait()


def test_heat_or_a_card_error_stops_all_and_little_memory_the_match_only(console):
    health = link_guard.Health(["true"])
    health.join(0) if health.ident else None
    health.stop()
    console.health = health
    health.ended = False
    console.alone()
    health.why = "memory"
    health.ended = True
    console.alone()
    for why, text in (("heat", "80 C"), ("card", "card error"), ("", "cannot be read")):
        health.why = why
        with pytest.raises(link_match.SomebodyPlays, match=text):
            console.alone()


def _gone(pid: int, seconds: float = 8) -> bool:
    """The process ends within `seconds` (a zombie has ended)."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            if Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] == "Z":
                return True
        except OSError:
            return True
        time.sleep(0.1)
    return False


def _alive(marker: str) -> list[int]:
    out = []
    for p in Path("/proc").glob("[0-9]*/cmdline"):
        try:
            text = p.read_bytes().decode(errors="replace")
        except OSError:
            continue
        if marker in text and int(p.parent.name) != os.getpid():
            out.append(int(p.parent.name))
    return out


@pytest.fixture
def watch(tmp_path, monkeypatch):
    """The two watchers as they run on a console, on a folder of the match and an endless gamepad."""
    monkeypatch.setattr(link_guard, "BEAT_LOST", 2)
    work, pad = tmp_path / "work", tmp_path / "event0"
    work.mkdir()
    os.mkfifo(pad)
    keep = os.open(pad, os.O_RDWR)
    (tmp_path / "thermal_zone0").mkdir()
    (tmp_path / "thermal_zone0/temp").write_text("40000\n")
    texts = {"health": link_guard.health_loop(str(work), 0).replace("/sys/class/thermal", str(tmp_path))
             .replace("dmesg", "true").replace("$(pidof retroarch)", "$(cat " + str(tmp_path / "game") + ")"),
             "touch": link_guard.touch_loop("event0", str(work)).replace("/dev/input", str(tmp_path))}
    game = subprocess.Popen(["sleep", "60"])
    (tmp_path / "game").write_text(str(game.pid))
    yield tmp_path, texts, game
    os.close(keep)
    game.kill()
    game.wait()


@pytest.mark.parametrize("kind", ["health", "touch"])
@pytest.mark.parametrize("how", ["stopped", "match over", "connection stays, nobody speaks", "connection closed"])
def test_a_watcher_ends_with_the_match_and_with_the_pc(watch, kind, how):
    tmp_path, texts, game = watch
    if how in ("stopped", "match over"):
        argv = ["sh", "-c", texts[kind]]
        w = link_guard.Touch(argv, 64) if kind == "touch" else link_guard.Health(argv)
        w.start()
        time.sleep(1.5)
        assert w.reader.poll() is None and not w.ended and _alive(str(tmp_path))
        if how == "stopped":
            w.stop()
            assert w.reader.returncode == 0      # it ended by itself, not by a signal to the ssh client
        else:
            (tmp_path / "work").rmdir()
            assert _gone(w.reader.pid)
            w.stop()
        w.join(5)
        assert w.ended and game.poll() is None   # the match closes its own game
    else:
        # no ssh client to end: the command alone, as the shared connection leaves it
        p = subprocess.Popen(["sh", "-c", texts[kind]], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        p.stdin.write(b"beat\n")
        p.stdin.flush()
        if how == "connection closed":
            p.stdin.close()
            p.stdout.close()
        assert _gone(p.pid)
        p.wait()
        if kind == "health":                     # nobody looks at the heat any more: the game of the match ends
            assert game.wait(5) != 0
    assert not _alive(str(tmp_path)) and not (tmp_path / "work.watch").exists()


def test_one_watcher_per_console(watch):
    tmp_path, texts, _ = watch
    (tmp_path / "work.watch").write_text("999999999\n")       # of one that was killed: no obstacle
    first = link_guard.Health(["sh", "-c", texts["health"]])
    first.start()
    time.sleep(1)
    second = link_guard.Health(["sh", "-c", texts["health"]])
    second.start()
    second.join(5)
    second.stop()
    assert second.trouble() == "another test watches it" and not first.trouble() and first.lowest is not None
    first.stop()


def test_no_test_starts_beside_a_watcher(watch):
    tmp_path, texts, _ = watch
    asked = []

    def sh(cmd):
        asked.append(cmd)
        return ""
    link_guard.nobody_watches("R36S", sh)
    assert asked == [link_guard.WATCHERS]
    with pytest.raises(link_match.SomebodyPlays, match="2 watchers"):
        link_guard.nobody_watches("R36S", lambda cmd: "12\n13\n12\n")
    # what the command finds: both kinds, the old loop, and not itself
    old = subprocess.Popen(["sh", "-c", "n=0 ; while [ $n -lt 7200 ] ; do sleep 1 ; done"])
    new = link_guard.Touch(["sh", "-c", texts["touch"]], 64)
    try:
        time.sleep(0.5)
        r = subprocess.run(["sh", "-c", link_guard.WATCHERS], capture_output=True, text=True)
        found = {int(p) for p in r.stdout.split()}
        assert {old.pid, new.reader.pid} <= found
        assert all(Path(f"/proc/{p}").exists() for p in found)
    finally:
        new.stop()
        old.kill()
        old.wait()
