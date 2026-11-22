"""Verification of accepted tuning adjustments shipped in the image (task 8.1)."""
from __future__ import annotations

import re
import tomllib
from pathlib import Path

import pytest

from lume_tool import scripts, tuning

WORKTREE = Path(__file__).resolve().parents[2]
TUNING_DOCS = WORKTREE / "docs/tuning"
SHARE = WORKTREE / "aports/lume-retroarch-cfg/files/usr/share/lume"
CORE_KEYS = SHARE / "retroarch-core.keys"
FACTORY_OPT_DIR = SHARE / "factory/retroarch/config"
LOVE_TOML = WORKTREE / "aports/lume-games/files/usr/share/lume/runners.d/love.toml"
CORENAMES_FIXTURE = WORKTREE / "tests/fixtures/libretro-corenames.txt"
BRINGUP_GA36 = WORKTREE / "docs/BRINGUP-GA36.md"

CONSOLES = ("ga36", "r36s")

# Non-performance baseline entries shipped for UI lock (device-fixes 9.9), crash stability
# (game-governor / 11.5), or official BIOS bootlogo (game-experience-tuning 1.5).
STABILITY_CORE_KEYS = {
    ("pcsx_rearmed", "video_threaded", "false"),
    ("pcsx_rearmed_lume", "video_threaded", "false"),
}

BIOS_FACTORY_OPTIONS = {
    ("Gambatte", "gambatte_gb_bootloader"),
    ("gpSP", "gpsp_bios"),
    ("gpSP", "gpsp_boot_mode"),
    ("Genesis Plus GX", "genesis_plus_gx_bios"),
    ("PCSX-ReARMed", "pcsx_rearmed_bios"),
    ("PCSX-ReARMed", "pcsx_rearmed_show_bios_bootlogo"),
}

# Excluded by ear test (7.2) or rejected/not adopted across consoles (7.2-7.5).
EXCLUDED_KEYS = {
    "alsathread",
    "audio_latency",
    "audio_resampler_quality",
    "video_max_swapchain_images",
    "mesa_glthread",
    "SDL_VIDEO_DOUBLE_BUFFER",
}

# Ear-approved alsathread entries of retroarch-core.keys (game-experience-tuning 7.6 c). The
# A/B rows of alsathread were invalidated (its underruns were invisible to the tool before
# RetroArch patch 0017), and the _lume cores have no rows of their own, so a GA36 core gets
# `audio_driver=alsathread` only through the ear test: each entry maps the exact line to the
# reference of its note, a text that must appear in docs/BRINGUP-GA36.md. alsathread stays
# excluded for everything else. Example (not approved):
#   ("ga36:gambatte", "audio_driver", "alsathread"): "7.6 ear test ga36:gambatte alsathread"
EAR_APPROVED_ALSATHREAD: dict[tuple[str, str, str], str] = {}


def _ear_approved(entry: tuple[str, str, str],
                  approved: dict[tuple[str, str, str], str] = EAR_APPROVED_ALSATHREAD) -> bool:
    """A retroarch-core.keys entry accepted by the 7.6 ear test instead of an A/B row."""
    return entry in approved


def _check_ear_approved(approved: dict[tuple[str, str, str], str], bringup: str) -> None:
    """Every approved pair is `ga36:<one core> audio_driver=alsathread` with its note."""
    for (who, key, value), ref in approved.items():
        board, _, core = who.partition(":")
        assert board == "ga36" and core and core != "*", who
        assert (key, value) == ("audio_driver", "alsathread"), (who, key, value)
        assert ref.strip() and ref in bringup, (who, ref)


def _accepted_by_console() -> dict[str, dict[str, set[str]]]:
    """Return {console: {core: {change_token, ...}}} for every 'aceito' row in the reports."""
    accepted: dict[str, dict[str, set[str]]] = {}
    for console in CONSOLES:
        rows = tuning.parse_report((TUNING_DOCS / f"{console}.md").read_text(encoding="utf-8"))
        by_core: dict[str, set[str]] = {}
        for row in rows:
            if not row["decisão"].startswith("aceito"):
                continue
            for token in row["mudança"].split(tuning.CHANGE_SEP):
                if token and token != "-":
                    by_core.setdefault(row["core"], set()).add(token)
        accepted[console] = by_core
    return accepted


def _corenames_to_cores() -> dict[str, set[str]]:
    """Map RetroArch corename folder -> matching core ids (including _lume builds)."""
    raw = CORENAMES_FIXTURE.read_text(encoding="utf-8")
    mapping: dict[str, set[str]] = {}
    for core, name in re.findall(r'^(\w+) = "([^"]+)"$', raw, re.M):
        base_name = name.removesuffix(" (Lume)")
        mapping.setdefault(base_name, set()).add(core)
    return mapping


def _parse_core_keys() -> list[tuple[str, str, str]]:
    entries = []
    for raw in CORE_KEYS.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        who, kv = line.split(None, 1)
        key, value = kv.split("=", 1)
        entries.append((who, key, value))
    return entries


def _has_accepted(accepted: dict[str, dict[str, set[str]]], console: str, cores: set[str] | None,
                  token: str) -> bool:
    by_core = accepted[console]
    if cores is None:
        return any(token in tokens for tokens in by_core.values())
    return any(token in by_core.get(core, ()) for core in cores)


