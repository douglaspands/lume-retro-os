"""Verification of accepted tuning adjustments shipped in the image (task 8.1)."""
from __future__ import annotations

import re
import tomllib
from pathlib import Path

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
BIOS_FACTORY_OPTIONS = {
    ("Gambatte", "gambatte_gb_bootloader"),
    ("gpSP", "gpsp_bios"),
    ("gpSP", "gpsp_boot_mode"),
    ("Genesis Plus GX", "genesis_plus_gx_bios"),
    ("PCSX-ReARMed", "pcsx_rearmed_bios"),
    ("PCSX-ReARMed", "pcsx_rearmed_show_bios_bootlogo"),
}

# Look defaults the user chose (not performance tuning, so no report row)
USER_CHOICE_FACTORY_OPTIONS = {
    ("Gambatte", "gambatte_mix_frames"),  # the slow screen of the GB and GBC, the user, 2026-12-30
    # the green screen of the Game Boy, the user, 2026-12-31
    ("Gambatte", "gambatte_gb_colorization"), ("Gambatte", "gambatte_gb_internal_palette"),
    ("Gambatte", "gambatte_gb_palette_twb64_1"),
    ("Gambatte", "gambatte_gbc_color_correction"),  # vivid colors, the user, 2026-12-31
    ("Gambatte", "gambatte_gbc_soft_colors"), ("gpSP", "gpsp_soft_colors"),  # a little softer, the user, 2026-12-31
    ("gpSP", "gpsp_frame_mixing"),  # launcher-adjustments 15.1: the GBA LCD ghosting, 2026-12-01
    # game-integrity-effects 2.1: the slow screen of the Game Gear, which its games counted on
    ("Genesis Plus GX", "genesis_plus_gx_lcd_filter"),
    ("Beetle NeoPop", "ngp_lcd_ghosting"), ("Beetle WonderSwan", "wswan_lcd_ghosting"),  # the user, 2027-01-02
    # game-integrity-effects 2.16: what the tube hid at the edges of the picture (D21)
    ("FCEUmm", "fceumm_overscan_h_right"), ("FCEUmm", "fceumm_overscan_h_left"),
    ("FCEUmm", "fceumm_overscan_v_top"), ("FCEUmm", "fceumm_overscan_v_bottom"),
    ("Genesis Plus GX", "genesis_plus_gx_left_border"),
    ("Beetle PCE Fast", "pce_fast_initial_scanline"), ("Beetle PCE Fast", "pce_fast_last_scanline"),
}

# Starting defaults of a new core, fixed by the design of its change before any measurement
# (no report row yet): the device windows of that change measure them and keep or drop them
NEW_CORE_FACTORY_OPTIONS = {
    # highest performance for every N64 game (the user, 2026-12-02), measured in J1/J2 (tasks
    # 4.2 and 4.3); the PSP left RetroArch for the PPSSPP standalone app (D9)
    ("ParaLLEl N64", "parallel-n64-filtering"),
    ("Mupen64Plus-Next", "mupen64plus-EnableCopyColorToRDRAM"),
    ("Mupen64Plus-Next", "mupen64plus-EnableCopyDepthToRDRAM"),
    ("Mupen64Plus-Next", "mupen64plus-EnableLODEmulation"),
    ("Mupen64Plus-Next", "mupen64plus-HybridFilter"),
    ("Mupen64Plus-Next", "mupen64plus-BilinearMode"),
    ("Mupen64Plus-Next", "mupen64plus-EnableHWLighting"),
    ("Mupen64Plus-Next", "mupen64plus-MultiSampling"),
    ("Mupen64Plus-Next", "mupen64plus-FXAA"),
    ("Mupen64Plus-Next", "mupen64plus-txFilterMode"),
    ("Mupen64Plus-Next", "mupen64plus-FrameDuping"),
    # psp-n64-portmaster 2.3 (D1): Glide64 (measured faster than Rice on the GA36, 2026-12-02),
    # accuracy (low since the highest-performance decision), shared shader, HLE RSP, dynarec
    ("ParaLLEl N64", "parallel-n64-gfxplugin"),
    ("ParaLLEl N64", "parallel-n64-glide64-API"),
    ("ParaLLEl N64", "parallel-n64-gfxplugin-accuracy"),
    ("ParaLLEl N64", "parallel-n64-glide64-shared-shader"),
    ("ParaLLEl N64", "parallel-n64-rspplugin"),
    ("ParaLLEl N64", "parallel-n64-cpucore"),
    ("ParaLLEl N64", "parallel-n64-screensize"),
    # psp-n64-portmaster (the user, 2026-12-02): the N64 core of the R36S, light GLideN64
    # defaults, measured in J2 (4.3)
    ("Mupen64Plus-Next", "mupen64plus-rdp-plugin"),
    ("Mupen64Plus-Next", "mupen64plus-rsp-plugin"),
    ("Mupen64Plus-Next", "mupen64plus-43screensize"),
    ("Mupen64Plus-Next", "mupen64plus-ThreadedRenderer"),
    ("Mupen64Plus-Next", "mupen64plus-EnableFBEmulation"),
    # doom-core 4.4 (the user, 2026-12-13: the best graphics and performance): 640x400 over
    # four threads, measured on the GA36 against 24-bit color (task notes), the R36S in 4.2
    ("PrBoom", "prboom-resolution"),
    ("PrBoom", "prboom-render_threads"),
    ("PrBoom", "prboom-color_format"),
    ("PrBoom", "prboom-mmap_wads"),
}

