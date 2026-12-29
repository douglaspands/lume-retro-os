"""The user manual of the GitHub wiki (docs/wiki, launcher-adjustments 22.1).

Checks that every page exists in the three languages, that pages cite only images that exist
(in their own language), that the three languages show the same pictures, that wiki links point
to real pages, that the developer pages are the last links of each sidebar, and that the images on
disk are exactly the screens tools/wiki-shots/render.mjs renders.
"""
from __future__ import annotations

import json
import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
WIKI = ROOT / "docs" / "wiki"
RENDER = ROOT / "tools" / "wiki-shots" / "render.mjs"
MANIFEST = json.loads((WIKI / "pages.json").read_text(encoding="utf-8"))
LANGS = MANIFEST["languages"]
PAGES = MANIFEST["pages"]
SHARED = MANIFEST["shared"]
EXTRA = MANIFEST["extra"]
DEVELOPER = ["dev", "drivers"]

IMAGE = re.compile(r"!\[[^\]]*\]\(([^)\s]+)\)")
LINK = re.compile(r"(?<!!)\[[^\]]*\]\(([^)\s]+)\)")


def page_files(lang: str) -> list[Path]:
    return [WIKI / lang / f"{PAGES[k][lang]}.md" for k in PAGES] + [WIKI / lang / f"{e}.md" for e in EXTRA]


def all_page_names() -> set[str]:
    names = {PAGES[k][lang] for k in PAGES for lang in LANGS}
    return names | set(SHARED)


def rendered_shots() -> list[str]:
    return re.findall(r"\{ name: '([a-z0-9-]+)'", RENDER.read_text(encoding="utf-8"))


@pytest.mark.parametrize("lang", LANGS)
def test_every_page_exists_and_nothing_else(lang):
    expected = {p.name for p in page_files(lang)}
    present = {p.name for p in (WIKI / lang).glob("*.md")}
    assert present == expected


def test_shared_pages_exist():
    for name in SHARED:
        assert (WIKI / f"{name}.md").is_file(), name


def test_page_names_are_unique_across_the_flat_wiki():
    names = [PAGES[k][lang] for k in PAGES for lang in LANGS] + SHARED
    assert len(names) == len(set(names))


@pytest.mark.parametrize("lang", LANGS)
def test_pages_cite_only_existing_images_of_their_language(lang):
    for page in page_files(lang):
        for ref in IMAGE.findall(page.read_text(encoding="utf-8")):
            assert ref.startswith(f"images/{lang}/"), f"{page.name}: {ref}"
            assert (WIKI / ref).is_file(), f"{page.name}: {ref} does not exist"


def test_shared_pages_cite_existing_images():
    for name in SHARED:
        for ref in IMAGE.findall((WIKI / f"{name}.md").read_text(encoding="utf-8")):
            assert (WIKI / ref).is_file(), f"{name}: {ref}"


@pytest.mark.parametrize("key", list(PAGES))
def test_the_three_languages_show_the_same_pictures(key):
    seen = {}
    for lang in LANGS:
        text = (WIKI / lang / f"{PAGES[key][lang]}.md").read_text(encoding="utf-8")
        seen[lang] = [Path(r).name for r in IMAGE.findall(text)]
    first = seen[LANGS[0]]
    for lang in LANGS[1:]:
        assert seen[lang] == first, f"{key}: {lang} differs from {LANGS[0]}"


def test_wiki_links_point_to_real_pages():
    names = all_page_names()
    files = [p for lang in LANGS for p in page_files(lang)] + [WIKI / f"{n}.md" for n in SHARED]
    for page in files:
        for ref in LINK.findall(page.read_text(encoding="utf-8")):
            if ref.startswith(("http://", "https://", "#", "images/")):
                continue
            assert ref.split("#")[0] in names, f"{page.name}: link to {ref}"


@pytest.mark.parametrize("lang", LANGS)
def test_sidebar_lists_every_page_with_the_developer_pages_last(lang):
    text = (WIKI / lang / "_Sidebar.md").read_text(encoding="utf-8")
    own_home = PAGES["home"][lang]
    targets = [r for r in LINK.findall(text) if r in all_page_names() and (not r.endswith("-Home") or r == own_home)]
    last = [PAGES[k][lang] for k in DEVELOPER]
    wanted = [PAGES[k][lang] for k in PAGES if k not in DEVELOPER] + ["Changelog", *last]
    for name in wanted:
        assert name in targets, f"{lang} sidebar misses {name}"
    assert targets[-3:] == ["Changelog", *last], "Changelog and then the developer pages are the last links"


@pytest.mark.parametrize("lang", LANGS)
def test_home_links_every_page_with_the_developer_pages_last(lang):
    text = (WIKI / lang / f"{PAGES['home'][lang]}.md").read_text(encoding="utf-8")
    targets = [r for r in LINK.findall(text) if r in all_page_names() and not r.endswith("-Home")]
    wanted = [PAGES[k][lang] for k in PAGES if k not in ("home", *DEVELOPER)] + ["Changelog"] + [PAGES[k][lang] for k in DEVELOPER]
    assert targets == wanted


@pytest.mark.parametrize("lang", LANGS)
def test_images_on_disk_are_the_rendered_screens(lang):
    shots = rendered_shots()
    assert len(shots) == len(set(shots)) and shots
    present = sorted(p.stem for p in (WIKI / "images" / lang).glob("*.png"))
    assert present == sorted(shots)


def test_no_personal_data_in_pages():
    email = re.compile(r"[\w.+-]+@[\w-]+\.[\w.]+")
    files = [p for lang in LANGS for p in page_files(lang)] + [WIKI / f"{n}.md" for n in SHARED]
    for page in files:
        text = page.read_text(encoding="utf-8")
        for m in email.findall(text):
            assert m.startswith(("root@", "console@")), f"{page.name}: {m}"
        assert not re.search(r"\b10\.55\.\d+\.\d+\b", text), f"{page.name}: a real cable address"
