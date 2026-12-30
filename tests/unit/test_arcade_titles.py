"""The arcade title table (launcher-adjustments 15.9): the parsers and the versioned file."""
import re

from lume_tool import arcade_titles as at

FBA = (
    "+------+---+\n"
    "| name\t| status| full name\t| parent | year | company | hardware | remarks |\n"
    "| 1941\t|  \t| 1941 - Counter Attack (World)\t\t| \t| 1990\t| Capcom | CPS1 | |\n"
    "| longone\t|  \t| " + "A" * 54 + "| \t| 1990\t| X | Y | |\n"
    "| openone\t|  \t| Street Game (street fighter \t| \t| 1992\t| X | Y | |\n"
    "| onlycut\t|  \t| Only Here (cut note\t| \t| 1992\t| X | Y | |\n"
)
FBNEO = ('<game name="openone">\n<description>Street Game (street fighter 2, USA)</description>\n</game>\n'
         '<game name="1941" cloneof="x">\n<comment>note</comment>\n<description>From FBNeo</description>\n</game>\n'
         '<game name="Bad Name"><description>No</description></game>\n')
MAME = ('<game name="longone" sourcefile="a.c">\n\t<description>Tom &amp; Jerry  Long</description>\n'
        '<game name="onlymame" sourcefile="a.c">\n\t<description>Only MAME</description>\n')


def test_lists_are_merged_in_order():
    t = at.merge(FBA, FBNEO, MAME)
    assert t == {
        "1941": "1941 - Counter Attack (World)",         # FB Alpha, the default core, wins
        "openone": "Street Game (street fighter 2, USA)",  # cut in FB Alpha: FBNeo has it whole
        "longone": "Tom & Jerry Long",                   # cut in FB Alpha: MAME has it
        "onlymame": "Only MAME",
        "onlycut": "Only Here (cut note",                # nobody else has it
    }


def test_versioned_table_is_sorted_and_clean():
    text = at.TABLE.read_text()
    assert text.startswith(at.HEADER)
    rows = [line.split("\t") for line in text[len(at.HEADER):].splitlines()]
    assert all(len(r) == 2 and at.SHORT.fullmatch(r[0]) and r[1] == at.clean(r[1]) for r in rows)
    names = [r[0] for r in rows]
    assert names == sorted(set(names)) and len(names) > 5000


def test_the_cores_that_list_each_game():
    # launcher-adjustments 29: a cut title is still a game the core knows
    assert at.families(FBA, FBNEO, MAME) == {"1941": "an", "longone": "am", "openone": "an", "onlycut": "a", "onlymame": "m"}
    text = at.CORES.read_text()
    assert text.startswith(at.CORES_HEADER)
    rows = [line.split("\t") for line in text[len(at.CORES_HEADER):].splitlines()]
    assert all(len(r) in (2, 3) and at.SHORT.fullmatch(r[0]) and r[1] in ("a", "m", "n", "am", "an", "mn", "amn") for r in rows)
    # sorted by bytes: the launcher looks a name up by halves
    names = [r[0] for r in rows]
    assert names == sorted(set(names))
    assert set(names) == {ln.split("\t")[0] for ln in at.TABLE.read_text()[len(at.HEADER):].splitlines()}


def test_a_core_where_the_game_does_not_work_does_not_count():
    fba = ("| fine\t|  \t| Fine\t| | | | | |\n| nw\t| NW\t| Not working\t| | | | | |\n"
           "| debug\t| D NW\t| Debug\t| | | | | |\n| out\t| X\t| Out\t| | | | | |\n")

    def xml(*games):
        return "".join(f'<game name="{n}" sourcefile="a.c">\n<description>{n}</description>\n<driver status="{s}"/>\n</game>\n'
                       for n, s in games)

    got = at.families(fba, xml(("nw", "good"), ("debug", "preliminary"), ("both", "good"), ("none", "preliminary")),
                      xml(("fine", "preliminary"), ("both", "preliminary"), ("none", "preliminary"), ("debug", "good")))
    assert got == {"fine": "a", "nw": "n", "debug": "m", "out": "a", "both": "n", "none": "mn"}


def test_a_board_that_runs_better_on_mame_carries_its_files():
    # emulator-code-tuning 8.8
    def game(name, board, *roms, extra=""):
        return (f'<game name="{name}" sourcefile="{board}"{extra}>\n<description>{name}</description>\n'
                + "".join(f'<rom name="r{i}" size="1" {r}/>\n' for i, r in enumerate(roms)) + "</game>\n")

    mame = (game("slow", "b.c", 'crc="0000000B"', 'crc="0000000a"', 'crc="0000000a"', 'status="nodump"')
            + game("clone", "b.c", 'crc="0000000c"', extra=' cloneof="slow" romof="slow"')
            + game("marked", "b.c", 'crc="0000000d"') + game("onlymame", "b.c", 'crc="0000000e"')
            + game("other", "c.c", 'crc="0000000f"'))
    driver = ('GAME( 1991, slow,   0,    x, "Slow" )\nGAME( 1991, clone,  slow, x, "Clone" )\n'
              'GAMEX(1992, marked, 0,    x, "Marked", GAME_IMPERFECT_GRAPHICS )\nGAME( 1991, onlymame, 0, x, "Only" )\n')
    cores = {"slow": "am", "clone": "amn", "marked": "am", "onlymame": "m", "other": "am"}
    got = at.boards(cores, mame, {"b.c": driver})
    assert got == {"slow": "m - 0000000a 0000000b", "clone": "m slow 0000000c"}
    text = at.render_cores(cores, got)
    assert "\nslow\tam\tm - 0000000a 0000000b\n" in text and "\nother\tam\n" in text


def test_the_boards_of_the_versioned_table():
    rows = [ln.split("\t") for ln in at.CORES.read_text()[len(at.CORES_HEADER):].splitlines()]
    board = [r for r in rows if len(r) == 3]
    assert 10 < len(board) < 40, "the M92 games that both cores run, and no other"
    for name, known, column in board:
        assert {"a", "m"} <= set(known), name
        assert re.fullmatch(r"m (-|[a-z0-9_]+)( [0-9a-f]{8})+", column), name


def test_the_pinned_sources_are_the_cores_of_the_image():
    packages = (at.REPO_ROOT / "rootfs/packages.txt").read_text().split()
    for package in at.LISTS:
        # the image may carry the Lume build of the same pinned source (fbalpha2012, lume-link)
        assert package in packages or f"{package}-lume" in packages, package
