import copy

import pytest

from lume_tool import catalog, pkglists
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

CAT = catalog.load()


def test_catalog_is_valid():
    assert catalog.validate(CAT) == []


def test_every_core_has_package_in_common_list():
    common = set(pkglists.common_packages())
    missing = catalog.referenced_packages(CAT) - common
    # the Saturn has one emulator per console (saturn-emulator D1): each in its own image
    assert missing == {"libretro-yabause"}, f"cores without a package in packages.txt: {missing}"
    assert "libretro-yabause" in pkglists.hw_packages(get_target("ga36"))
    assert "yabasanshiro-standalone" in pkglists.hw_packages(get_target("r36s"))


def test_systems_match_design_table():
    ids = [s["id"] for s in CAT["systems"]]
    assert ids == ["nes", "snes", "mastersystem", "gamegear", "sg1000", "megadrive", "segacd",
                   "sega32x", "saturn", "gb", "gbc", "gba", "wonderswan", "ngp", "ngpc", "tamagotchi",
                   "pcengine", "pcenginecd", "atari2600",
                   "arcade", "cps1",
                   "cps2", "cps3", "neogeo", "psx", "n64", "psp", "doom", "msx", "msx2",
                   "colecovision", "love", "ports"]
    by_id = {s["id"]: s for s in CAT["systems"]}
    # SNES (game-governor D15): snes9x2005_plus everywhere, no alternatives, no per-arch swap;
    # its CPU-flag build since game-experience-tuning 11.5 (the user, 2026-11-20)
    assert by_id["snes"]["core"] == "snes9x2005_plus_lume"
    assert by_id["snes"]["alt_cores"] == []
    assert by_id["snes"]["core_by_arch"] == {}
    for arch in ("x86_64", "aarch64", "armv7"):
        assert catalog.default_core(by_id["snes"], arch) == "snes9x2005_plus_lume"
    assert not any("snes9x" in c and c != "snes9x2005_plus_lume" for c in CAT["cores"])
    # Sega CD, Master System, Mega Drive: genesis_plus_gx (the _lume build, 11.5) on every
    # console (the user, 2026-11-19: same cores on both consoles); no alternative since
    # 2026-12-21 (one core per system outside the arcade), so the upstream picodrive left
    assert by_id["segacd"]["extensions"] == ["cue", "chd", "iso", "m3u"]
    for sid in ("segacd", "mastersystem", "megadrive"):
        for arch in ("x86_64", "aarch64", "armv7"):
            assert catalog.default_core(by_id[sid], arch) == "genesis_plus_gx_lume"
        assert by_id[sid]["alt_cores"] == []
    # Game Gear and SG-1000 (the user, 2026-11-19): the same genesis_plus_gx as the rest of the
    # Sega 8/16-bit family, so one core to optimize
    assert by_id["gamegear"]["extensions"] == ["gg", "zip", "7z"]
    assert by_id["sg1000"]["extensions"] == ["sg", "zip", "7z"]
    for sid in ("gamegear", "sg1000"):
        for arch in ("x86_64", "aarch64", "armv7"):
            assert catalog.default_core(by_id[sid], arch) == "genesis_plus_gx_lume"
    # the upstream builds the _lume ones replaced are out of the catalog
    for core in ("genesis_plus_gx", "snes9x2005_plus", "pcsx_rearmed"):
        assert core not in CAT["cores"] and f"{core}_lume" in CAT["cores"]
    assert by_id["psx"]["core"] == "pcsx_rearmed_lume"
    assert by_id["segacd"]["bios"][0]["files"] == [
        "bios_CD_U.bin", "bios_CD_E.bin", "bios_CD_J.bin"]
    assert by_id["segacd"]["bios"][0]["required"] is True
    # 32X: the picodrive build with the SH-2 recompiler everywhere (lume-gpu 5.11: the GA36 went
    # from 38.7% to full speed), no alternative (the user, 2026-12-21)
    assert by_id["sega32x"]["extensions"] == ["32x", "zip", "7z"]
    for arch in ("x86_64", "aarch64", "armv7"):
        assert catalog.default_core(by_id["sega32x"], arch) == "picodrive_lume"
    assert by_id["sega32x"]["alt_cores"] == []
    assert "picodrive" not in CAT["cores"]
    # CPS-1, CPS-2, Neo Geo: the full FB Alpha 2012 (as fast as the per-board cuts on the GA36,
    # game-experience-tuning 10.5), fbneo as the alternative, its PGO build first (lume-gpu 5.8,
    # the user, 2026-12-07); the cuts left the catalog
    for sid in ("cps1", "cps2", "neogeo"):
        assert by_id[sid]["extensions"] == ["zip"]
        assert by_id[sid]["core_by_arch"] == {}
        assert by_id[sid]["alt_cores"] == ["fbneo_pgo_lume", "fbneo"]
        assert by_id[sid]["romset"] == "FB Alpha v0.2.97.29"
        for arch in ("x86_64", "aarch64", "armv7"):
            assert catalog.default_core(by_id[sid], arch) == "fbalpha2012_lume"
        assert f"fbalpha2012_{sid}" not in CAT["cores"]
    assert by_id["neogeo"]["bios"][0]["files"] == ["neogeo.zip"]
    assert by_id["neogeo"]["bios"][0]["required"] is True
    assert "roms/neogeo/" in by_id["neogeo"]["bios"][0]["note"]
    assert by_id["arcade"]["romset"] == "FB Alpha v0.2.97.29"
    # only the arcade systems carry a romset
    assert {s["id"] for s in CAT["systems"] if s["romset"]} == {
        "arcade", "cps1", "cps2", "cps3", "neogeo"}
    # CPS-3 (game-experience-tuning D8): fbneo, the FBNeo romset, its PGO build as the
    # alternative (lume-gpu 5.8), no per-arch core
    cps3 = by_id["cps3"]
    assert (cps3["name"], cps3["abbr"], cps3["extensions"]) == ("CPS-3", "CPS3", ["zip"])
    assert cps3["core"] == "fbneo" and cps3["alt_cores"] == ["fbneo_pgo_lume"]
    assert cps3["core_by_arch"] == {}
    assert {k: v for k, v in CAT["cores"]["fbneo_pgo_lume"].items() if k != "link"} == {
        "package": "libretro-fbneo-pgo-lume", "file": "fbneo_pgo_lume_libretro.so"}
    assert cps3["romset"].startswith("FBNeo")
    # TurboGrafx-16 and -CD (D8): mednafen_pce_fast on every console, extensions from the core
    # .info (pce|cue|ccd|chd|toc|m3u split between HuCard and CD), syscard3.pce required on CD.
    # The HuCard also takes zip and 7z like every cartridge system: RetroArch extracts the
    # archive before the core sees it (J1, 2026-11-19: the test set's HuCards are zips)
    pce, pcecd = by_id["pcengine"], by_id["pcenginecd"]
    assert (pce["name"], pce["abbr"]) == ("TurboGrafx-16", "TG16")
    assert (pcecd["name"], pcecd["abbr"]) == ("TurboGrafx-CD", "TGCD")
    assert pce["extensions"] == ["pce", "zip", "7z"]
    assert pcecd["extensions"] == ["cue", "ccd", "chd", "toc", "m3u"]
    archives = {"zip", "7z"}
    assert sorted([e for e in pce["extensions"] if e not in archives] + pcecd["extensions"]) == sorted(
        "pce|cue|ccd|chd|toc|m3u".split("|"))
    for s in (pce, pcecd):
        assert s["core"] == "mednafen_pce_fast" and s["alt_cores"] == []
        assert s["romset"] is None
        for arch in ("x86_64", "aarch64", "armv7"):
            assert catalog.default_core(s, arch) == "mednafen_pce_fast"
    assert CAT["cores"]["mednafen_pce_fast"]["file"] == "mednafen_pce_fast_libretro.so"
    assert pce["bios"] == []
    assert pcecd["bios"][0]["files"] == ["syscard3.pce"]
    assert pcecd["bios"][0]["required"] is True
    # Atari 2600 (16.3, P-132): the Stella _lume build only (the upstream Stella left the image
    # and the catalog, the user, 2026-12-21), no BIOS
    a26 = by_id["atari2600"]
    assert (a26["name"], a26["abbr"]) == ("Atari 2600", "2600")
    assert a26["extensions"] == ["a26", "bin", "zip"]
    assert a26["core"] == "stella_lume" and a26["alt_cores"] == []
    assert a26["bios"] == [] and a26["romset"] is None and a26["core_by_arch"] == {}
    assert {k: v for k, v in CAT["cores"]["stella_lume"].items() if k != "link"} == {
        "package": "libretro-stella-lume", "file": "stella_lume_libretro.so"}
    assert "stella" not in CAT["cores"]
    # Doom (doom-core D5, 4.8): one core only, the PrBoom LTO build that won the A/B on the
    # GA36, IWADs and PWADs as .wad, no user BIOS (prboom.wad is a factory seed file)
    doom = by_id["doom"]
    assert (doom["name"], doom["abbr"], doom["screen_aspect"]) == ("Doom", "DOOM", "4:3")
    assert doom["extensions"] == ["wad"]
    assert doom["core"] == "prboom_lto_lume" and doom["alt_cores"] == []
    assert doom["bios"] == [] and doom["romset"] is None and doom["core_by_arch"] == {}
    assert CAT["cores"]["prboom_lto_lume"] == {
        "package": "libretro-prboom-lto-lume", "file": "prboom_lto_lume_libretro.so"}
    # MSX and MSX2 (msx-core D2): a list for each (MSX2+ in the second), on the same blueMSX build
    for sid, name, cart in (("msx", "MSX", "mx1"), ("msx2", "MSX2", "mx2")):
        msx = by_id[sid]
        assert (msx["name"], msx["abbr"], msx["screen_aspect"]) == (name, name, "4:3")
        assert msx["extensions"] == ["rom", cart, "dsk", "cas", "m3u", "zip", "7z"]
        assert msx["core"] == "bluemsx_lto_lume" and msx["alt_cores"] == []
        assert msx["romset"] is None and msx["core_by_arch"] == {}
    assert {k: v for k, v in CAT["cores"]["bluemsx_lto_lume"].items() if k != "link"} == {
        "package": "libretro-bluemsx-lto-lume", "file": "bluemsx_lto_lume_libretro.so"}
    # ColecoVision (msx-core): the same core; coleco.rom is required by every game (no free
    # fallback); its item names the only game type, so the launcher checks it before a launch
    col = by_id["colecovision"]
    assert (col["name"], col["abbr"], col["screen_aspect"]) == ("ColecoVision", "COL", "4:3")
    assert col["extensions"] == ["col", "zip", "7z"]
    assert col["core"] == "bluemsx_lto_lume" and col["alt_cores"] == []
    assert col["romset"] is None and col["core_by_arch"] == {}
    assert [(b["files"], b["required"], b["extensions"]) for b in col["bios"]] == [
        (["coleco.rom"], True, ["col"])]
    # WonderSwan (wonderswan-core D1, D2): one system for both models, on the Beetle core, no BIOS
    ws = by_id["wonderswan"]
    assert (ws["name"], ws["abbr"]) == ("WonderSwan", "WS") and "screen_aspect" not in ws
    assert ws["extensions"] == ["ws", "wsc", "zip", "7z"]
    assert ws["core"] == "mednafen_wswan_lume" and ws["alt_cores"] == []
    assert ws["bios"] == [] and ws["romset"] is None and ws["core_by_arch"] == {}
    assert {k: v for k, v in CAT["cores"]["mednafen_wswan_lume"].items() if k != "link"} == {
        "package": "libretro-mednafen-wswan-lume", "file": "mednafen_wswan_lume_libretro.so"}
    # Neo Geo Pocket (neogeo-pocket-core D1, D2): a system for each model, both on the Beetle
    # NeoPop core, no BIOS (the core emulates it)
    ngp, ngpc = by_id["ngp"], by_id["ngpc"]
    assert (ngp["name"], ngp["abbr"]) == ("Neo Geo Pocket", "NGP")
    assert (ngpc["name"], ngpc["abbr"]) == ("Neo Geo Pocket Color", "NGPC")
    assert ngp["extensions"] == ["ngp", "zip", "7z"]
    assert ngpc["extensions"] == ["ngc", "ngpc", "npc", "zip", "7z"]
    for s in (ngp, ngpc):
        assert s["core"] == "mednafen_ngp_lto_lume" and s["alt_cores"] == [] and "screen_aspect" not in s
        assert s["bios"] == [] and s["romset"] is None and s["core_by_arch"] == {}
    assert {k: v for k, v in CAT["cores"]["mednafen_ngp_lto_lume"].items() if k != "link"} == {
        "package": "libretro-mednafen-ngp-lto-lume", "file": "mednafen_ngp_lto_lume_libretro.so"}
    # GBA: one core only (lume-link, the user, 2026-12-21), the gpsp build with the ARM
    # recompiler on every target (lume-gpu 5.11) and the link cable patch
    for arch in ("x86_64", "aarch64", "armv7"):
        assert catalog.default_core(by_id["gba"], arch) == "gpsp_lume"
    assert by_id["gba"]["alt_cores"] == []
    assert "mgba" not in CAT["cores"]
    # arcade (game-experience-tuning 10.5, the user, 2026-11-20): the full FB Alpha 2012 on every
    # console (fastest on the measured boards), MAME 2003-Plus (best on Konami and Irem M92) and
    # fbneo (the only one that opens some boards) as alternatives; the same on both consoles of
    # the single card. mame2000 left the catalog
    for arch in ("x86_64", "aarch64", "armv7"):
        assert catalog.default_core(by_id["arcade"], arch) == "fbalpha2012_lume"
    # the PGO builds first (lume-gpu 5.8, the user, 2026-12-07 and 2026-12-12)
    assert by_id["arcade"]["alt_cores"] == ["mame2003_plus_pgo_lume", "mame2003_plus",
                                            "fbneo_pgo_lume", "fbneo"]
    assert "mame2000" not in CAT["cores"]
    assert by_id["psx"]["bios"][0]["files"] == [
        "scph5500.bin", "scph5501.bin", "scph5502.bin", "scph1001.bin"]
    # Nintendo 64 and PSP (psp-n64-portmaster D1, D2, D9): no BIOS, no experimental field. The
    # N64 on the _lume builds: parallel_n64 with Glide64 on every console (the user, 2026-12-03,
    # after the R36S comparison: 55-63% of full speed against 17-51% for mupen64plus_next on the
    # games where they differ); mupen64plus_next (GLideN64) left the catalog and the image
    # (the user, 2026-12-21: one core per system outside the arcade). The PSP on the
    # PPSSPP standalone app (runner ppsspp), no libretro core
    n64, psp = by_id["n64"], by_id["psp"]
    assert (n64["name"], n64["abbr"]) == ("Nintendo 64", "N64")
    assert (psp["name"], psp["abbr"]) == ("PlayStation Portable", "PSP")
    assert n64["extensions"] == ["z64", "n64", "v64", "zip"]
    assert psp["extensions"] == ["iso", "cso", "pbp", "chd"]
    assert n64["screen_aspect"] == "4:3" and "screen_aspect" not in psp
    assert n64["core_by_arch"] == {} and psp["core_by_arch"] == {}
    assert n64["core"] == "parallel_n64_lume" and psp["core"] is None
    assert n64["alt_cores"] == [] and psp["alt_cores"] == []
    assert psp["emulators"] == [{"runner": "ppsspp"}] and n64["emulators"] == []
    for s in (n64, psp):
        assert s["bios"] == [] and s["romset"] is None
        assert not any("experimental" in k for k in s)
    for arch in ("x86_64", "armv7", "aarch64"):
        assert catalog.default_core(n64, arch) == "parallel_n64_lume"
    assert {k: v for k, v in CAT["cores"]["parallel_n64_lume"].items() if k != "link"} == {
        "package": "libretro-parallel-n64-lume", "file": "parallel_n64_lume_libretro.so"}
    assert "mupen64plus_next_lume" not in CAT["cores"]
    # the upstream builds are neither in the catalog nor in the image; no PSP core at all
    common = set(pkglists.common_packages())
    for core in ("parallel_n64", "mupen64plus_next"):
        assert core not in CAT["cores"]
        assert f"libretro-{core.replace('_', '-')}" not in common
    assert "libretro-parallel-n64-lume" in common
    assert "libretro-mupen64plus-next-lume" not in common
    assert not any("ppsspp" in c for c in CAT["cores"])
    assert "ppsspp-standalone" in common
    assert not any(p.startswith("libretro-ppsspp") for p in common)


