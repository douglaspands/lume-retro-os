"""docs/tuning/ganhos-por-emulador.md names every patch of the emulators, so an upgrade loses none."""

import re
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
APORTS = REPO_ROOT / "aports"
DOC = REPO_ROOT / "docs/tuning/ganhos-por-emulador.md"

# Emulators and shared pieces outside the libretro-* and _lume_patches folders
OTHERS = ("ppsspp-standalone", "yabasanshiro-standalone", "retroarch", "mesa")
NUMBER = re.compile(r"^(?:lume-gpu-)?(\d{4})-")


def numbers(folder: Path) -> list[str]:
    return sorted(m.group(1) for p in folder.glob("*.patch") if (m := NUMBER.match(p.name)))


def patched_folders() -> dict[str, list[str]]:
    # the -lume variants are copies made by `lume cores-lume`; the -test packages never ship
    folders = [p for p in APORTS.glob("libretro-*") if not p.name.endswith(("-lume", "-test"))]
    folders += (APORTS / "_lume_patches").iterdir()
    folders += [APORTS / name for name in OTHERS]
    return {str(p.relative_to(REPO_ROOT)): found for p in folders if (found := numbers(p))}


def documented() -> dict[str, list[str]]:
    tables: dict[str, list[str]] = {}
    current = None
    for line in DOC.read_text().splitlines():
        if m := re.match(r"\*\*Patches em `([^`]+)`", line):
            assert m.group(1) not in tables, f"two tables for {m.group(1)}"
            current = tables.setdefault(m.group(1), [])
        elif line.startswith("#"):
            current = None
        elif current is not None and re.match(r"\| \d{4}", line):
            current += re.findall(r"\d{4}", line.split("|")[1])
    return {folder: sorted(found) for folder, found in tables.items()}


def test_every_patch_of_the_emulators_is_in_the_guide():
    assert documented() == patched_folders()


def test_the_links_of_the_guide_exist():
    links = re.findall(r"\]\(([^)#]+)\)", DOC.read_text())
    assert links
    assert [link for link in links if not (DOC.parent / link).exists()] == []