# Rejected or not adopted across consoles (7.2-7.5). alsathread left this list in 7.6: it is
# the default audio driver since the user's ear test of 2026-11-22 (see the test below).
EXCLUDED_KEYS = {
    "audio_latency",
    "audio_resampler_quality",
    "video_max_swapchain_images",
    "mesa_glthread",
    "SDL_VIDEO_DOUBLE_BUFFER",
}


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
        # the Quick Menu lock's hidden items (launcher-adjustments 8.2: "lock" lines)
        if who == "lock" and (key.startswith("menu_show_") or key.startswith("content_show_")):
            continue
        # the keyboard of the computers (msx-core 5.7): not tuning, tests/unit/test_computer_cores.py
        if key.startswith("input_") and value == "nul":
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


def test_the_smoothing_is_no_rule_of_a_core():
    # picture-smoothing D6: the launcher's smoothing option (catalog, console, game) decides,
    # Doom included; a core rule would override the user's choice
    assert not [e for e in _parse_core_keys() if e[1] == "video_smooth"]


def test_factory_opt_tuning_entries_have_accepted_report_rows():
    accepted = _accepted_by_console()
    by_corename = _corenames_to_cores()
    for folder in sorted(p for p in FACTORY_OPT_DIR.iterdir() if p.name != "remaps"):
        opt_file = folder / f"{folder.name}.opt"
        for raw in opt_file.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            m = re.match(r'^([A-Za-z0-9_-]+)\s*=\s*"(.*)"$', line)
            assert m, (opt_file, line)
            key, value = m.group(1), m.group(2)
            if (folder.name, key) in (BIOS_FACTORY_OPTIONS | USER_CHOICE_FACTORY_OPTIONS
                                      | NEW_CORE_FACTORY_OPTIONS):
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


def test_alsathread_is_the_default_audio_driver_of_both_consoles():
    # 7.6 (the user, 2026-11-22, after the ear test): alsathread is the default of every core
    # on both consoles, measured on the GA36 (accepted rows in ga36.md) and inherited by the
    # R36S by the user's decision; no per-core or per-console override undoes it
    lume = (SHARE / "retroarch-lume.cfg").read_text(encoding="utf-8")
    assert re.search(r'^audio_driver = "alsathread"$', lume, re.M)
    assert 'audio_driver = "alsa"' not in lume
    for board in CONSOLES:
        assert "audio_driver" not in (SHARE / f"retroarch-{board}.cfg").read_text(encoding="utf-8")
    assert "audio_driver" not in CORE_KEYS.read_text(encoding="utf-8")
    assert _has_accepted(_accepted_by_console(), "ga36", None, "ra:audio_driver=alsathread")
    assert "o som ficou melhor" in BRINGUP_GA36.read_text(encoding="utf-8")


def test_invalidated_or_rejected_variants_are_not_shipped():
    shipped_texts = [
        CORE_KEYS.read_text(encoding="utf-8"),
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