# Systems whose consoles took their own path through core_by_arch, each by a decision of the user
PER_CONSOLE_CORES: dict = {
    # 2026-12-02 (psp-n64-portmaster) the R36S took mupen64plus_next for the N64; 2026-12-03 it
    # went back to parallel_n64, faster on the R36S too (the user)
    # saturn-emulator D1 to D3: the R36S plays it outside RetroArch (runner saturn)
    "saturn": {"armv7": "yabause"},
}


def test_same_cores_on_both_consoles_for_now():
    # the user, 2026-11-19: at the start the GA36 (armv7) and the R36S (aarch64) run the same
    # cores; each console may take its own path later through core_by_arch (the field stays),
    # only for the systems the user decided (PER_CONSOLE_CORES). Every image still carries every
    # core (the same packages on both consoles)
    for s in CAT["systems"]:
        assert s["core_by_arch"] == PER_CONSOLE_CORES.get(s["id"], {}), s["id"]
        if s["id"] not in PER_CONSOLE_CORES:
            assert catalog.emulators(s, "armv7") == catalog.emulators(s, "aarch64"), s["id"]


def test_vm_core_tests_cover_what_has_a_free_rom():
    # the VM self-test runs a core with a ROM the build can generate (or Gridlee for fbneo);
    # fbalpha2012 and mame2003_plus have no verified free romset: they are only checked by
    # tests/cores/load_cores.sh
    from lume_tool import testdata

    tests = testdata.core_tests(CAT)
    assert tests["fbneo"] == ("arcade", "roms/arcade/gridlee.zip")
    assert tests["mednafen_ngp_lto_lume"] == ("ngpc", "roms/ngpc/Test Neo Geo Pocket Color.ngc")
    assert "picodrive" not in tests    # the upstream picodrive left the image (2026-12-21)
    assert tests["genesis_plus_gx_lume"][0] in ("mastersystem", "megadrive")
    assert not any(core.startswith(("fbalpha2012", "mame")) for core in tests)
    assert all(system not in testdata.NO_TEST_ROM for system, _ in tests.values())