def test_core_keys_tuning_entries_have_accepted_report_rows():
    accepted = _accepted_by_console()
    for who, key, value in _parse_core_keys():
        if who == "*" and (key.startswith("menu_show_") or key.startswith("content_show_")):
            continue
        if (who, key, value) in STABILITY_CORE_KEYS or _ear_approved((who, key, value)):
            continue
        assert key not in EXCLUDED_KEYS and value not in EXCLUDED_KEYS, (who, key, value)
        token = f"ra:{key}={value}"
        if ":" in who:
            board, core = who.split(":", 1)
            assert board in CONSOLES, (who, key, value)
            cores = None if core == "*" else {core}
            assert _has_accepted(accepted, board, cores, token), (who, token)
        else:
            cores = None if who == "*" else {who}
            for console in CONSOLES:
                assert _has_accepted(accepted, console, cores, token), (console, who, token)


def test_factory_opt_tuning_entries_have_accepted_report_rows():
    accepted = _accepted_by_console()
    by_corename = _corenames_to_cores()
    for folder in sorted(FACTORY_OPT_DIR.iterdir()):
        opt_file = folder / f"{folder.name}.opt"
        for raw in opt_file.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            m = re.match(r'^([A-Za-z0-9_-]+)\s*=\s*"(.*)"$', line)
            assert m, (opt_file, line)
            key, value = m.group(1), m.group(2)
            if (folder.name, key) in BIOS_FACTORY_OPTIONS:
                continue
            cores = by_corename[folder.name]
            token = f"opt:{key}={value}"
            for console in CONSOLES:
                assert _has_accepted(accepted, console, cores, token), (console, folder.name, token)


def test_love_runner_env_entries_have_accepted_report_rows():
    accepted = _accepted_by_console()
    data = tomllib.loads(LOVE_TOML.read_text(encoding="utf-8"))
    env = data.get("runner", {}).get("env", {})
    for key, value in env.items():
        assert key not in EXCLUDED_KEYS, key
        token = f"env:{key}={value}"
        for console in CONSOLES:
            assert _has_accepted(accepted, console, {"love"}, token), (console, token)
    assert env == {}


def _without_ear_approved(core_keys: str,
                          approved: dict[tuple[str, str, str], str] = EAR_APPROVED_ALSATHREAD) -> str:
    """retroarch-core.keys without its ear-approved lines (comments included in the check)."""
    kept = []
    for raw in core_keys.splitlines():
        line = raw.split("#", 1)[0].strip()
        if line:
            who, kv = line.split(None, 1)
            key, _, value = kv.partition("=")
            if _ear_approved((who, key, value), approved):
                continue
        kept.append(raw)
    return "\n".join(kept)


def test_ear_approved_alsathread_entries_are_ga36_cores_with_a_bringup_note():
    _check_ear_approved(EAR_APPROVED_ALSATHREAD, BRINGUP_GA36.read_text(encoding="utf-8"))
    # the ear test of 7.6 has not happened yet: nothing approved, nothing shipped
    assert EAR_APPROVED_ALSATHREAD == {}
    assert "alsathread" not in CORE_KEYS.read_text(encoding="utf-8")


def test_ear_approval_mechanism_accepts_only_its_own_lines():
    # a synthetic approval (never shipped) shows what passes and what does not
    entry = ("ga36:gambatte", "audio_driver", "alsathread")
    approved = {entry: "ear note ga36:gambatte"}
    _check_ear_approved(approved, "... ear note ga36:gambatte ...")
    assert _ear_approved(entry, approved)
    for other in (("r36s:gambatte", "audio_driver", "alsathread"),
                  ("ga36:snes9x", "audio_driver", "alsathread"),
                  ("gambatte", "audio_driver", "alsathread")):
        assert not _ear_approved(other, approved), other
    keys = ("ga36:gambatte audio_driver=alsathread\n"
            "ga36:snes9x audio_driver=alsathread\n# alsathread note\n")
    assert _without_ear_approved(keys, approved) == (
        "ga36:snes9x audio_driver=alsathread\n# alsathread note")
    for bad, ref in ((("r36s:gambatte", "audio_driver", "alsathread"), "n"),
                     (("ga36:*", "audio_driver", "alsathread"), "n"),
                     (("ga36:gambatte", "audio_latency", "96"), "n"),
                     (entry, "missing note")):
        with pytest.raises(AssertionError):
            _check_ear_approved({bad: ref}, "n")


def test_invalidated_or_rejected_variants_are_not_shipped():
    shipped_texts = [
        _without_ear_approved(CORE_KEYS.read_text(encoding="utf-8")),
        (SHARE / "retroarch-ga36.cfg").read_text(encoding="utf-8"),
        (SHARE / "retroarch-r36s.cfg").read_text(encoding="utf-8"),
        (SHARE / "retroarch-lume.cfg").read_text(encoding="utf-8"),
        LOVE_TOML.read_text(encoding="utf-8"),
    ]
    for text in shipped_texts:
        for term in EXCLUDED_KEYS:
            assert term not in text


def test_tuning_readme_documents_method_reports_ear_test_and_p10():
    readme = (TUNING_DOCS / "README.md").read_text(encoding="utf-8")
    assert "(ga36.md)" in readme and "(r36s.md)" in readme
    assert "A, B, A" in readme
    assert "30 s" in readme and "120 s" in readme
    assert "alsathread" in readme and "teste de ouvido" in readme
    assert "audio_latency = 96" in readme
    assert "P-10" in readme


def test_tuning_docs_contain_no_game_names_or_rom_paths():
    for console in CONSOLES:
        text = (TUNING_DOCS / f"{console}.md").read_text(encoding="utf-8")
        assert "/storage/roms" not in text
        rows = tuning.parse_report(text)
        assert rows, console
        for row in rows:
            assert re.match(r"^#\d+$", row["jogo"]), row
            for cell in row.values():
                for word in re.split(r"[\s,;()]+", cell):
                    assert not word.lower().endswith(scripts.ROM_EXTENSIONS), (console, cell)
    readme = (TUNING_DOCS / "README.md").read_text(encoding="utf-8")
    assert "/storage/roms" not in readme
