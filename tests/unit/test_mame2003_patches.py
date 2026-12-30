"""The patches of MAME 2003-Plus (emulator-code-tuning): the tile map gives the pixels of the upstream code, a save state
loads in another session and after a reset.

The upstream tilemap.c and the patched one run the same random changes (tiles, page of the layer,
colors, flip, priority, masks, transparent pen, a loaded state) and must leave the same pixmap,
transparency and return in every step. Versions with one check taken out must be caught.

The timers and the GA20 sound chip run with the state functions of the core in stubs: a state is taken, the
session changes, the state is loaded. The upstream files must fail."""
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
        # the headers and the files the patches touch
        keep = [m for m in t if m.isfile() and (m.name.endswith(".h") or m.name.endswith(("/src/tilemap.c", "/vidhrdw/m92_vidhrdw.c", "/drivers/m92.c", "/src/timer.c", "/sound/iremga20.c")))]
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


STATE = r"""
#include SOURCE_C

/* the state: what the file registers, copied out and in */
static struct { void *data; unsigned size; char kept[65536]; } entries[64];
static int n_entries;
static void (*presave)(void), (*postload)(void);
static void entry(void *p, unsigned size) { entries[n_entries].data = p; entries[n_entries++].size = size; }
void state_save_register_UINT8(const char *m, int i, const char *n, UINT8 *p, unsigned s) { entry(p, s); }
void state_save_register_INT32(const char *m, int i, const char *n, INT32 *p, unsigned s) { entry(p, s * 4); }
void state_save_register_double(const char *m, int i, const char *n, double *p, unsigned s) { entry(p, s * 8); }
void state_save_register_func_presave(void (*f)(void)) { presave = f; }
void state_save_register_func_postload(void (*f)(void)) { postload = f; }
static void save(void) { int i; if (presave) presave(); for (i = 0; i < n_entries; i++) memcpy(entries[i].kept, entries[i].data, entries[i].size); }
static void load(void) { int i; for (i = 0; i < n_entries; i++) memcpy(entries[i].data, entries[i].kept, entries[i].size); if (postload) postload(); }

static struct RunningMachine machine;
struct RunningMachine *Machine = &machine;
static void quiet(enum retro_log_level l, const char *f, ...) { (void)l; (void)f; }
retro_log_printf_t log_cb = quiet;
"""

TIMERS = r"""
static struct GameDriver game;
static struct InternalMachineDriver drv;
int resource_tracking_tag, activecpu = -1, executingcpu = -1;
double cpunum_get_localtime(int c) { return 0; }
void activecpu_abort_timeslice(void) { }
int cpu_init(void) { return 0; }
int memory_init(void) { return 0; }
static void one(int p) { }
static void two(int p) { }
static mame_timer *sound, *refresh, *vblank;
/* what a reset frees and makes again */
static void run_start(int param) { resource_tracking_tag = 3; refresh = timer_alloc(NULL); vblank = timer_alloc(two); timer_adjust(vblank, 1.0, param, 1.0); }

int main(int argc, char **argv)
{
	int reset_before = argc > 1, round;
	machine.gamedrv = &game; machine.drv = &drv;
	for (round = 0; round < 2; round++) {
		/* round 0 saves, round 1 is another session that loads; one of them had a reset */
		timer_init();
		n_entries = 0; timer_save_init();
		resource_tracking_tag = 2;
		timer_set(0.25, 9, one);
		sound = timer_alloc(one); timer_adjust(sound, 2.0, 5, 2.0);
		run_start(round ? 70 : 7);
		timer_adjust_global_time(0.5);
		if (round != reset_before) { timer_free(); run_start(round ? 71 : 7); }
		if (!round) save();
	}
	load();
	/* each pointer has its own timer: 7 and 5 are the ones of the session that saved */
	return !(refresh->callback == NULL && vblank->callback == two && vblank->callback_param == 7
		&& sound->callback == one && sound->callback_param == 5);
}
"""

GA20 = r"""
static unsigned char roms[2][256], *rom = roms[0];
unsigned char *memory_region(int r) { return rom; }
size_t memory_region_length(int r) { return 256; }
const char *sound_name(const struct MachineSound *m) { return "GA20"; }
static int channel;
int stream_init_multi(int c, const char **n, const int *l, int r, int p, void (*f)(int, INT16 **, int)) { return channel; }
void stream_update(int c, int i) { }

int main(void)
{
	static struct IremGA20_interface intf[2];
	struct MachineSound msound = { 0, &intf[0] };
	int state;
	machine.sample_rate = 44100; intf[0].clock = intf[1].clock = 3579545;
	IremGA20_sh_start(&msound);
	IremGA20_w(0x4, 0x10); IremGA20_w(0xc, 2);
	save();
	state = entries[0].size + entries[1].size;
	/* another session: the ROM, the interface and the stream are somewhere else */
	rom = roms[1]; channel = 3; msound.sound_interface = &intf[1]; n_entries = 0;
	IremGA20_sh_start(&msound);
	load();
	if (n_entries != 2 || state != sizeof(IremGA20_channel) + sizeof(IremGA20_chip)) return 2;	/* old states have this layout */
	if (IremGA20_channel[0].end != 0x100 || IremGA20_chip.regs[4] != 0x10) return 3;	/* and the registers do come back */
	return !(IremGA20_chip.rom == roms[1] && IremGA20_chip.channel == 3 && IremGA20_chip.intf == &intf[1]);
}
"""


def _state(src: Path, source: str, main: str, *args) -> int:
    (src / "state_main.c").write_text(STATE + main)
    subprocess.run(["gcc", "-O1", "-w", "-std=gnu11", "-D__LIBRETRO__", "-DHAVE_STDINT_H", f'-DSOURCE_C="{source}"', f"-I{src}", f"-I{src}/includes",
                    f"-I{src}/mame2003", f"-I{src}/libretro-common/include", "-Wl,--unresolved-symbols=ignore-all", "-o", src / "state",
                    src / "state_main.c", "-lm"], check=True)
    return subprocess.run([src / "state", *args]).returncode


def test_a_state_of_another_session_has_no_pointer_of_it_in_the_ga20(trees):
    assert _state(trees["base"], "sound/iremga20.c", GA20) == 1
    assert _state(trees["0003"], "sound/iremga20.c", GA20) == 0


@pytest.mark.parametrize("args", [(), ("reset before the save",)])
def test_the_timers_keep_their_places_after_a_reset(trees, args):
    assert _state(trees["0003"], "timer.c", TIMERS, *args) != 0
    assert _state(trees["0004"], "timer.c", TIMERS, *args) == 0