def test_validator_catches_errors():
    bad = copy.deepcopy(CAT)
    bad["systems"][0]["core"] = "doesnotexist"
    bad["systems"][1]["extensions"] = [".SFC"]
    bad["systems"][2]["core_by_arch"] = {"mips": "genesis_plus_gx_lume"}
    del bad["systems"][3]["bios"]
    errs = catalog.validate(bad)
    assert any("doesnotexist" in e for e in errs)
    assert any("snes: extensions" in e for e in errs)
    assert any("architecture" in e for e in errs)
    assert any(e.startswith(f"{bad['systems'][3]['id']}:") for e in errs)


@pytest.mark.parametrize("sid", ["msx", "msx2"])
def test_msx_bios_by_game_type(sid):
    # msx-core D5, D6: cartridges need none (the free C-BIOS), disk and tape one complete
    # original generation, the disk ROM for disks only
    items = next(s for s in CAT["systems"] if s["id"] == sid)["bios"]
    sets = {}
    for b in items:
        if b["required"]:
            assert not {"rom", "mx1", "mx2", "zip", "7z"} & set(b["extensions"])
            sets.setdefault(b["set"], {})[b["files"][0]] = b["extensions"]
    tape, disk = ["dsk", "cas", "m3u"], ["dsk", "m3u"]
    want = {
        "MSX2+": {"MSX2P.rom": tape, "MSX2PEXT.rom": tape, "PANASONICDISK.rom": disk},
        "MSX2": {"MSX2.rom": tape, "MSX2EXT.rom": tape, "PHILIPSDISK.rom": disk},
        "MSX": {"MSX.rom": tape, "PHILIPSDISK.rom": disk},
    }
    if sid == "msx2":
        del want["MSX"]    # the first MSX does not run an MSX2 game
    assert sets == want and list(sets) == list(want)   # the preferred generation first
    [fm] = [b for b in items if not b["required"]]
    assert fm["files"] == ["MSX2PMUS.rom"] and "extensions" not in fm


def test_optional_bios_are_listed_and_block_nothing():
    # second-card D17: the launcher picks the card by this list, so what a core takes when it is
    # there is in it, although the game opens without it
    by_id = {s["id"]: s["bios"] for s in CAT["systems"]}
    for sid, files in {
            "nes": ["disksys.rom"], "gb": ["gb_bios.bin"], "gbc": ["gbc_bios.bin"],
            "gba": ["gba_bios.bin"], "megadrive": ["bios_MD.bin"], "gamegear": ["bios.gg"],
            "mastersystem": ["bios_E.sms", "bios_U.sms", "bios_J.sms"],
            "saturn": ["saturn_bios.bin", "sega_101.bin", "mpr-17933.bin"]}.items():
        [item] = by_id[sid]
        assert item["files"] == files and item["required"] is False, sid
    # saturn-run looks for the same names, in the same order
    run = (REPO_ROOT / "aports/lume-games/files/usr/libexec/lume/saturn-run").read_text()
    assert f"for name in {' '.join(by_id['saturn'][0]['files'])}; do" in run


def test_other_systems_bios_have_no_new_field():
    for s in CAT["systems"]:
        if s["id"] not in ("msx", "msx2", "colecovision"):
            for b in s["bios"]:
                assert set(b) == {"files", "required", "note"}, s["id"]


def test_validator_checks_the_bios_items():
    def errors(**item):
        bad = copy.deepcopy(CAT)
        nes = bad["systems"][0]
        nes["bios"] = [{"files": ["a.rom"], "required": True, "note": "n", **item}]
        return [e for e in catalog.validate(bad) if e.startswith("nes:")]

    assert errors() == []
    assert errors(extensions=["fds"]) == []
    assert errors(extensions=["fds"], set="x") == []
    # zip and 7z are archives of the system, never the type of a game
    for exts in ([], ["dsk"], "fds", ["fds", "fds"], [1], ["zip"], ["fds", "7z"]):
        assert any("bios extensions" in e for e in errors(extensions=exts)), exts
    for name in ("", 1):
        assert any("bios set" in e for e in errors(extensions=["fds"], set=name)), name
    assert any("bios set" in e for e in errors(set="x"))
    assert any("malformed bios" in e for e in errors(other=1))
    assert any("malformed bios" in e for e in errors(files=[]))


def test_validator_refuses_arcade_core_by_arch():
    # single card: an arcade folder must use the same core on every console
    bad = copy.deepcopy(CAT)
    cps2 = next(s for s in bad["systems"] if s["id"] == "cps2")
    cps2["core_by_arch"] = {"armv7": "fbneo"}
    errs = catalog.validate(bad)
    assert any(e.startswith("cps2:") and "core_by_arch" in e for e in errs)
    # a regular system keeps its per-architecture core
    assert not any(e.startswith("megadrive:") for e in errs)


def test_schema3_launcher_fields():
    # lume-launcher D5, D11: every system has a Dock abbreviation; love and ports have no
    # libretro core and one native runner each
    by_id = {s["id"]: s for s in CAT["systems"]}
    assert by_id["snes"]["abbr"] == "SNES" and by_id["psx"]["abbr"] == "PS1"
    assert len({s["abbr"] for s in CAT["systems"]}) == len(CAT["systems"])
    assert by_id["love"]["extensions"] == ["love"] and by_id["love"]["core"] is None
    assert by_id["ports"]["extensions"] == ["sh"] and by_id["ports"]["core"] is None
    assert catalog.emulators(by_id["love"], "armv7") == [{"runner": "love"}]
    # game-experience-tuning D18 (18.3a): the Ports go through port-run
    assert catalog.emulators(by_id["ports"], "aarch64") == [{"runner": "port"}]


