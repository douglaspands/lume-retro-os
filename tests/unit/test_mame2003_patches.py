"""The tile map patches of MAME 2003-Plus: the pixels are the ones of the upstream code (emulator-code-tuning).

The upstream tilemap.c and the patched one run the same random changes (tiles, page of the layer,
colors, flip, priority, masks, transparent pen, a loaded state) and must leave the same pixmap,
transparency and return in every step. Versions with one check taken out must be caught."""
import re
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
PATCHES = ROOT / "aports/_lume_patches/libretro-mame2003-plus"
APKBUILD = ROOT / "aports/libretro-mame2003-plus/APKBUILD"

HARNESS = r"""
#include TILEMAP_C
#include <stdarg.h>

/* what tilemap.c takes from the rest of MAME */
static struct RunningMachine machine;
struct RunningMachine *Machine = &machine;
static struct InternalMachineDriver drv;
static void (*postload)(void);
void state_save_register_func_postload(void (*f)(void)) { postload = f; }
struct mame_bitmap *bitmap_alloc_depth(int w, int h, int depth)
{
	struct mame_bitmap *b = calloc(1, sizeof *b);
	int bytes = (depth < 0 ? -depth : depth) / 8, i;
	b->width = w; b->height = h; b->depth = depth < 0 ? -depth : depth;
	b->rowpixels = w; b->rowbytes = w * bytes;
	b->base = calloc(h, b->rowbytes);
	b->line = calloc(h, sizeof *b->line);
	for (i = 0; i < h; i++) b->line[i] = (UINT8 *)b->base + i * b->rowbytes;
	return b;
}
void bitmap_free(struct mame_bitmap *b) { if (b) { free(b->base); free(b->line); free(b); } }

static void quiet(enum retro_log_level l, const char *f, ...) { (void)l; (void)f; }
retro_log_printf_t log_cb = quiet;

static UINT32 seed = 1;
static UINT32 rnd(UINT32 n) { seed = seed * 1103515245 + 12345; return (seed >> 12) % n; }
static UINT64 h;
static void add(const void *p, size_t n) { const UINT8 *b = p; while (n--) h = (h ^ *b++) * 1099511628211ULL; }

enum { COLS = 16, ROWS = 8, TILES = 24, PAGES = 2 };
static UINT8 gfx[TILES * 16 * 16 * 2];
static pen_t colors[4096];
static struct { UINT8 tile, color, flags, priority, skip; } vram[PAGES][COLS * ROWS];
static int page, packed;

static void tile_info_cb(int i)
{
	tile_info.pen_data = gfx + vram[page][i].tile * 256;
	tile_info.pal_data = colors + 16 * vram[page][i].color;
	tile_info.flags = vram[page][i].flags | (packed ? TILE_4BPP : 0);
	tile_info.priority = vram[page][i].priority;
	tile_info.skip = vram[page][i].skip * 8;
}
static void change(int p, int i)
{
	vram[p][i].tile = rnd(TILES); vram[p][i].color = rnd(8);
	/* flip, ignore transparency, split 0 to 2 */
	vram[p][i].flags = rnd(4) | (rnd(4) ? 0 : TILE_IGNORE_TRANSPARENCY) | TILE_SPLIT(rnd(3));
	vram[p][i].priority = rnd(4); vram[p][i].skip = rnd(8) == 0;
}

int main(int argc, char **argv)
{
	int types[] = { TILEMAP_TRANSPARENT, TILEMAP_SPLIT, TILEMAP_OPAQUE }, sizes[] = { 8, 16 };
	int orientations[] = { 0, ORIENTATION_SWAP_XY, ORIENTATION_FLIP_X, ORIENTATION_SWAP_XY | ORIENTATION_FLIP_Y };
	int t, z, o, table, step, i, y;

	(void)argc; (void)argv;
	machine.drv = &drv; drv.total_colors = 4096;
	machine.scrbitmap = bitmap_alloc_depth(64, 64, 16);
	machine.remapped_colortable = colors;
	for (i = 0; i < 4096; i++) colors[i] = (i * 7 + 3) & 0x7fff;
	for (t = 0; t < 3; t++) for (z = 0; z < 2; z++) for (o = 0; o < 4; o++) for (table = 0; table < 2; table++) for (packed = 0; packed < 2; packed++) {
		static UINT16 has_table;
		struct tilemap *m;
		/* pens 0 to 15, as the masks have; some tiles whole, some empty */
		for (i = 0; i < (int)sizeof gfx; i++)
			gfx[i] = i / 256 % 6 == 0 ? 0 : i / 256 % 6 == 1 ? 1 + rnd(15) : rnd(packed ? 256 : 16);
		machine.orientation = orientations[o];
		machine.game_colortable = table ? (void *)&has_table : 0;
		tilemap_init();
		m = tilemap_create(tile_info_cb, tilemap_scan_rows, types[t], sizes[z], sizes[z], COLS, ROWS);
		if (!m) return 2;
		tilemap_set_transparent_pen(m, 0);
		tilemap_set_transmask(m, 0, 0xffff, 0x0001);
		tilemap_set_transmask(m, 1, 0x00ff, 0xff01);
		tilemap_set_transmask(m, 2, 0x0001, 0xfffe);
#ifdef STATIC
		tilemap_set_static_gfx(m);
#endif
		for (i = 0; i < COLS * ROWS; i++) { change(0, i); vram[1][i] = vram[0][i]; if (!rnd(6)) change(1, i); }
		page = 0;
		for (step = 0; step < 60; step++) {
			struct mame_bitmap *p, *q;
			for (i = rnd(12); i > 0; i--) { int c = rnd(COLS * ROWS); if (rnd(2)) change(page, c); tilemap_mark_tile_dirty(m, c); }
			/* one field alone, so that each check is needed by itself */
			i = rnd(COLS * ROWS);
			switch (rnd(12)) {
			case 0: vram[page][i].tile = rnd(TILES); break;
			case 1: vram[page][i].color = rnd(8); break;
			case 2: vram[page][i].flags ^= 1 + rnd(3); break;
			case 3: vram[page][i].priority = rnd(4); break;
			case 4: vram[page][i].skip ^= 1; break;
			case 5: case 6: case 7: page ^= 1; tilemap_mark_all_tiles_dirty(m); break;
			case 8: tilemap_set_flip(m, rnd(4)); break;
			case 9: tilemap_set_transmask(m, rnd(3), rnd(65536), rnd(65536)); break;
			case 10: tilemap_set_transparent_pen(m, rnd(16)); tilemap_mark_all_tiles_dirty(m); break;
			case 11: /* a loaded state: what the pixmap holds counts for nothing */
				memset(tilemap_get_pixmap(m)->base, 0x55, m->pixmap->height * m->pixmap->rowbytes);
				postload(); break;
			}
			tilemap_mark_tile_dirty(m, i);
			p = tilemap_get_pixmap(m); q = tilemap_get_transparency_bitmap(m);
			for (y = 0; y < p->height; y++) { add(p->line[y], p->width * 2); add(q->line[y], q->width); }
			add(m->transparency_data, COLS * ROWS);
			printf("%d %d %d %d %d %d %016llx\n", t, z, o, table, packed, step, (unsigned long long)h);
		}
		tilemap_close();
	}
	return 0;
}
"""


