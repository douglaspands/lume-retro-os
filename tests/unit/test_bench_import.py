"""lume bench import (lume-gpu 2.4/2.5): the private game list into the bench set and the
navigation file, with the positions from the console's launcher index. Fictitious names only."""
import argparse
import base64
import struct
import tomllib

import pytest

from lume_tool import bench_formats as bf
from lume_tool import bench_import as bi
from lume_tool import bench_run as br


def index_blob(paths: list[str]) -> bytes:
    """A lume-index file with these paths, already in grid order (names = paths)."""
    strings, records = b"", b""
    for p in paths:
        b = p.encode()
        off = len(strings)
        strings += b + b
        records += struct.pack("<8I", off, len(b), off + len(b), len(b), 0, 0, 0, 0xFFFFFFFF)
    return (bi.INDEX_MAGIC + struct.pack("<IIQII", len(paths), len(strings), 0, 0, 0)
            + records + strings)


GAMES = {"class": {
    "n64": {"games": [{"rom": "n64/zeta.z64", "weight": "heavy"},
                      {"rom": "n64/alpha.z64", "weight": "control"}]},
    "psx": {"games": [{"rom": "psx/sub/beta.chd", "weight": "heavy"}]},
    "ports-3d": {"games": []},
}}
GRIDS = {"n64": ["alpha.z64", "mid.z64", "zeta.z64"], "psx": ["a.chd", "sub/beta.chd"]}


def fake_run(grids):
    def run(cmd):
        for s, paths in grids.items():
            if f"/{s}.bin" in cmd and "/storage2/" not in cmd:
                return base64.encodebytes(index_blob(paths)).decode()
        return ""
    return run


def test_index_paths_reads_the_grid_order():
    assert bi.index_paths(index_blob(["b", "a/c"])) == ["b", "a/c"]
    with pytest.raises(bi.ImportError_, match="not a launcher index"):
        bi.index_paths(b"nope")
    with pytest.raises(bi.ImportError_, match="sizes"):
        bi.index_paths(index_blob(["x"]) + b"!")


def test_the_grid_has_the_games_of_card_2_in_their_place():
    """A game of card 2 moves the ones after it: the neighbour opened on 2026-12-31."""
    one, two = [("alpha", "alpha.gb"), ("Zeta", "z.gb")], [("Mid", "mid.gb")]
    assert bi.merge_cards(one, two, "/c2") == ["alpha.gb", "/c2/mid.gb", "z.gb"]
    assert bi.merge_cards(one, [], "/c2") == ["alpha.gb", "z.gb"]
    assert bi.merge_cards([], two, "/c2") == ["/c2/mid.gb"]
    # on both cards: right after its copy, also from another folder when the name is the same
    assert bi.merge_cards(one, [("Alpha", "sub/ALPHA.gb"), ("Other", "Z.gb")], "/c2") == \
        ["alpha.gb", "/c2/sub/ALPHA.gb", "z.gb", "/c2/Z.gb"]
    assert bi.merge_cards([("Ábaco", "x.gb")], [("abaci", "y.gb")], "/c2") == ["/c2/y.gb", "x.gb"]


def test_read_index_asks_both_cards():
    grids = {"/storage/": ["alpha.gb", "zeta.gb"], "/storage2/": ["mid.gb"]}

    def run(cmd):
        return base64.encodebytes(index_blob(grids["/storage2/" if "/storage2/" in cmd else "/storage/"])).decode()

    assert bi.read_index(run, "gb") == ["alpha.gb", "/storage2/roms/gb/mid.gb", "zeta.gb"]


def test_build_gives_positions_ids_and_demo_segments():
    games = bi.parse_games(GAMES)
    entries, nav = bi.build(games, {s: GRIDS[s] for s in GRIDS})
    assert [(e.cls, e.weight, e.segment) for e in entries] == [
        ("n64", "heavy", "demo"), ("n64", "control", "demo"), ("ps1", "heavy", "demo")]
    pos = {e.id: (nav[e.id].system, nav[e.id].position) for e in entries}
    assert list(pos.values()) == [("n64", 3), ("n64", 1), ("psx", 2)]
    assert all(n.keys == "" and n.boot_s == bi.DEMO_BOOT_S for n in nav.values())
    # opaque, stable ids: no part of the path in them
    assert all(bf._ID_RE.match(e.id) and "zeta" not in e.id for e in entries)
    assert bi.parse_games(GAMES)[0].id == entries[0].id