def test_emulators_derived_from_core_fields():
    # the two forms agree: the libretro emulators are the default core of the architecture
    # first, then the other cores of the system, and lume-playlists keeps using `core`
    by_id = {s["id"]: s for s in CAT["systems"]}
    assert catalog.emulators(by_id["nes"], "x86_64") == [{"runner": "retroarch", "core": "fceumm_lume"}]
    assert catalog.emulators(by_id["segacd"], "armv7") == [
        {"runner": "retroarch", "core": "genesis_plus_gx_lume"}]
    # only the arcade keeps its alternatives (the user, 2026-12-21)
    assert catalog.emulators(by_id["neogeo"], "aarch64") == [
        {"runner": "retroarch", "core": "fbalpha2012_lume"},
        {"runner": "retroarch", "core": "fbneo_pgo_lume"},
        {"runner": "retroarch", "core": "fbneo"}]
    assert {s["id"] for s in CAT["systems"] if s["alt_cores"]} == {
        "arcade", "cps1", "cps2", "cps3", "neogeo"}
    for s in CAT["systems"]:
        for arch in ("x86_64", "aarch64", "armv7"):
            emus = catalog.emulators(s, arch)
            if s["id"] == "saturn":    # one emulator per console, none in the vm
                assert emus == {"armv7": [{"runner": "retroarch", "core": "yabause"}],
                                "aarch64": [{"runner": "saturn"}]}.get(arch, [])
                continue
            assert emus, s["id"]
            if s["core"] is not None:
                assert emus[0] == {"runner": "retroarch", "core": catalog.default_core(s, arch)}
                # the core of another architecture is not an alternative here
                assert {e["core"] for e in emus if "core" in e} == {
                    catalog.default_core(s, arch), s["core"], *s["alt_cores"]}


def test_image_runners_are_valid():
    runners = catalog.load_runners()
    assert set(runners) == {"retroarch", "love", "sh", "port", "ppsspp", "saturn"}
    for r in runners.values():
        assert catalog.validate_runner(r) == [], r["id"]
    assert runners["retroarch"]["kind"] == "libretro"
    assert runners["retroarch"]["quit"] == "retroarch-cmd"
    assert runners["love"]["quit"] == runners["sh"]["quit"] == runners["port"]["quit"] == "sigterm"
    # the port runner (D18): port-run of lume-games, executable, given the script
    assert runners["port"]["kind"] == "native" and runners["port"]["timeout"] == 3
    assert runners["port"]["exec"] == ["/usr/libexec/lume/port-run", "{rom}"]
    port_run = REPO_ROOT / "aports/lume-games/files/usr/libexec/lume/port-run"
    assert port_run.is_file() and port_run.stat().st_mode & 0o111
    # lume-hud-actions D3: RetroArch declares every action and the overlay; the native
    # runners declare nothing (the system freezes them for the menu)
    assert runners["retroarch"]["overlay"] == "retroarch"
    assert runners["retroarch"]["actions"] == {
        "pause": "retroarch-pause", "app_menu": "retroarch-cmd:MENU_TOGGLE",
        "reset": "retroarch-cmd:RESET", "save_state": "retroarch-cmd:SAVE_STATE",
        "load_state": "retroarch-cmd:LOAD_STATE", "screenshot": "retroarch-cmd:SCREENSHOT"}
    for native in ("love", "sh", "port"):
        assert "actions" not in runners[native] and "overlay" not in runners[native]
    # the PSP (psp-n64-portmaster D9): the PPSSPP standalone app through ppsspp-run; Fn+B
    # (app_menu) taps Escape on lume-input's "Lume Keys", PPSSPP's pause menu
    assert runners["ppsspp"]["kind"] == "native" and runners["ppsspp"]["quit"] == "sigterm"
    # and the system's save state slots (2.16): F2 and F4 on lume-input's "Lume Keys"
    assert runners["ppsspp"]["actions"] == {"app_menu": "key:KEY_ESC", "save_state": "key:KEY_F2",
                                            "load_state": "key:KEY_F4"}
    assert "overlay" not in runners["ppsspp"]
    assert catalog.action_error("app_menu", "pad:KEY_ESC") is not None
    assert catalog.action_error("app_menu", "pad:BTN_MODE") is None
    assert runners["ppsspp"]["exec"] == ["/usr/libexec/lume/ppsspp-run", "{rom}"]
    ppsspp_run = REPO_ROOT / "aports/lume-games/files/usr/libexec/lume/ppsspp-run"
    assert ppsspp_run.is_file() and ppsspp_run.stat().st_mode & 0o111
    # the Saturn of the R36S (saturn-emulator D7) takes the same keys
    saturn = runners["saturn"]
    assert (saturn["kind"], saturn["quit"], saturn["timeout"]) == ("native", "sigterm", 10)
    assert saturn["actions"] == runners["ppsspp"]["actions"] and "overlay" not in saturn
    assert saturn["exec"] == ["/usr/libexec/lume/saturn-run", "{rom}"]
    saturn_run = REPO_ROOT / "aports/lume-games/files/usr/libexec/lume/saturn-run"
    assert saturn_run.is_file() and saturn_run.stat().st_mode & 0o111


def test_validator_refuses_missing_runner():
    # game-library: an emulator citing a runner that is not installed fails the build
    bad = copy.deepcopy(CAT)
    next(s for s in bad["systems"] if s["id"] == "love")["emulators"] = [{"runner": "nope"}]
    errs = catalog.validate(bad)
    assert any(e.startswith("love:") and "nope" in e for e in errs)
    runners = catalog.load_runners()
    del runners["retroarch"]
    assert any("runner retroarch is missing" in e for e in catalog.validate(CAT, runners))


def test_validator_keeps_the_two_forms_apart():
    bad = copy.deepcopy(CAT)
    by_id = {s["id"]: s for s in bad["systems"]}
    by_id["snes"]["emulators"] = [{"runner": "retroarch", "core": "fceumm_lume"}]
    by_id["love"]["emulators"] = []
    by_id["ports"]["emulators"] = [{"runner": "sh", "core": "fceumm_lume"}]
    by_id["gba"]["abbr"] = "GAMEBOY"
    errs = catalog.validate(bad)
    assert any(e.startswith("snes:") and "core/alt_cores" in e for e in errs)
    assert any(e.startswith("love:") and "needs emulators" in e for e in errs)
    assert any(e.startswith("ports:") and "takes no core" in e for e in errs)
    assert any(e.startswith("gba:") and "abbr" in e for e in errs)


def test_validator_refuses_bad_runner():
    base = {"id": "x", "kind": "native", "exec": ["/bin/x", "{rom}"], "quit": "sigterm",
            "timeout": 3}
    assert catalog.validate_runner(base) == []
    cases = {
        "exec": [],
        "kind": "wine",
        "quit": "kill",
        "timeout": 0,
    }
    for field, value in cases.items():
        r = dict(base, **{field: value})
        assert catalog.validate_runner(r), field
    assert any("unknown placeholder" in e for e in
               catalog.validate_runner(dict(base, exec=["/bin/x", "{game}"])))
    assert any("whole argument" in e for e in
               catalog.validate_runner(dict(base, exec=["/bin/x", "--rom={rom}"])))
    assert any("absolute" in e for e in catalog.validate_runner(dict(base, exec=["x"])))
    # actions and overlay: the same rules as lume-core's ActionForm::parse
    ok = dict(base, overlay="retroarch", actions={"pause": "retroarch-pause", "reset": "key:KEY_F2",
                                                  "screenshot": "signal:SIGUSR1"})
    assert catalog.validate_runner(ok) == []
    for actions, why in (({"save_state": "retroarch-pause"}, "only for pause"),
                         ({"reset": "key:BTN_A"}, "KEY_"),
                         ({"reset": "signal:SIGKILL"}, "unknown signal"),
                         ({"reset": "retroarch-cmd:reset"}, "upper-case"),
                         ({"rewind": "retroarch-cmd:REWIND"}, "unknown action")):
        assert any(why in e for e in catalog.validate_runner(dict(base, actions=actions))), why
    assert any("unknown overlay" in e for e in catalog.validate_runner(dict(base, overlay="sdl")))
    assert any("unknown field" in e for e in catalog.validate_runner(dict(base, shell=True)))