def _tree(tmp: Path) -> Path:
    commit = re.search(r'^_commit="(\w+)"', APKBUILD.read_text(), re.M)[1]
    for root in (ROOT, *ROOT.parents):
        tar = root / f".cache/distfiles/libretro-mame2003-plus-{commit}.tar.gz"
        if tar.is_file():
            break
    else:
        pytest.skip("the source of MAME 2003-Plus is not in .cache/distfiles")
    with tarfile.open(tar) as t:
        # the headers and the three files the patches touch
        keep = [m for m in t if m.isfile() and (m.name.endswith(".h") or m.name.endswith(("/src/tilemap.c", "/vidhrdw/m92_vidhrdw.c", "/drivers/m92.c")))]
        t.extractall(tmp, members=keep, filter="data")
    return next(tmp.iterdir())


@pytest.fixture(scope="module")
def trees(tmp_path_factory):
    if not shutil.which("gcc") or not shutil.which("patch"):
        pytest.skip("no gcc or patch")
    top = tmp_path_factory.mktemp("mame")
    base = _tree(top / "x")
    out = {"base": base / "src"}
    for n, patch in enumerate(sorted(PATCHES.glob("*.patch")), 1):
        new = top / f"p{n}"
        shutil.copytree(out["base"].parent if n == 1 else top / f"p{n - 1}", new)
        subprocess.run(["patch", "-p1", "--fuzz=0", "-s", "-d", new, "-i", patch], check=True)
        out[patch.name[:4]] = new / "src"
    return out


