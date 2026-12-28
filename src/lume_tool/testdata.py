"""VM test disk (FAT, label TESTDATA): test ROMs, the core -> ROM list, self-test state
and results. It exists only for the VM (6.4)."""

from __future__ import annotations

import hashlib
import shutil
import urllib.request
from pathlib import Path

from lume_tool import catalog, testroms
from lume_tool.container import Container, ensure_builder
from lume_tool.paths import cache_dir, ensure_dir
from lume_tool.targets import TARGETS

# Romset free for non-commercial use, distributed by MAMEDev (mamedev.org/roms):
# Gridlee (Videa, 1983). Runs on fbneo.
GRIDLEE_URL = "https://www.mamedev.org/roms/gridlee/gridlee.zip"
GRIDLEE_SHA256 = "df977ceba0ae1c8d0ecf489ae8423390ff5c7c76ce95f5ee6ba9bc892b18056e"

# System used to test each core: the first one in the catalog that uses it, except for
# overrides here (mgba, which only accepted GB with the header logo, left the catalog).
CORE_SYSTEM_OVERRIDE: dict[str, str] = {}
# Systems with no free test ROM: the build cannot generate a Sega CD disc (it needs the
# non-free BIOS to boot), a 32X cart or a CPS-1/CPS-2/Neo Geo romset (only the real ones
# work). Their cores are tested through another system, or, for the fbalpha2012_* cores,
# only by loading with no content (tests/cores/load_cores.sh). Game Gear and SG-1000 have no
# generated ROM yet: their core (genesis_plus_gx) is tested through the Master System.
# TurboGrafx-16/CD have no generated ROM or disc (mednafen_pce_fast is only loaded by
# tests/cores/load_cores.sh), and CPS-3 shares fbneo with the arcade folder. The Atari 2600
# has no generated ROM either (the stella cores are proved on the devices with the user's ROMs),
# nor the Nintendo 64 and the PSP (psp-n64-portmaster: proved on the devices), nor Doom (an
# IWAD is ~28 MB; doom-core proves the prboom cores on the devices with Freedoom), nor the MSX
# and ColecoVision (no generated cartridge yet; msx-core proves bluemsx on the devices),
# nor the WonderSwan (no generated cartridge yet; wonderswan-core proves its core
# on the devices), nor the Saturn (tests/yabause makes its own disc), nor the Tamagotchi
# (tests/tamagotchi writes its own program). The original Neo Geo Pocket shares its core with the Color, which has one.
NO_TEST_ROM = {"segacd", "sega32x", "cps1", "cps2", "cps3", "neogeo", "gamegear", "sg1000",
               "pcengine", "pcenginecd", "atari2600", "n64", "psp", "doom", "msx", "msx2",
               "colecovision",
               "wonderswan", "ngp", "tamagotchi", "saturn"}
# Arcade cores with no verified free romset: Gridlee is checked on fbneo only, so the full FB
# Alpha 2012 and MAME 2003-Plus (game-experience-tuning 10.5) are only loaded with no content
# (tests/cores/load_cores.sh); the PGO build of MAME 2003-Plus (lume-gpu 5.8) too
NO_TEST_CORE = {"fbalpha2012_lume", "mame2003_plus", "mame2003_plus_pgo_lume"}
SIZE_MIB = 64


def _fetch(url: str, sha256: str, dest: Path) -> Path:
    if not dest.exists() or hashlib.sha256(dest.read_bytes()).hexdigest() != sha256:
        ensure_dir(dest.parent)
        tmp = dest.with_suffix(".part")
        with urllib.request.urlopen(url, timeout=60) as r, tmp.open("wb") as f:
            shutil.copyfileobj(r, f)
        tmp.replace(dest)
    got = hashlib.sha256(dest.read_bytes()).hexdigest()
    if got != sha256:
        raise RuntimeError(f"{dest.name}: sha256 {got} != {sha256}")
    return dest


def core_tests(cat: dict | None = None) -> dict[str, tuple[str, str]]:
    """core -> (system, test ROM file relative to the disk)."""
    cat = cat or catalog.load()
    roms = {s: f"roms/{s}/{name}" for s, (name, _) in testroms.ROMS.items()}
    roms["arcade"] = "roms/arcade/gridlee.zip"
    tests: dict[str, tuple[str, str]] = {}
    for s in cat["systems"]:
        for core in sorted(catalog.core_refs(s)):
            system = CORE_SYSTEM_OVERRIDE.get(core, s["id"])
            if system in NO_TEST_ROM or core in NO_TEST_CORE:
                continue
            tests.setdefault(core, (system, roms[system]))
    return tests


def build_testdata(dest: Path) -> Path:
    """Build the FAT test disk at `dest` (overwrites it)."""
    stage = dest.parent / "testdata-stage"
    shutil.rmtree(stage, ignore_errors=True)
    testroms.write_all(stage)
    gz = _fetch(GRIDLEE_URL, GRIDLEE_SHA256, cache_dir() / "distfiles/testroms/gridlee.zip")
    ensure_dir(stage / "roms/arcade")
    shutil.copy(gz, stage / "roms/arcade/gridlee.zip")
    cat = catalog.load()
    lines = [f"{core}\t{cat['cores'][core]['file']}\t{sys}\t{rom}"
             for core, (sys, rom) in sorted(core_tests(cat).items())]
    (stage / "cores.tsv").write_text("\n".join(lines) + "\n")
    (stage / "state").write_text("first\n")
    ensure_dir(stage / "results")
    dest.unlink(missing_ok=True)
    Container(image=ensure_builder(TARGETS["vm"]),
              volumes={dest.parent: "/out", stage: "/stage"}).sh(
        f"truncate -s {SIZE_MIB}M /out/{dest.name}\n"
        f"mkfs.vfat -n TESTDATA /out/{dest.name} >/dev/null\n"
        f"MTOOLS_SKIP_CHECK=1 mcopy -s -i /out/{dest.name} /stage/* ::/\n"
    )
    shutil.rmtree(stage)
    return dest