def test_new_folders_created_without_deleting(tmp_path):
    # love/ and ports/ come from the catalog ids, like every other system folder; an old
    # card keeps its games
    from lume_tool import flash

    old = tmp_path / "roms/megadrive"
    old.mkdir(parents=True)
    (old / "game.md").write_bytes(b"x")
    flash.populate_roms(tmp_path)
    assert (tmp_path / "roms/love").is_dir() and (tmp_path / "roms/ports").is_dir()
    # psp-n64-portmaster 2.4: the new systems get their folders the same way
    assert (tmp_path / "roms/n64").is_dir() and (tmp_path / "roms/psp").is_dir()
    # doom-core: the Doom folder too; msx-core: the MSX and ColecoVision ones
    assert (tmp_path / "roms/doom").is_dir() and (tmp_path / "roms/msx").is_dir()
    assert (tmp_path / "roms/msx2").is_dir()
    assert (tmp_path / "roms/colecovision").is_dir()
    # wonderswan-core: and the WonderSwan one
    assert (tmp_path / "roms/wonderswan").is_dir()
    # neogeo-pocket-core: and the Neo Geo Pocket ones; saturn-emulator: the Saturn one, created
    # while the system is still hidden
    assert (tmp_path / "roms/saturn").is_dir()
    assert (tmp_path / "roms/ngp").is_dir() and (tmp_path / "roms/ngpc").is_dir()
    assert (old / "game.md").read_bytes() == b"x"


def test_scan_depth_only_on_ports_and_validated():
    # scan_depth is optional: only ports (helper scripts live in subfolders) sets it
    assert {s["id"]: s["scan_depth"] for s in CAT["systems"] if "scan_depth" in s} == {"ports": 0}
    assert catalog.validate(CAT) == []
    bad = copy.deepcopy(CAT)
    next(s for s in bad["systems"] if s["id"] == "ports")["scan_depth"] = 9
    next(s for s in bad["systems"] if s["id"] == "nes")["scan_depth"] = "1"
    errs = catalog.validate(bad)
    assert any(e.startswith("ports:") and "scan_depth" in e for e in errs)
    assert any(e.startswith("nes:") and "scan_depth" in e for e in errs)


HANDHELDS = {"gamegear", "gb", "gbc", "gba", "psp", "wonderswan", "ngp", "ngpc", "tamagotchi"}
ARCADE = {"arcade", "cps1", "cps2", "cps3", "neogeo"}


def test_screen_aspect_on_the_tv_consoles_and_validated():
    # TV consoles say 4:3 (save state pictures come at the core's raw size, 160x228 on the
    # Atari 2600); handhelds, native games and arcade (vertical games) keep the file's shape
    aspects = {s["id"]: s.get("screen_aspect") for s in CAT["systems"]}
    assert {k for k, v in aspects.items() if v is None} == HANDHELDS | ARCADE | {"love", "ports"}
    assert {v for v in aspects.values() if v is not None} == {"4:3"}
    bad = copy.deepcopy(CAT)
    next(s for s in bad["systems"] if s["id"] == "nes")["screen_aspect"] = "4x3"
    next(s for s in bad["systems"] if s["id"] == "snes")["screen_aspect"] = "0:3"
    next(s for s in bad["systems"] if s["id"] == "psx")["screen_aspect"] = 1.33
    errs = catalog.validate(bad)
    for sid in ("nes", "snes", "psx"):
        assert any(e.startswith(f"{sid}:") and "screen_aspect" in e for e in errs)


def test_smoothing_defaults_of_the_systems():
    # the user, 2026-12-28: every handheld, arcade and table console of RetroArch, not the Atari;
    # the PSP, LÖVE and the ports are not RetroArch's (picture-smoothing D7); absent = off
    assert {s["id"] for s in CAT["systems"] if s.get("smooth") != "soft"} == {"atari2600", "psp", "love", "ports"}
    # the monochrome Tamagotchi models (ROMs of up to 640 KB) keep their dots; the colour ones have 4 MB or more
    assert {s["id"]: s["smooth_min_size"] for s in CAT["systems"] if "smooth_min_size" in s} == {"tamagotchi": 700000}
    cat = copy.deepcopy(CAT)
    tama = next(s for s in cat["systems"] if s["id"] == "tamagotchi")
    for bad in (0, -1, True, "700000", None):
        tama["smooth_min_size"] = bad
        assert any(e.startswith("tamagotchi:") and "smooth_min_size" in e for e in catalog.validate(cat)), bad
    tama["smooth_min_size"] = 700000
    del tama["smooth"]
    assert any("smooth_min_size" in e for e in catalog.validate(cat))


def test_smoothing_valid_absent_and_invalid():
    cat = copy.deepcopy(CAT)
    nes = next(s for s in cat["systems"] if s["id"] == "nes")
    del nes["smooth"]
    assert catalog.validate(cat) == []
    for good in ("off", "soft"):
        nes["smooth"] = good
        assert catalog.validate(cat) == []
    for bad in ("blurry", "sharp", "Soft", "", True, None, ["soft"], {}):
        nes["smooth"] = bad
        errs = catalog.validate(cat)
        assert any(e.startswith("nes:") and "smooth" in e for e in errs), bad


def test_key_map_only_on_the_bluemsx_systems():
    # msx-core 5.3: the Controls line of the Lume menu; absent = no line
    assert {s["id"]: s["key_map"] for s in CAT["systems"] if "key_map" in s} == {
        "msx": "msx", "msx2": "msx", "colecovision": "colecovision"}
    cat = copy.deepcopy(CAT)
    snes = next(s for s in cat["systems"] if s["id"] == "snes")
    snes["key_map"] = "msx"
    assert catalog.validate(cat) == []
    for bad in ("MSX", "", True, None, ["msx"], {}):
        snes["key_map"] = bad
        errs = catalog.validate(cat)
        assert any(e.startswith("snes:") and "key_map" in e for e in errs), bad


def test_tamagotchi_is_one_system_that_needs_the_right_time():
    # tamagotchi-core D1, D2, D4
    by_id = {s["id"]: s for s in CAT["systems"]}
    tama = by_id["tamagotchi"]
    assert (tama["name"], tama["abbr"], tama["core"]) == ("Tamagotchi", "TAMA", "tamagotchi")
    assert tama["extensions"] == ["b", "bin", "rom", "u4", "u5", "zip", "7z"]
    assert tama["bios"] == [] and tama["alt_cores"] == []
    assert [i for i, s in by_id.items() if s.get("needs_clock")] == ["tamagotchi"]
    cat = copy.deepcopy(CAT)
    nes = next(s for s in cat["systems"] if s["id"] == "nes")
    for bad in (False, "yes", 1.5, None):
        nes["needs_clock"] = bad
        assert any(e.startswith("nes:") and "needs_clock" in e for e in catalog.validate(cat)), bad


def test_the_border_of_the_handhelds():
    # the user, 2026-12-28. Not the Game Gear: its picture is 4:3 and fills the screen
    on = {s["id"]: s["border"] for s in CAT["systems"] if "border" in s}
    assert on == {i: i for i in ("gb", "gbc", "gba", "wonderswan", "ngp", "ngpc", "tamagotchi")}
    cat = copy.deepcopy(CAT)
    nes = next(s for s in cat["systems"] if s["id"] == "nes")
    for bad in ("", "../x", "a b", "gb\n", True, None):
        nes["border"] = bad
        assert any(e.startswith("nes:") and "border" in e for e in catalog.validate(cat)), bad


def test_x_and_y_are_the_turbo_where_the_pad_has_two_buttons():
    # the user, 2026-12-27. Not the WonderSwan (X and Y are buttons of the upright games), nor
    # the MSX and the ColecoVision (keys)
    on = [s["id"] for s in CAT["systems"] if s.get("turbo_xy")]
    assert on == ["nes", "mastersystem", "gamegear", "sg1000", "gb", "gbc", "gba", "ngp",
                  "ngpc", "pcengine", "pcenginecd"]
    cat = copy.deepcopy(CAT)
    by_id = {s["id"]: s for s in cat["systems"]}
    for bad in (False, "yes", 1, None):
        by_id["snes"]["turbo_xy"] = bad
        assert any(e.startswith("snes:") and "turbo_xy" in e for e in catalog.validate(cat)), bad
    del by_id["snes"]["turbo_xy"]
    by_id["msx"]["turbo_xy"] = True
    assert any(e.startswith("msx:") and "turbo_xy" in e for e in catalog.validate(cat))