def _run(src: Path, static: bool, name: str, breaks=None) -> str:
    text = (src / "tilemap.c").read_text(encoding="latin-1")
    if breaks:
        old, new = breaks
        assert text.count(old) >= 1, old
        text = text.replace(old, new)
    (src / f"{name}.c").write_text(text.replace('#include "tilemap.c"', f'#include "{name}.c"'), encoding="latin-1")
    (src / f"{name}_main.c").write_text(HARNESS)
    libretro = src / "libretro-common/include"
    subprocess.run(["gcc", "-O2", "-w", "-std=gnu11", "-D__LIBRETRO__", "-DHAVE_STDINT_H", *(["-DSTATIC"] if static else []),
                    f'-DTILEMAP_C="{name}.c"', f"-I{src}", f"-I{src}/includes", f"-I{src}/mame2003", f"-I{libretro}", "-ffunction-sections",
                    "-Wl,--gc-sections", "-Wl,--unresolved-symbols=ignore-all", "-o", src / name, src / f"{name}_main.c", "-lm"], check=True)
    return subprocess.run([src / name], check=True, capture_output=True, text=True).stdout


@pytest.fixture(scope="module")
def upstream(trees):
    out = _run(trees["base"], False, "upstream")
    assert len(set(out.splitlines())) == 3 * 2 * 4 * 2 * 2 * 60
    return out


def test_the_rows_draw_the_same_tiles(trees, upstream):
    assert _run(trees["0001"], False, "rows") == upstream


def test_the_equal_tiles_kept_are_the_same_tiles(trees, upstream):
    assert _run(trees["0002"], False, "kept_off") == upstream
    assert _run(trees["0002"], True, "kept") == upstream


@pytest.mark.parametrize("what, old, new", [
    ("rows_flip", "tile_height-1-ty:ty", "ty:ty"),
    ("graphics", "drawn->pen_data!=tile_info.pen_data", "!drawn->pen_data"),
    ("colors", "drawn->pal_data!=tile_info.pal_data", "0"),
    ("flags", "drawn->flags!=flags", "0"),
    ("priority", "drawn->priority!=tile_info.priority", "0"),
    ("skip", "drawn->skip!=tile_info.skip", "0"),
    ("forgotten", "memset( tilemap->drawn, 0,", "memset( tilemap->drawn, 0, 0*"),
])
def test_a_missing_check_is_caught(trees, upstream, what, old, new):
    assert _run(trees["0002"], True, f"broken_{what}", (old, new)) != upstream


def test_games_with_a_color_table_are_left_out(trees):
    # read, not run: the harness never changes the table under a tile
    assert "!Machine->game_colortable && " in (trees["0002"] / "tilemap.c").read_text(encoding="latin-1")


def test_only_boards_with_tiles_in_a_freed_rom_keep_them(trees):
    src = trees["0002"]
    driver = (src / "drivers/m92.c").read_text(encoding="latin-1")
    video = (src / "vidhrdw/m92_vidhrdw.c").read_text(encoding="latin-1")
    regions = re.findall(r"ROM_REGION\(.*REGION_GFX1\s*,(.*?)\)\s*(?:/\*|$)", driver, re.M)
    games = re.findall(r"^GAMEX?\(", driver, re.M)
    assert len(regions) >= len(games) > 20
    assert all("ROMREGION_DISPOSE" in r for r in regions)
    assert "decodechar" not in driver + video and "gfxdata" not in driver + video
    made = set(re.findall(r"(\w+) = tilemap_create\(", video))
    assert made == set(re.findall(r"tilemap_set_static_gfx\((\w+)\)", video))