def test_a_later_import_keeps_what_was_set_by_hand():
    games = bi.parse_games(GAMES)
    entries, nav = bi.build(games, GRIDS)
    gid = entries[0].id
    old_set = [bf.BenchEntry(gid, "n64", "heavy", "savestate", 5, 30)]
    old_nav = {gid: br.NavEntry(gid, "n64", 9, boot_s=20, keys="fn+l1", settle_s=4)}
    grids = dict(GRIDS, n64=["new.z64", *GRIDS["n64"]])     # a game added before it
    entries, nav = bi.build(games, grids, old_set, old_nav)
    assert (entries[0].segment, entries[0].warmup_s, entries[0].measure_s) == ("savestate", 5, 30)
    assert (nav[gid].position, nav[gid].keys, nav[gid].boot_s) == (4, "fn+l1", 20)
    assert entries[1].segment == "demo"


def test_refusals():
    with pytest.raises(bi.ImportError_, match="class 'pc'"):
        bi.parse_games({"class": {"pc": {"games": [{"rom": "n64/a", "weight": "heavy"}]}}})
    with pytest.raises(bi.ImportError_, match="weight"):
        bi.parse_games({"class": {"n64": {"games": [{"rom": "n64/a", "weight": "big"}]}}})
    for rom in ("/abs/a", "noslash", "n64/../x"):
        with pytest.raises(bi.ImportError_, match="rom must be"):
            bi.parse_games({"class": {"n64": {"games": [{"rom": rom, "weight": "heavy"}]}}})
    with pytest.raises(bi.ImportError_, match="not in the n64 grid"):
        bi.build(bi.parse_games(GAMES), dict(GRIDS, n64=["other.z64"]))
    twice = {"games": [{"rom": "n64/a", "weight": "heavy"}, {"rom": "n64/a", "weight": "control"}]}
    with pytest.raises(bi.ImportError_, match="listed twice"):
        bi.parse_games({"class": {"n64": twice}})


def test_a_native_port_with_its_switch_and_boot():
    # r36s-baseline 2.1: a port script of the ports grid, its measure mode switch and boot
    games = bi.parse_games({"class": {"ports-3d": {"games": [
        {"rom": "ports/Engine GL.sh", "weight": "heavy", "switch": "engine-timedemo",
         "boot_s": 20}]}}})
    entries, nav = bi.build(games, {"ports": ["Another.sh", "Engine GL.sh"]})
    e = entries[0]
    assert (e.cls, e.switch, nav[e.id].system, nav[e.id].position, nav[e.id].boot_s) == \
        ("ports-3d", "engine-timedemo", "ports", 2, 20)
    # a later import without the switch in the list keeps the one of the set
    plain = bi.parse_games({"class": {"ports-3d": {"games": [
        {"rom": "ports/Engine GL.sh", "weight": "heavy"}]}}})
    again, _ = bi.build(plain, {"ports": ["Engine GL.sh"]}, entries, nav)
    assert again[0].switch == "engine-timedemo"
    for bad in ({"switch": "../x"}, {"boot_s": -1}, {"boot_s": "20"}):
        with pytest.raises(bi.ImportError_, match="switch|boot_s"):
            bi.parse_games({"class": {"ports-3d": {"games": [
                {"rom": "ports/E.sh", "weight": "heavy", **bad}]}}})


def test_one_game_in_two_classes_has_two_ids():
    """The shaders class repeats a game of another class, measured with its shader."""
    g = bi.parse_games({"class": {"2d": {"games": [{"rom": "gba/a.gba", "weight": "heavy"}]},
                                  "shaders": {"games": [{"rom": "gba/a.gba", "weight": "heavy"}]}}})
    assert len({x.id for x in g}) == 2


def test_main_writes_both_files_and_prints_no_name(tmp_path, monkeypatch, capsys):
    import lume_tool.paths as paths

    monkeypatch.setattr(paths, "REPO_ROOT", tmp_path)
    base = tmp_path / "var" / "lume-gpu"
    base.mkdir(parents=True)
    games = base / "bench-games.toml"
    games.write_text('[class.n64]\ngames = [{ rom = "n64/zeta.z64", weight = "heavy" }]\n')
    args = argparse.Namespace(console="r36s", host=None, games=None)
    assert bi.main_import(args, run=fake_run(GRIDS)) == 0
    out = capsys.readouterr()
    assert "zeta" not in out.out + out.err and "1 games in 1 classes (1 demo)" in out.out
    entries = bf.load_bench_set(base / "bench-set.toml")
    nav = br.load_nav(base / "bench-nav.toml")
    assert nav[entries[0].id].position == 3
    assert "zeta" not in (base / "bench-set.toml").read_text() + (base / "bench-nav.toml").read_text()
    tomllib.loads((base / "bench-nav.toml").read_text())
    # a system with no index on the console is an error, nothing written over
    assert bi.main_import(args, run=fake_run({})) == 1
    assert "no launcher index for n64" in capsys.readouterr().err