def saturn_of(cat: dict) -> dict:
    return next(s for s in cat["systems"] if s["id"] == "saturn")


def hidden_saturn() -> dict:
    """The catalog with the Saturn as it was before its emulators: offered on no console."""
    cat = copy.deepcopy(CAT)
    s = saturn_of(cat)
    s.update(core_by_arch={}, emulators_by_arch={})
    # the pads are wired to the emulators
    del s["pads"], s["pad_wires"]
    return cat


def shown_on(system: dict) -> set[str]:
    return {a for a in ("x86_64", "aarch64", "armv7") if catalog.offered(system, a)}


def test_saturn_is_offered_on_both_consoles():
    s = saturn_of(CAT)
    assert (s["name"], s["abbr"], s["screen_aspect"]) == ("Sega Saturn", "SAT", "4:3")
    assert s["extensions"] == ["chd", "cue", "ccd", "mds", "m3u"]
    assert [b["required"] for b in s["bios"]] == [False]    # the choice of the BIOS is task 3.2
    assert shown_on(s) == {"aarch64", "armv7"}
    # every system is offered somewhere, and one without emulators would be hidden, not an error
    assert [x["id"] for x in CAT["systems"] if not shown_on(x)] == []
    assert catalog.validate(hidden_saturn()) == [] and not shown_on(saturn_of(hidden_saturn()))


def test_a_system_turned_on_for_the_r36s_only():
    cat = hidden_saturn()
    saturn_of(cat)["emulators_by_arch"] = {"aarch64": [{"runner": "saturn"}]}
    assert catalog.validate(cat) == []
    assert shown_on(saturn_of(cat)) == {"aarch64"}
    assert catalog.emulators(saturn_of(cat), "aarch64") == [{"runner": "saturn"}]


def test_a_system_turned_on_for_the_ga36_only_and_then_both():
    cat = hidden_saturn()
    cat["cores"]["standin"] = {"package": "libretro-standin", "file": "standin_libretro.so"}
    s = saturn_of(cat)
    s["core_by_arch"] = {"armv7": "standin"}
    assert catalog.validate(cat) == []
    assert shown_on(s) == {"armv7"}
    assert catalog.emulators(s, "armv7") == [{"runner": "retroarch", "core": "standin"}]
    assert "libretro-standin" in catalog.referenced_packages(cat)
    # both approved: one emulator on each console
    s["emulators_by_arch"] = {"aarch64": [{"runner": "saturn"}]}
    assert catalog.validate(cat) == []
    for arch in ("aarch64", "armv7"):
        assert len(catalog.emulators(s, arch)) == 1, arch


def test_a_cartridge_with_a_chip_has_its_core_only_where_it_was_measured():
    assert {s["id"]: s["chip_cores"] for s in CAT["systems"] if "chip_cores" in s} == {
        "megadrive": {"svp": {"aarch64": "picodrive_lume"}}}
    cat = copy.deepcopy(CAT)
    md = next(s for s in cat["systems"] if s["id"] == "megadrive")
    for bad in ({}, [], {"dsp": {"aarch64": "picodrive_lume"}}, {"svp": {}}, {"svp": "picodrive_lume"},
                {"svp": {"mips": "picodrive_lume"}}, {"svp": {"aarch64": "nope"}}):
        md["chip_cores"] = bad
        assert any(e.startswith("megadrive:") and "chip_cores" in e for e in catalog.validate(cat)), bad
    cat["cores"]["standin"] = {"package": "libretro-standin", "file": "standin_libretro.so"}
    md["chip_cores"] = {"svp": {"aarch64": "standin"}}
    assert "libretro-standin" in catalog.referenced_packages(cat)


def test_validator_checks_the_emulators_by_arch():
    for bad, why in (({"mips": [{"runner": "love"}]}, "emulators_by_arch"),
                     ([{"runner": "love"}], "emulators_by_arch"),
                     ({"aarch64": []}, "with none"),
                     ({"aarch64": [{"runner": "nope"}]}, "not installed"),
                     ({"aarch64": [{"runner": "retroarch"}]}, "core/alt_cores")):
        cat = hidden_saturn()
        saturn_of(cat)["emulators_by_arch"] = bad
        errs = catalog.validate(cat)
        assert any(e.startswith("saturn:") and why in e for e in errs), (bad, errs)
    # without the mark, a system with no emulator is still a mistake
    cat = hidden_saturn()
    del saturn_of(cat)["emulators_by_arch"]
    assert any(e.startswith("saturn:") and "needs emulators" in e for e in catalog.validate(cat))


def test_validator_romset_must_be_null_or_text():
    bad = copy.deepcopy(CAT)
    next(s for s in bad["systems"] if s["id"] == "nes")["romset"] = ""
    del next(s for s in bad["systems"] if s["id"] == "gb")["romset"]
    errs = catalog.validate(bad)
    assert any(e.startswith("nes:") and "romset" in e for e in errs)
    assert any(e.startswith("gb:") for e in errs)


# lume-link D5: two-pad systems link by RetroArch's input sync netplay (docs/LUME-LINK.md,
# "Multijogador por netplay"): system -> the cores with the `pads` mode
ARCADE_BOARDS = ("arcade", "cps1", "cps2", "cps3", "neogeo")
PADS = {
    "nes": {"fceumm_lume"},
    "snes": {"snes9x2005_plus_lume"},
    "mastersystem": {"genesis_plus_gx_lume"},
    "megadrive": {"genesis_plus_gx_lume"},
    "sg1000": {"genesis_plus_gx_lume"},
    "segacd": {"genesis_plus_gx_lume"},
    "sega32x": {"picodrive_lume"},
    "pcengine": {"mednafen_pce_fast"},
    "pcenginecd": {"mednafen_pce_fast"},
    "atari2600": {"stella_lume"},
    "psx": {"pcsx_rearmed_lume"},
    # MAME 2003-Plus ("basic") is below the "deterministic" of RetroArch's netplay; FB Alpha 2012
    # reaches it in its Lume build (the QSound state patch, lume-link), the default of the boards
    # but CPS-3, which only FinalBurn Neo runs
    **{board: {"fbneo", "fbneo_pgo_lume"} | ({"fbalpha2012_lume"} if board != "cps3" else set())
       for board in ARCADE_BOARDS},
}
# modes only between consoles of one architecture: none. Genesis Plus GX left with lume-link 11.7
# (its _lume builds write the same state on 32 and 64 bits), PicoDrive with 11.6 (5 min between
# the GA36 and the R36S in step, at most 26 bytes of the state apart; the user, 2026-12-23)
SAME_ARCH = set()
# the match is paused (lume-link 11.11, the user, 2026-12-22): the center stays below full speed,
# and the GA36 runs out of memory as the PS1 center. The 32X came back with picodrive's patch 0002
# and its profile (11.12, 2026-12-23: 49.7 of 50 fps)
PAUSED = {"segacd", "psx"}
# heavy on the GA36: a replayed frame costs more, so the latency starts at 2 frames
HEAVY = {"pcsx_rearmed_lume", "fbneo", "fbneo_pgo_lume"}


