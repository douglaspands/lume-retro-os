"""Mesa's persistent shader cache (lume-gpu D14, task 4.12): the variables come from the session.

lume-session is the ancestor of lume-ui, lume-run and every game (RetroArch, PPSSPP, the ports,
the glibc ones too), so exporting there reaches all of them with nothing added to the boot path.
"""

import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIBEXEC = ROOT / "aports/lume-core/files/usr/libexec/lume"
SESSION = LIBEXEC / "session"
GAMES = ROOT / "aports/lume-games/files/usr/libexec/lume"

WANTED = {
    "MESA_SHADER_CACHE_DIR": "/storage/.cache/mesa",
    # the live cache is in RAM since lume-gpu 4.20
    "MESA_SHADER_CACHE_MAX_SIZE": "16M",
    "MESA_DISK_CACHE_DATABASE": "1",
    "MESA_DISK_CACHE_DATABASE_NUM_PARTS": "1",
}


def _session_env(tmp_path, extra=None):
    """The environment a command started by the session's shell sees (only the functions loaded)."""
    libdir = tmp_path / "libexec"
    libdir.mkdir()
    (libdir / "lib.sh").write_text("")
    (libdir / "logs.sh").write_text("")
    env = {"PATH": "/usr/bin:/bin", "SESSION_LIB": "1", "SESSION_LIBDIR": str(libdir)}
    env.update(extra or {})
    out = subprocess.run(["sh", "-c", f". {SESSION}; env -0"], env=env, capture_output=True, check=True)
    return dict(kv.split("=", 1) for kv in out.stdout.decode().split("\0") if "=" in kv)


def test_session_exports_the_cache_variables(tmp_path):
    env = _session_env(tmp_path)
    for name, value in WANTED.items():
        assert env.get(name) == value, name


def test_cache_dir_follows_storage(tmp_path):
    env = _session_env(tmp_path, {"STORAGE": "/mnt/card"})
    assert env["MESA_SHADER_CACHE_DIR"] == "/mnt/card/.cache/mesa"


def test_cache_dir_is_on_the_card_not_on_the_overlay(tmp_path):
    path = _session_env(tmp_path)["MESA_SHADER_CACHE_DIR"]
    assert path.startswith("/storage/")
    assert not path.startswith(("/root", "/home", "/tmp", "/run"))


def test_session_adds_no_work_to_the_boot_path():
    # exports only: no mkdir/touch of the cache folder in the session (lume-run makes it at the
    # first game)
    text = SESSION.read_text()
    for line in text.splitlines():
        if "mesa" in line.lower() and not line.lstrip().startswith("#"):
            assert line.startswith("export "), line


def test_session_starts_every_frontend_through_su_keeping_the_environment():
    # su without -l / - keeps the environment, as XDG_RUNTIME_DIR already relies on
    text = SESSION.read_text()
    assert "exec su -s /bin/sh -c" in text
    assert "su -l" not in text and "su - " not in text


def test_no_launcher_overrides_or_clears_the_cache_variables():
    launchers = [GAMES / "ppsspp-run", GAMES / "port-run", LIBEXEC / "frontends/lume"]
    for f in launchers:
        text = f.read_text()
        assert "MESA_SHADER_CACHE" not in text, f"{f.name} overrides the cache variables"
        assert "MESA_DISK_CACHE" not in text, f"{f.name} overrides the cache variables"
        assert "env -i" not in text and "unset MESA" not in text, f.name
    runner = (ROOT / "aports/lume-games/files/usr/share/lume/runners.d/ppsspp.toml").read_text()
    assert "MESA_" not in runner


def test_reserve_retroarch_keeps_its_cache_in_ram_only_without_the_launcher():
    # lume-gpu 4.20: without lume-run nothing copies the cache to and from the card, and a cache
    # on the card keeps it from going read-only at suspend
    text = (LIBEXEC / "frontends/retroarch").read_text()
    assert "MESA_DISK_CACHE" not in text and "unset MESA" not in text
    reserve = text.split('if [ -z "${LUME_LAUNCHER:-}" ]; then', 1)[1].split("\nfi\n", 1)[0]
    assert "MESA_SHADER_CACHE_DIR=${XDG_RUNTIME_DIR:-/tmp}/mesa" in reserve
    outside = text.replace(reserve, "")
    assert "MESA_SHADER_CACHE" not in outside


def test_game_environment_keeps_the_inherited_cache_variables():
    # lume-run's game environment drops only the locale, the zone and the capture variables
    text = (ROOT / "lume/lume-run/src/gameenv.rs").read_text()
    dropped = text.split("fn dropped(", 1)[1].split("}", 1)[0]
    assert "MESA_SHADER_CACHE" not in dropped and "MESA_DISK_CACHE" not in dropped
    # lume-gpu 4.20: lume-run gives the games the RAM copy of the card folder (made at the first
    # game) and stores it back after each game
    main = (ROOT / "lume/lume-run/src/main.rs").read_text()
    assert "sc.prepare()" in main and "sc.store()" in main
    assert main.index("sc.store()") < main.index("        sync_storage(&lume_core::paths::storage());")


def test_glibc_ports_keep_the_cache_variables():
    # lume-glibc cleans only glibc's unsecure list and LD_*; MESA_* reaches the port and its Mesa
    text = (ROOT / "aports/lume-glibc/lume-glibc.c").read_text()
    clean = text.split("static void clean_env(void)", 1)[1].split("\n}\n", 1)[0]
    assert "MESA" not in clean
    assert 'strncmp(*e, "LD_", 3)' in clean
    # the glibc Mesa reads the card through the same path: /storage is not hidden by the namespace
    assert "pivot_root" not in text


def test_ppsspp_own_cache_is_on_the_card():
    # PPSSPP 1.20 keeps its shader/pipeline caches in <memstick>/PSP/SYSTEM/CACHE (no cache dir is
    # passed by its SDL front end); ppsspp-run puts the memstick on the card
    text = (GAMES / "ppsspp-run").read_text()
    assert 'XDG_CONFIG_HOME="$SAVES/psp"' in text
    assert 'SAVES="${LUME_SAVES:-/storage/saves}"' in text