def test_two_pad_systems_have_the_input_mode_on_their_cores():
    for s in CAT["systems"]:
        for arch in ("armv7", "aarch64"):
            for e in catalog.emulators(s, arch):
                modes = catalog.link_modes(CAT, s["id"], e["core"]) if "core" in e else []
                if s["id"] in PAUSED and e.get("core") in PADS[s["id"]]:
                    # kept in the catalog, offered nowhere
                    raw = CAT["cores"][e["core"]]["link"]
                    assert modes == [] and any(s["id"] in m.get("paused", []) for m in raw), s["id"]
                elif e.get("core") in PADS.get(s["id"], ()):
                    assert [m["id"] for m in modes] == ["pads"], (s["id"], e["core"])
                    m = modes[0]
                    same = ["core_version", "game"] + (["arch"] if e["core"] in SAME_ARCH else [])
                    assert (m["max"], m["how"], m["same"]) == (2, "input", same), (s["id"], e["core"])
                elif s["id"] not in ("gba", "gb", "gbc", *NEW_MATCHES) and e.get("core") != "parallel_n64_lume":
                    # gba (gpsp, netpacket) is task 7.3; gb and gbc have the cable (8.1); the
                    # N64 has the input lockstep of parallel_n64_lume (12.6)
                    assert modes == [], (s["id"], e["core"])
    # the core of the Master System also runs the Game Gear, which has no second pad
    assert catalog.link_modes(CAT, "gamegear", "genesis_plus_gx_lume") == []
    # GBA: the link cable of the gpsp patch, over RetroArch's netpacket (lume-link 10.3, 5.5)
    # and, after it, the single-pak start: only the host has the game (P-150)
    gba, single = catalog.link_modes(CAT, "gba", "gpsp_lume")
    assert (gba["id"], gba["max"], gba["how"], gba["same"]) == ("cable", 4, "netpacket", ["core_version"])
    assert not catalog.content_host(gba)
    assert (single["id"], single["max"], single["how"], single["same"]) == (
        "single-pak", 4, "netpacket", ["core_version"])
    assert catalog.content_host(single) and single["bios"] == ["gba_bios.bin"]
    # N64: the input lockstep inside parallel_n64_lume over the netpacket, same game, up to 4 (12.6)
    [n64] = catalog.link_modes(CAT, "n64", "parallel_n64_lume")
    assert (n64["id"], n64["max"], n64["how"], n64["same"]) == (
        "pads", 4, "netpacket", ["core_version", "game"])
    assert catalog.retroarch_lines(n64) == []
    # Doom: one player per console in the core, its multiplayer is Doom's own network game
    assert catalog.link_modes(CAT, "doom", "prboom_lto_lume") == []


def test_every_two_pad_system_links_on_its_default_core_but_the_fb_alpha_boards():
    for s in CAT["systems"]:
        if s["id"] not in PADS or s["id"] in PAUSED:
            continue
        for arch in ("armv7", "aarch64"):
            core = catalog.default_core(s, arch)
            modes = catalog.link_modes(CAT, s["id"], core)
            assert [m["id"] for m in modes] == ["pads"], (s["id"], arch, core)


def test_heavy_cores_start_with_more_input_latency():
    for core, c in CAT["cores"].items():
        for m in c.get("link", []):
            if m["how"] != "input":
                continue
            lines = catalog.retroarch_lines(m)
            low = "2" if core in HEAVY else "1"
            assert f'netplay_input_latency_frames_min = "{low}"' in lines, core
            assert 'netplay_input_latency_frames_range = "2"' in lines, core
            assert 'run_ahead_enabled = "false"' in lines, core


def test_input_mode_settings_for_a_weak_console():
    lines = catalog.retroarch_lines(catalog.link_modes(CAT, "snes", "snes9x2005_plus_lume")[0])
    # run ahead would take its frames from the netplay latency (an unsigned underflow)
    assert 'run_ahead_enabled = "false"' in lines and 'preemptive_frames_enable = "false"' in lines
    # a latency that can grow, so the Cortex-A7 does not replay frames after every late input
    assert 'netplay_input_latency_frames_min = "1"' in lines
    assert 'netplay_input_latency_frames_range = "2"' in lines
    # the console's own pad drives the player the host gives it
    assert 'netplay_client_swap_input = "true"' in lines


def test_a_paused_system_keeps_its_mode_and_is_offered_nowhere():
    mode = {"id": "pads", "max": 2, "how": "input", "same": ["core_version", "game"],
            "systems": ["nes", "snes"], "paused": ["snes"]}
    assert catalog.link_errors("c", [mode], {"nes", "snes"}) == []
    cat = {"cores": {"c": {"link": [mode]}}}
    assert catalog.link_modes(cat, "nes", "c") == [mode]
    assert catalog.link_modes(cat, "snes", "c") == []
    for bad in (["gba"], "snes", ["snes", "snes"], [1]):
        errs = catalog.link_errors("c", [{**mode, "paused": bad}], {"nes", "snes"})
        assert any("paused must be" in e for e in errs), bad


# neogeo-pocket-core 4.4: on since 2026-12-26 (the user)
NEW_MATCHES = {"ngp": "mednafen_ngp_lto_lume", "ngpc": "mednafen_ngp_lto_lume",
               "wonderswan": "mednafen_wswan_lume",
               "msx": "bluemsx_lto_lume", "msx2": "bluemsx_lto_lume",
               "colecovision": "bluemsx_lto_lume"}


def test_the_new_matches_are_offered_with_their_mode():
    for sid, core in NEW_MATCHES.items():
        [m] = catalog.link_modes(CAT, sid, core)
        want = (("pads", ["core_version", "game"]) if core == "bluemsx_lto_lume"
                else ("cable", ["core_version"]))
        assert (m["id"], m["same"], m["max"], m["how"]) == (*want, 2, "netpacket"), sid
    # one mode for both Neo Geo Pockets: the real cable joins them
    assert catalog.link_modes(CAT, "ngp", NEW_MATCHES["ngp"]) == catalog.link_modes(
        CAT, "ngpc", NEW_MATCHES["ngpc"])
    [cable] = catalog.link_modes(CAT, "ngp", NEW_MATCHES["ngp"])
    assert catalog.retroarch_lines(cable) == [], "the running game links: no setting of its own"


def test_the_msx_match_wants_the_same_machine_and_no_state_of_retroarch():
    [m] = CAT["cores"]["bluemsx_lto_lume"]["link"]
    assert set(catalog.retroarch_lines(m)) == {
        'savestate_auto_save = "false"', 'run_ahead_enabled = "false"',
        'preemptive_frames_enable = "false"'}
    assert m["game_id"] == "content"
    # every BIOS file the systems name is compared
    for s in CAT["systems"]:
        if s["id"] in ("msx", "msx2", "colecovision"):
            names = {f for b in s["bios"] for f in b["files"]}
            assert names <= set(m["bios_same"][s["id"]]), s["id"]
    assert {"bluemsx_msxtype", "bluemsx_cartmapper", "bluemsx_vdp_synctype"} <= set(m["options_same"])


def test_validator_checks_what_else_must_be_equal():
    ok = {"id": "p", "max": 2, "how": "netpacket", "same": ["core_version", "game"],
          "game_id": "content", "bios_same": {"msx": ["MSX.rom"]}, "options_same": {"a_b": "Auto"}}
    assert catalog.link_errors("c", [ok], {"msx"}) == []
    for change, why in [
        ({"same": ["core_version"]}, "need the same game"),
        ({"game_id": "header"}, "game_id must be"),
        ({"bios_same": {"nes": ["a.rom"]}}, "bios_same must map"),
        ({"bios_same": {"msx": []}}, "bios_same must map"),
        ({"bios_same": {"msx": ["../a.rom"]}}, "bios_same must map"),
        ({"bios_same": ["MSX.rom"]}, "bios_same must map"),
        ({"options_same": {"a": 'x"y'}}, "options_same must map"),
    ]:
        errs = catalog.link_errors("c", [{**ok, **change}], {"msx"})
        assert any(why in e for e in errs), (change, errs)


def test_validator_checks_the_link_modes():
    assert catalog.link_errors("c", [{"id": "pads", "max": 2, "how": "input",
                                      "same": ["core_version", "game"]}], {"nes"}) == []
    assert catalog.link_errors("c", [{"id": "pads", "max": 2, "how": "input",
                                      "same": ["core_version", "game", "arch"]}], {"nes"}) == []
    cases = [
        ([], "non-empty list"),
        ([{"id": "pads", "max": 2, "how": "input"}], "fields must be"),
        ([{"id": "pads", "max": 2, "how": "input", "same": ["core_version", "game"], "x": 1}], "fields must be"),
        ([{"id": "a b", "max": 2, "how": "input", "same": ["core_version", "game"]}], "id must be"),
        ([{"id": "p", "max": 1, "how": "input", "same": ["core_version", "game"]}], "max must be"),
        ([{"id": "p", "max": True, "how": "input", "same": ["core_version", "game"]}], "max must be"),
        ([{"id": "p", "max": 2, "how": "radio", "same": ["core_version"]}], "how must be"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["save"]}], "same must be"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["game"]}], "core_version"),
        ([{"id": "p", "max": 2, "how": "input", "same": ["core_version"]}], "same game"),
        ([{"id": "p", "max": 2, "how": "input", "same": ["core_version", "game"], "systems": ["gb"]}], "systems must be"),
        ([{"id": "p", "max": 2, "how": "input", "same": ["core_version", "game"],
           "retroarch": {"netplay_check_frames": 'x"y'}}], "retroarch must"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["core_version"]}] * 2, "repeated id"),
        # P-150: only the host has the game
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["core_version"], "content": "some"}],
         "content must be"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["core_version"], "bios": ["a.bin"]}],
         "only a content host mode has bios"),
        ([{"id": "p", "max": 2, "how": "input", "same": ["core_version", "game"], "content": "host"}],
         "is netpacket"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["core_version", "game"],
           "content": "host"}], "same game"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["core_version"], "content": "host",
           "bios": ["../a.bin"]}], "bios must be"),
        ([{"id": "p", "max": 2, "how": "netpacket", "same": ["core_version"], "content": "host",
           "bios": ["a.bin", "a.bin"]}], "bios must be"),
    ]
    assert catalog.link_errors("c", [{"id": "p", "max": 4, "how": "netpacket", "same": ["core_version"],
                                      "content": "host", "bios": ["gba_bios.bin"]}], {"nes"}) == []
    assert catalog.link_errors("c", [{"id": "p", "max": 4, "how": "netpacket", "same": ["core_version"],
                                      "content": "all"}], {"nes"}) == []
    for modes, why in cases:
        errs = catalog.link_errors("c", modes, {"nes"})
        assert any(e.startswith("core c:") and why in e for e in errs), (modes, errs)
    bad = copy.deepcopy(CAT)
    bad["cores"]["fceumm_lume"]["link"][0]["systems"] = ["snes"]
    bad["cores"]["fbalpha2012_lume"]["extra"] = 1
    errs = catalog.validate(bad)
    assert any(e.startswith("core fceumm_lume: link mode pads: systems") for e in errs)
    assert any(e.startswith("core fbalpha2012_lume: fields") for e in errs)


def test_love_links_by_its_runner_and_the_game_plays_the_network():
    # lume-link 13.2: a native runner's own link mode, the runner's id standing for the core
    assert catalog.link_modes(CAT, "love", "love") == [
        {"id": "lan", "max": 4, "how": "game", "same": ["core_version", "game"]}]
    assert catalog.link_modes(CAT, "ports", "sh") == []
    runners = catalog.load_runners()
    cases = [
        ({"retroarch": [{"id": "lan", "max": 2, "how": "game", "same": ["core_version"]}]},
         "runner_links retroarch: not a native runner"),
        ({"nope": [{"id": "lan", "max": 2, "how": "game", "same": ["core_version"]}]},
         "runner_links nope: not a native runner"),
        # a game mode is for a native runner only, and a core's ways are not for a runner
        ({"love": [{"id": "lan", "max": 2, "how": "input", "same": ["core_version", "game"]}]},
         "how must be one of ['game']"),
        ({"love": [{"id": "lan", "max": 2, "how": "game", "same": ["core_version"],
                    "retroarch": {"netplay_check_frames": "0"}}]}, "a game mode has no retroarch"),
        ([], "runner_links must be an object"),
    ]
    for links, why in cases:
        bad = copy.deepcopy(CAT)
        bad["runner_links"] = links
        errs = catalog.validate(bad, runners)
        assert any(why in e for e in errs), (links, errs)
    assert any("how must be one of" in e for e in catalog.link_errors(
        "c", [{"id": "p", "max": 2, "how": "game", "same": ["core_version"]}], {"nes"}))


# lume-link 8.1: GB and GBC link by gambatte's own network cable
GB_LINK = {"center": {"gambatte_gb_link_mode": "Network Server",
                      "gambatte_gb_link_network_server_ip_1": "{server_ip_digit_1}"},
           "member": {"gambatte_gb_link_mode": "Network Client"}}


def test_gb_and_gbc_link_by_the_gambatte_cable():
    by_id = {s["id"]: s for s in CAT["systems"]}
    for sid in ("gb", "gbc"):
        # one core per system: the build with the link patch, on both consoles
        assert by_id[sid]["core"] == "gambatte_lume" and by_id[sid]["alt_cores"] == []
        modes = catalog.link_modes(CAT, sid, "gambatte_lume")
        assert [m["id"] for m in modes] == ["cable"]
        m = modes[0]
        # trades between different games of a family: only the core version must match
        assert (m["max"], m["how"], m["same"]) == (2, "core_options", ["core_version"])
        assert "retroarch" not in m
    assert "gambatte" not in CAT["cores"]


def test_gb_cable_options_per_role():
    m = catalog.link_modes(CAT, "gb", "gambatte_lume")[0]
    center = catalog.core_option_values(m, "center", "10.55.8.213")
    member = catalog.core_option_values(m, "member", "10.55.8.214")
    assert center["gambatte_gb_link_mode"] == "Network Server"
    assert member["gambatte_gb_link_mode"] == "Network Client"
    # the port of the match, one of the values gambatte offers (56400 to 56420)
    assert center["gambatte_gb_link_network_port"] == member["gambatte_gb_link_network_port"] == "56400"
    # the address in 12 one-digit options; the center listens on it (only the link interface)
    def address(opts):
        digits = "".join(opts[f"gambatte_gb_link_network_server_ip_{i}"] for i in range(1, 13))
        return ".".join(str(int(digits[i:i + 3])) for i in range(0, 12, 3))
    assert address(center) == "10.55.8.213" and address(member) == "10.55.8.214"
    assert center["gambatte_gb_link_network_server_ip_4"] == "0"   # 010.055.008.213
    assert center["gambatte_gb_link_network_server_ip_10"] == "2"
    lines = catalog.core_option_lines(m, "member", "192.168.0.1")
    assert 'gambatte_gb_link_mode = "Network Client"' in lines
    assert 'gambatte_gb_link_network_server_ip_1 = "1"' in lines
    assert len(lines) == 14
    for bad_role, bad_ip in (("host", "10.0.0.1"), ("center", "10.0.0.256"), ("center", "::1")):
        try:
            catalog.core_option_values(m, bad_role, bad_ip)
        except ValueError:
            continue
        raise AssertionError((bad_role, bad_ip))


def test_validator_checks_the_core_options_modes():
    ok = {"id": "cable", "max": 2, "how": "core_options", "same": ["core_version"],
          "core_options": GB_LINK}
    assert catalog.link_errors("c", [ok], {"gb"}) == []
    cases = [
        ({k: v for k, v in ok.items() if k != "core_options"}, "core_options must map"),
        ({**ok, "core_options": {"center": GB_LINK["center"]}}, "core_options must map"),
        ({**ok, "core_options": {**GB_LINK, "member": {}}}, "core_options must map"),
        ({**ok, "core_options": {**GB_LINK, "member": {"Mode": "x"}}}, "core_options must map"),
        ({**ok, "core_options": {**GB_LINK, "member": {"m": 'a"b'}}}, "core_options must map"),
        ({**ok, "core_options": {**GB_LINK, "member": {"m": "{center_ip}"}}}, "unknown ['center_ip']"),
        ({**ok, "core_options": {**GB_LINK, "member": {"m": "{server_ip_digit_13}"}}}, "unknown"),
        ({**ok, "max": 3}, "links 2 consoles"),
        ({"id": "pads", "max": 2, "how": "input", "same": ["core_version", "game"],
          "core_options": GB_LINK}, "only a core_options mode"),
    ]
    for mode, why in cases:
        errs = catalog.link_errors("c", [mode], {"gb"})
        assert any(e.startswith("core c: link mode") and why in e for e in errs), (mode, errs)
    bad = copy.deepcopy(CAT)
    del bad["cores"]["gambatte_lume"]["link"][0]["core_options"]["member"]
    assert any(e.startswith("core gambatte_lume: link mode cable: core_options")
               for e in catalog.validate(bad))
