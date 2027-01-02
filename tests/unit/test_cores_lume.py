"""game-experience-tuning 11.1: the `_lume` builds of the cores (lume_tool.cores_lume)."""

import hashlib
import json
import re
import stat
import subprocess
import tarfile

import pytest

from lume_tool import cores_lume as cl
from lume_tool.packages import aport_arches, builds_for, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

ARMV7 = "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard"
AARCH64 = "-mcpu=cortex-a35"
DISTRO = "-Os -fstack-clash-protection"

LTO_FLAGS = "-flto=auto"

PLAIN = [v for v in cl.VARIANTS if not v.cyclone and not v.lto and not v.pgo and not v.pgo_gen]
CYCLONE = [v for v in cl.VARIANTS if v.cyclone]
LTO = [v for v in cl.VARIANTS if v.lto]
PGO = [v for v in cl.VARIANTS if v.pgo]
PGO_GEN = [v for v in cl.VARIANTS if v.pgo_gen]


def _pgo_files(v) -> list[str]:
    return [cl.pgo_profile_name(v.upstream, a) for a in v.profile_arches]


# every build that reads a profile: the -pgo-lume ones and the plain _lume of PGO_IN_LUME
PROFILED = [v for v in cl.VARIANTS if v.profile_arches]
PLAIN_IDS = [v.package for v in PLAIN]
CYCLONE_IDS = [v.package for v in CYCLONE]
LTO_IDS = [v.package for v in LTO]
ALL_IDS = [v.package for v in cl.VARIANTS]

INFO = ('display_name = "Nintendo - NES (FCEUmm)"\ncorename = "FCEUmm"\n'
        'supported_extensions = "nes|fds"\n')
NEON = '  Tag_Advanced_SIMD_arch: NEONv1 with Fused-MAC'


def _lines(path) -> list[str]:
    return [line.split("#", 1)[0].strip() for line in path.read_text().splitlines()
            if line.split("#", 1)[0].strip()]


def _corenames() -> dict[str, str]:
    text = (REPO_ROOT / "tests/fixtures/libretro-corenames.txt").read_text()
    return dict(re.findall(r'^(\w+) = "([^"]+)"$', text, re.M))


def _arch(text: str) -> str:
    return re.search(r'^arch="([^"]*)"$', text, re.M).group(1)


def _upstream(v) -> str:
    return cl.upstream_path(v.upstream).read_text()


def _sums(text: str) -> list[tuple[str, str]]:
    return re.findall(r"^([0-9a-f]{128})  (\S+)$", text, re.M)


# --- the generator ---

def test_every_core_of_the_image_has_a_lume_build():
    # the 16 cores of the image (12 local aports and the 4 that come from Alpine) plus Stella
    # (the Atari 2600, in the image since 16.3), parallel_n64 (N64, psp-n64-portmaster 2.3) and
    # mupen64plus_next (N64 of the R36S); PPSSPP left with the libretro PSP core (D9); prboom
    # (Doom, doom-core), bluemsx (MSX and ColecoVision, msx-core) and mednafen_wswan
    # (WonderSwan, wonderswan-core) and mednafen_ngp (Neo Geo Pocket, neogeo-pocket-core)
    assert len(PLAIN) == 23
    image = [p for p in _lines(REPO_ROOT / "rootfs/packages.txt")
             if p.startswith("libretro-") and p != "libretro-core-info"]
    # each core of the image in one build only: the upstream one or its adopted _lume (Stella
    # has both, the upstream one as the alternative core until the A/B of 16.4)
    # (an adopted PGO or LTO build, -pgo-lume or -lto-lume, counts as a build of its upstream
    # core too; the Doom one since doom-core 4.8)
    bases = [p.removesuffix("-lume").removesuffix("-pgo").removesuffix("-lto") for p in image]
    assert sorted(b for b in set(bases) if bases.count(b) > 1) == sorted(cl.UPSTREAM_ALSO_IN_IMAGE)
    # (the Tamagotchi has one package, with the CPU flags of each console in it, tamagotchi-core 1.2)
    assert set(bases) - {"libretro-tamagotchi"} <= {v.upstream for v in PLAIN}
    assert {p for p in image if p.endswith("-lume")} == set(cl.ADOPTED)
    assert CYCLONE_IDS == ["libretro-mame2000-cyclone-lume", "libretro-mame2003-plus-cyclone-lume"]


def test_generated_aports_are_up_to_date():
    # edit the upstream aport or the generator, then run `lume cores-lume`
    assert [str(p.relative_to(REPO_ROOT)) for p in cl.stale()] == []


@pytest.mark.parametrize("v", cl.VARIANTS, ids=ALL_IDS)
def test_nothing_but_the_lume_changes_is_in_the_generated_aport(v):
    generated = cl.target_path(v).read_text()
    upstream = _upstream(v)
    # undo the documented changes: what is left is the upstream aport, byte for byte
    body = generated.split("\n\n", 1)[1]
    body = re.sub(r"\n# --- Lume build.*?(?=\nsha512sums=)", "", body, flags=re.S)
    body = body.replace(f"pkgname={v.package}", f"pkgname={v.upstream}", 1)
    body = body.replace(f" ({v.label} build)\"", "\"", 1)
    arch = cl.variant_arch(v, upstream)
    if arch is not None:
        body = body.replace(f'arch="{arch}"', f'arch="{_arch(upstream)}"', 1)
    # the builds of a core with a shared file replace each other (doom-core D4)
    up_replaces = re.search(r'^replaces="[^"]*"$', upstream, re.M)
    if up_replaces:
        body = re.sub(r'^replaces="[^"]*"$', up_replaces.group(0), body, count=1, flags=re.M)
    body = body.replace(" libretro-core-info binutils\"", "\"", 1)
    body = body.replace('\nmakedepends="libretro-core-info binutils"', "", 1)
    body = body.replace("_upstream_build() {", "build() {", 1)
    body = body.replace("_upstream_package() {", "package() {", 1)
    body = body.replace(f"  {v.package}-", f"  {v.upstream}-")
    # a build with a profile adds it to the sources and the checksums (lume-gpu 5.8)
    # and so do the patches only the Lume builds carry (aports/_lume_patches)
    names = _pgo_files(v) + cl.lume_patches(v)
    if names:
        body = body.replace("".join(f"\n\t{n}" for n in names) + '\n\t"', '"', 1)
        body = re.sub(r"^[0-9a-f]{128}  (" + "|".join(map(re.escape, names)) + r")\n", "",
                      body, flags=re.M)
    # (the blank lines before the checksums are the only thing the generator normalises, and
    # the space before the closing quote of source= when it adds files there: picodrive)
    def norm(s):
        s = re.sub(r"\n+sha512sums=", "\nsha512sums=", s)
        return re.sub(r'(source="[^"]*?)\s*"', r'\1"', s, count=1, flags=re.S) if names else s
    assert norm(body) == norm(upstream)


@pytest.mark.parametrize("v", cl.VARIANTS, ids=ALL_IDS)
def test_names_end_in_lume(v):
    text = cl.target_path(v).read_text()
    core = cl.core_id(_upstream(v))
    ident = (core + ("_cyclone" if v.cyclone else "") + ("_lto" if v.lto else "")
             + ("_pgo" if v.pgo else "") + ("_pgogen" if v.pgo_gen else "") + "_lume")
    assert re.search(rf"^pkgname={re.escape(v.package)}$", text, re.M)
    assert f'_lume_id="{ident}"' in text and f'_lume_core="{core}"' in text
    assert cl.lume_id(v) == ident
    # package name and core id map the way the packages.txt tests expect
    assert v.package.removeprefix("libretro-").replace("-", "_") == ident
    # the checksums follow the source file names (the downloads carry the package name, the
    # local patches keep theirs); the hashes are the upstream ones, so the files are too
    up, sums = _sums(_upstream(v)), _sums(text)
    profiles = _pgo_files(v)
    patches = cl.lume_patches(v)
    assert [h for h, n in sums if n not in profiles + patches] == [h for h, _ in up]
    # a PGO profile is pinned by the checksum of the file in aports/_pgo, a Lume patch by the
    # one of the file in aports/_lume_patches
    for h, n in sums:
        if n in profiles:
            assert h == hashlib.sha512((cl.PGO_DIR / n).read_bytes()).hexdigest(), n
        if n in patches:
            data = (cl.LUME_PATCH_DIR / v.upstream / n).read_bytes()
            assert h == hashlib.sha512(data).hexdigest(), n
    local = cl.local_sources(v) + profiles + patches
    assert all(n.startswith(v.package + "-") for _, n in sums if n not in local)
    assert [n for _, n in sums if n in local] == local
    assert re.search(r'^source="\$pkgname-\$(_commit|pkgver)\.tar\.(gz|xz)::', text, re.M)


@pytest.mark.parametrize("v", cl.VARIANTS, ids=ALL_IDS)
def test_local_sources_are_copied_unchanged(v):
    # abuild reads only the folder of the generated aport: its patches are byte copies
    for name in cl.local_sources(v):
        src = cl.upstream_path(v.upstream).parent / name
        dst = cl.target_path(v).parent / name
        assert dst.read_bytes() == src.read_bytes(), name
    # the PGO profiles too, byte copies of aports/_pgo
    for name in _pgo_files(v):
        assert (cl.target_path(v).parent / name).read_bytes() == (cl.PGO_DIR / name).read_bytes()
    # the Lume patches too, byte copies of aports/_lume_patches
    for name in cl.lume_patches(v):
        assert (cl.target_path(v).parent / name).read_bytes() == \
            (cl.LUME_PATCH_DIR / v.upstream / name).read_bytes()
    # and nothing else lives in the generated folder
    files = sorted(p.name for p in cl.target_path(v).parent.iterdir())
    assert files == sorted(["APKBUILD", *cl.local_sources(v), *_pgo_files(v),
                            *cl.lume_patches(v)])


def test_lume_patches_go_to_the_lume_builds_only():
    # lume-link: the gpsp link cable and the parallel-n64 input lockstep over netpacket, and the
    # gambatte network link cable, are in every Lume build of their core, never in the upstream
    # aport (the baseline) nor in a Cyclone build (and the optional TMSS boot ROM of picodrive,
    # docs/tuning/picodrive-ab.md)
    folders = sorted(p.name for p in cl.LUME_PATCH_DIR.iterdir())
    assert folders == ["libretro-fbalpha2012", "libretro-fbneo", "libretro-fceumm", "libretro-gambatte", "libretro-genesis-plus-gx",
                       "libretro-gpsp", "libretro-mame2003-plus",
                       "libretro-parallel-n64", "libretro-picodrive", "libretro-snes9x2005-plus"]
    for name in folders:
        patches = sorted(p.name for p in (cl.LUME_PATCH_DIR / name).iterdir())
        assert patches and all(re.fullmatch(r"\d{4}-[a-z0-9-]+\.patch", n) for n in patches)
        assert all(n not in cl.upstream_path(name).read_text() for n in patches)
    for name, patch in (
            ("libretro-gpsp", "0001-serial-link-cable-multiplayer-mode-over-netpacket.patch"),
            ("libretro-gambatte",
             "0001-libretro-network-link-cable-that-never-freezes-the-game.patch")):
        builds = [v for v in cl.VARIANTS if v.upstream == name]
        assert builds and all(cl.lume_patches(v) for v in builds)
        assert f"{name}-lume" in {v.package for v in builds}
        assert patch in cl.target_path(builds[0]).read_text()
    assert not any(cl.lume_patches(v) for v in cl.VARIANTS
                   if v.cyclone or v.upstream not in folders)
    n64 = [v for v in cl.VARIANTS if v.upstream == "libretro-parallel-n64"]
    assert n64 and all(cl.lume_patches(v) == [
        "0001-lume-link-input-lockstep-over-netpacket.patch",
        "0002-lume-link-a-desync-is-two-windows-in-a-row.patch",
        "0003-lume-link-a-hash-for-each-piece-of-rdram.patch",
        "0004-lume-link-a-desync-is-a-piece-that-stays-apart.patch",
        "0005-lume-link-one-piece-alone-takes-longer-to-be-a-desync.patch",
        "0006-ari64-cp0-moves-and-eret-without-the-interpreter.patch",
        "0007-ari64-arm64-link-the-conditional-branches-between-blocks.patch",
        "0008-ari64-a-small-cache-in-front-of-the-table-of-compiled-addresses.patch",
        "0009-rsp-hle-neon-for-the-audio-mixer-and-the-resampler.patch",
        "0010-glide64-do-not-set-again-the-gl-state-that-is-already-set.patch",
        "0011-glide64-a-neon-hash-for-the-texture-cache-where-there-is-no-crc32.patch",
        "0012-glide64-send-only-the-uniforms-that-changed.patch",
        "0013-rsp-hle-a-whole-display-list-of-a-streaming-microcode-goes-to-the-renderer.patch",
        "0014-glide64-keep-the-scissor-between-the-pieces-of-a-low-level-list.patch",
        "0015-glide64-give-gl-the-state-when-something-is-drawn-not-when-it-is-asked-for.patch",
        "0016-glide64-hash-a-texture-or-a-palette-again-only-when-it-was-loaded-again.patch",
        "0017-glide64-a-triangle-that-needs-no-clipping-goes-straight-to-the-batch.patch",
        "0018-glide64-a-picture-drawn-row-by-row-goes-in-one-batch.patch",
        "0019-glide64-texture-loads-in-one-pass.patch",
        "0020-glide64-the-colour-of-a-vertex-only-where-it-is-read.patch",
        "0021-crc32-read-the-words-without-the-overlap-test-of-a-fortified-memcpy.patch"] for v in n64)
    assert "libretro-parallel-n64-lume" in {v.package for v in n64}

    pico = [v for v in cl.VARIANTS if v.upstream == "libretro-picodrive"]
    assert {v.package for v in pico} >= {"libretro-picodrive-lume", "libretro-picodrive-lto-lume"}
    for v in pico:
        if cl.lume_patches(v):
            # lume-link 11.12: a load gives back the same FM timers and palette flag
            assert cl.lume_patches(v) == [
                "0001-optional-mega-drive-tmss-boot-rom.patch",
                "0002-state-a-load-gives-back-the-same-fm-timers-and-palette-flag.patch",
                # a 32X match goes on after a rollback with no byte of the state different
                "0003-state-a-load-goes-on-as-the-game-it-came-from.patch",
                # and the frames of the rollback, which nobody sees, are not drawn
                "0004-a-frame-run-again-in-a-match-is-not-drawn.patch"]
            assert "0001-optional-mega-drive-tmss-boot-rom.patch" in cl.target_path(v).read_text()
    # the upstream picodrive stays without it
    assert "tmss" not in cl.upstream_path("libretro-picodrive").read_text().lower()

    # lume-link 11.7: the save state of one layout on 32 and 64 bits, in every Lume build of
    # Genesis Plus GX (the adopted one and the LTO one), checked in the library by its mark
    gpgx = [v for v in cl.VARIANTS if v.upstream == "libretro-genesis-plus-gx"]
    assert {v.package for v in gpgx} >= {"libretro-genesis-plus-gx-lume",
                                         "libretro-genesis-plus-gx-lto-lume"}
    for v in gpgx:
        # lume-link 11.11: a state load keeps the Sega CD unit in the version register, and the
        # state carries the timing of the sound buffers and of the 68000 bus refresh
        assert cl.lume_patches(v) == ["0001-state-one-save-state-layout-on-32-and-64-bit.patch",
                                      "0002-state-load-keeps-the-sega-cd-unit-in-the-version-register.patch",
                                      "0003-state-the-timing-of-the-sound-buffers-and-the-bus-refresh.patch",
                                      "0004-state-a-fast-load-keeps-the-sound-timing-of-the-state.patch",
                                      "0005-state-the-frames-without-picture-and-a-load-lose-nothing.patch",
                                      "0006-state-the-pads-go-on-after-a-load.patch"]
        assert 'grep -qF "LUME-PTR64-STATE" "$_so"' in cl.target_path(v).read_text()
        # game-integrity-effects 2.1: the Game Gear screen is a patch of the upstream aport, so
        # the Lume builds take it too, before their own
        text = cl.target_path(v).read_text()
        # (2.3, 2.4, 2.17: and so are the filter of the dithering, the steady transparency and
        # the longer trail, over it)
        assert cl.local_sources(v) == ["0004-lume-game-gear-lcd.patch", "0005-lume-dither.patch",
                                       "0006-lume-steady-transparency.patch",
                                       "0007-lume-longer-trail.patch"]
        assert text.index("\t0004-lume-game-gear-lcd.patch") < text.index("\t0001-state-")
    assert "LUME-PTR64-STATE" not in cl.upstream_path("libretro-genesis-plus-gx").read_text()

    # lume-link 11.9: the same for the SNES core (snes9x2005 plus), the adopted Lume build and
    # the LTO one
    snes = [v for v in cl.VARIANTS if v.upstream == "libretro-snes9x2005-plus"]
    assert {v.package for v in snes} >= {"libretro-snes9x2005-plus-lume",
                                         "libretro-snes9x2005-plus-lto-lume"}
    for v in snes:
        assert cl.lume_patches(v) == ["0001-state-one-save-state-layout-on-32-and-64-bit.patch",
                                      "0002-apu-spc700-time-in-64-bit-arithmetic-on-every-build.patch",
                                      # emulator-code-tuning 2.2
                                      "0003-dma-clear-the-base-pointers-of-the-hdma.patch",
                                      "0004-superfx-rpix-writes-the-register-of-to.patch",
                                      "0005-superfx-threaded-interpreter.patch",
                                      "0006-gfx-whole-groups-of-four-pixels-of-a-tile.patch",
                                      "0007-gfx-lines-of-the-screen-four-pixels-at-a-time.patch",
                                      "0008-apu-no-work-for-silent-voices.patch",
                                      # emulator-code-tuning 6.1
                                      "0009-timing-horizontal-blank-and-hdma-where-the-console-has-them.patch",
                                      # emulator-code-tuning 6.7
                                      "0010-libretro-the-hdma-in-progress-in-the-save-state.patch",
                                      # emulator-code-tuning 6.4
                                      "0011-superfx-the-chip-at-the-pace-of-the-console.patch",
                                      # emulator-code-tuning 6.8
                                      "0012-libretro-what-the-chips-keep-in-the-save-state.patch",
                                      # emulator-code-tuning 9.1 and 9.2
                                      "0013-timing-the-interrupt-at-the-end-of-the-instruction.patch",
                                      "0014-dsp4-the-one-of-the-current-snes9x.patch"]
        assert 'grep -qF "LUME-PTR64-STATE" "$_so"' in cl.target_path(v).read_text()
    assert "LUME-PTR64-STATE" not in cl.upstream_path("libretro-snes9x2005-plus").read_text()


def test_snes9x2005_state_patch_text():
    # lume-link 11.9: one save state layout on 32 and 64 bits, no pointer value in the state,
    # the mark in the library, and the old 32-bit states still read on a 32-bit build
    patch = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" /
             "0001-state-one-save-state-layout-on-32-and-64-bit.patch").read_text()
    assert "+++ b/libretro.c" in patch
    assert '#define LUME_STATE_MAGIC     "LUME-PTR64-STATE"' in patch
    assert "__attribute__((used)) const char lume_state_magic" in patch
    # the layout of a 64-bit build, pinned on every build
    for size in ("sizeof(lume_w_cpu) == 128", "sizeof(lume_w_icpu) == 64",
                 "sizeof(lume_w_sa1) == 65680"):
        assert f"_Static_assert({size}" in patch
    # the old size of the build is still read the upstream way
    assert "size != lume_native_state_size()" in patch
    # the pending CPU event is kept for a state of the new layout
    assert "if (!lume_marked)\n+      S9xReschedule();" in patch
    # the SPC700 time in 64-bit arithmetic on every build (a 32-bit `long` product wrapped)
    apu = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" /
           "0002-apu-spc700-time-in-64-bit-arithmetic-on-every-build.patch").read_text()
    assert "+++ b/source/apu_blargg.c" in apu
    assert "(int64_t) ratio_numerator * ((int64_t) cpucycles - reference_time)" in apu
    assert "+#define S9X_APU_GET_CLOCK(cpucycles)\t\tlume_apu_clock(cpucycles)" in apu


def test_snes9x2005_speed_patches_text():
    # emulator-code-tuning 2.2: what an upgrade of the core must not lose
    d = cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus"
    text = {p.name[:4]: p.read_text() for p in d.glob("*.patch")}
    assert "+      HDMABasePointers [i] = NULL;" in text["0003"]
    # the new interpreter takes only the runs without a limit of instructions, and the old one stays
    fx = text["0005"]
    assert "+   if (nInstructions == ~0u) /* Lume: until STOP, see fxthread.c */\n+      return fx_run_threaded();" in fx
    assert "+++ b/source/fxthread.c" in fx and "source/fxthread.c" in fx.split("+++ b/source/fxinst.c")[0]
    for number in ("0005", "0006", "0007", "0008"):
        head = text[number].split("\n---\n")[0]
        assert "Measured" in head and "After an upgrade:" in head
    # the fortified memcpy() of Alpine made the tile writers slower than no patch at all
    for number in ("0006", "0007"):
        added = [ln for ln in text[number].splitlines() if ln.startswith("+") and "No memcpy()" not in ln]
        assert not [ln for ln in added if "memcpy(" in ln]
        # each patch goes on alone: only files of its own, or one the others leave alone
    owned = {n: {ln[6:] for ln in t.splitlines() if ln.startswith("+++ b/")} for n, t in text.items() if n > "0002"}
    assert owned["0006"] == {"source/tile.c", "source/tile_four.h"}
    assert owned["0007"] == {"source/gfx.c", "source/gfx_four.h"}


def test_snes9x2005_timing_patch_text():
    # emulator-code-tuning 6.1: the black bars a game draws in the horizontal blank do not blink
    text = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" /
            "0009-timing-horizontal-blank-and-hdma-where-the-console-has-them.patch").read_text()
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    removed = [ln[1:] for ln in text.splitlines() if ln.startswith("-") and not ln.startswith("---")]
    # the blank starts at dot 274 in both places that set it (the start of the core and of a game)
    assert "#define SNES_HBLANK_START_DOT   274" in added
    assert len([ln for ln in added if "Settings.HBlankStart = (SNES_HBLANK_START_DOT *" in ln]) == 2
    assert len([ln for ln in removed if "Settings.HBlankStart = (256 *" in ln]) == 2
    # the reads of the HDMA table are charged once: the counter goes back after each of the two reads
    assert len([ln for ln in added if ln.split() == ["CPU.Cycles", "=", "cycles;"]]) == 2
    # the next indirect address belongs to the last line of the entry, on both ways out of a line
    assert len([ln for ln in added if ln.strip() == "lume_hdma_line_done(p);"]) == 2
    assert len([ln for ln in removed if ln.strip() == "p->LineCount--;"]) == 2
    assert "   CPU.IRQCycleCount = 2;" in added
    # general, for every game: no name and no ROM id in the code
    assert not [ln for ln in added if "match_na" in ln or "match_id" in ln or "ROMName" in ln]
    head = text.split("\n---\n")[0]
    assert "Measured" in head and "After an upgrade:" in head


def test_snes9x2005_hdma_state_patch_text():
    # emulator-code-tuning 6.7: a loaded game goes on as the one that kept running
    text = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" /
            "0010-libretro-the-hdma-in-progress-in-the-save-state.patch").read_text()
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    removed = [ln for ln in text.splitlines() if ln.startswith("-") and not ln.startswith("---")]
    assert not removed
    assert '#define LUME_HDMA_MAGIC     "LUMEHDMA"' in added
    # in a block that was always zero: the size of the state is the same on every build
    assert '_Static_assert(sizeof(lume_w_hdma) == 28, "lume_w_hdma layout");' in added
    assert "   lume_save_hdma(w->Map);" in added
    assert "   lume_load_hdma(lume_layout ? lume_sa1.Map : NULL);" in added
    # a state made before the patch still has the channels of the game
    assert "      IPPU.HDMA = CPU.V_Counter <= PPU.ScreenHeight ? Memory.FillRAM [0x420c] : 0;" in added
    head = text.split("\n---\n")[0]
    assert "Measured" in head and "After an upgrade:" in head


def test_snes9x2005_superfx_pace_patch_text():
    # emulator-code-tuning 6.4: the Super FX has the time of the console, the same for every game
    text = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" /
            "0011-superfx-the-chip-at-the-pace-of-the-console.patch").read_text()
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    removed = [ln[1:] for ln in text.splitlines() if ln.startswith("-") and not ln.startswith("---")]
    assert "#define SUPERFX_SPEED 110" in added
    assert "         FxEmulate(SNES_CYCLES_PER_SCANLINE * SUPERFX_SPEED / 100);" in added
    # no run without a limit is left, and no speed by the name of a game
    assert "            FxEmulate(~0);" in removed
    assert not [ln for ln in added if "~0u)" in ln and "FxEmulate" in ln]
    assert not [ln for ln in added if "match_na" in ln or "match_id" in ln or "WinterGold" in ln]
    # the state in the middle of a routine: a mark of its own, in a block that was always zero
    assert '#define LUME_GSU_MAGIC     "LUMEGSU1"' in added
    assert "      if (lume_marked && Settings.SuperFX)" in added
    head = text.split("\n---\n")[0]
    assert "Measured" in head and "After an upgrade:" in head


def test_snes9x2005_chips_state_patch_text():
    # emulator-code-tuning 6.8: the save state carries what each chip of the cartridge keeps
    text = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" /
            "0012-libretro-what-the-chips-keep-in-the-save-state.patch").read_text()
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    removed = [ln for ln in text.split("\n---\n", 1)[1].splitlines() if ln.startswith("-") and not ln.startswith("---")]
    assert not removed
    # a mark for each chip: an older state, or one of another chip, leaves it alone
    for chip in ("LUMEDSP1", "LUMEOBC1", "LUMEST10", "LUMESA1W"):
        assert [ln for ln in added if ln.startswith("#define") and f'"{chip}"' in ln], chip
    # the chips are after the 36 bytes of the Super FX and the 28 of the HDMA, and do not meet
    assert "#define LUME_DSP_AT 128" in added
    assert "#define LUME_CHIP_AT        2048" in added
    # the banks of the SA1 are in the map before any program address is made from it
    assert text.index("+      lume_sa1_rom_map();") < text.index("    S9xFixSA1AfterSnapshotLoad();")
    # chosen by the chip, never by the name of a game
    assert not [ln for ln in added if "match_na" in ln or "match_id" in ln or "ROMName" in ln]
    head = text.split("\n---\n")[0]
    assert "Measured" in head and "After an upgrade:" in head


def test_snes9x2005_interrupt_patch_text():
    # emulator-code-tuning 9.1: the interrupt at the end of the instruction, as the console
    text = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" / "0013-timing-the-interrupt-at-the-end-of-the-instruction.patch").read_text()
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    removed = [ln[1:] for ln in text.split("\n---\n", 1)[1].splitlines() if ln.startswith("-") and not ln.startswith("---")]
    assert "   CPU.IRQCycleCount = 2;" in removed
    assert "   CPU.IRQCycleCount = CheckFlag(IRQ) || CPU.Cycles < CPU.NextEvent ? 1 : 0;" in added
    # the line goes up 14 cycles after the dot; a timer set too late is still a missed one
    assert "#define LUME_IRQ_RISE 14" in added
    assert "         if (dot < CPU.Cycles)" in added
    # the registers of a line are taken where the current Snes9x draws it, with no event of its own
    assert "#define LUME_LINE_TAKEN 512" in added
    assert added.count("         lume_line_due = true;") == 2
    assert len([ln for ln in removed if ln == "         RenderLine(CPU.V_Counter - FIRST_VISIBLE_LINE);"]) == 2
    assert added.count("      if (lume_line_due)") == 2
    assert len([ln for ln in added if ln.strip() == "LUME_TAKE_LINE();"]) == 2
    # the flags of the sprites of a line are there when the game reads them
    assert "         LUME_TAKE_LINE(); /* the flags of its sprites */" in added
    # general, for every game
    assert not [ln for ln in added if "match_na" in ln or "match_id" in ln or "ROMName" in ln]
    head = text.split("\n---\n")[0]
    assert "Measured" in head and "After an upgrade:" in head


def test_snes9x2005_dsp4_patch_text():
    # emulator-code-tuning 9.2: the whole DSP-4, with the credit and the license of where it comes from
    text = (cl.LUME_PATCH_DIR / "libretro-snes9x2005-plus" / "0014-dsp4-the-one-of-the-current-snes9x.patch").read_text()
    added = [ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++")]
    head = text.split("\n---\n")[0]
    assert "Snes9x license" in head and "Measured" in head and "After an upgrade:" in head
    assert [ln for ln in added if "credit are given on Overload's DSP website" in ln]
    # no command writes or reads past its buffer
    assert [ln for ln in added if "DSP4.out_count <= sizeof(DSP4.output) - 2" in ln]
    assert [ln for ln in added if "DSP4.parameters[DSP4.in_index & 0x1ff] = DSP4.byte;" in ln]
    # the state of the older chip has another layout: it is told by its number
    assert [ln for ln in added if "#define LUME_DSP_KIND" in ln and "Settings.DSP == 4 ? 0x14" in ln]
    assert {ln[6:] for ln in text.splitlines() if ln.startswith("+++ b/")} == {"source/dsp1.c", "source/dsp4.h",
                                                                               "source/dsp4emu.c"}


def test_snes9x2005_version_of_the_lume_build():
    # lume-link compares the version: the patched core is not the one of upstream
    for v in cl.VARIANTS:
        if v.upstream == "libretro-snes9x2005-plus" and cl.lume_patches(v):
            assert 'display_version = "v1.36-lume1"' in cl.target_path(v).read_text(), v.package


# The patches of each core that plays matches by the input of the two (`how` input) or on the cable,
# as they were when somebody last looked at what they do to a match
LINK_PATCHES = {
    "libretro-fbalpha2012": "f7830a70c22d3f9d",
    "libretro-fbneo": "c5dd99d0100e3977",
    "libretro-fceumm": "48114fe9314f6550",
    "libretro-gambatte": "f3d969dc75c5f4cd",
    "libretro-genesis-plus-gx": "a44bdbe76c9702d8",
    "libretro-gpsp": "386c3608e59d8ee4",
    "libretro-parallel-n64": "d28dc57c737d8505",
    "libretro-picodrive": "80e7fe0ac304507c",
    "libretro-snes9x2005-plus": "7ce8c4a9dd24ff6d",
}


def test_a_changed_patch_of_a_core_that_links_is_looked_at():
    # two consoles with images of different days compare only display_version (linkmatch.rs): a patch
    # that changes the state, what the game sees or the messages of the cable must raise the "-lumeN"
    # of the core in INFO_OVERRIDES, and one that only makes it faster must not (a good match would be
    # refused). Decide that, then write the new digest here.
    cat = json.loads((REPO_ROOT / "aports/lume-games/files/usr/share/lume/systems.json").read_text())
    packages = {c["package"] for c in cat["cores"].values() if c.get("link")}
    linked = {v.upstream for v in cl.VARIANTS if v.package in packages and cl.lume_patches(v)}
    now = {name: hashlib.sha256(b"".join(p.read_bytes() for p in sorted((cl.LUME_PATCH_DIR / name).glob("*.patch"))))
           .hexdigest()[:16] for name in linked}
    assert now == LINK_PATCHES, "raise display_version in INFO_OVERRIDES if a match changes; then this table"


def test_patch_marker_is_checked_in_the_patched_builds():
    # the gambatte link cable: package() fails when the text of the patch is not in the
    # library (a patch that did not apply, or a build without HAVE_NETWORK)
    assert set(cl.PATCH_MARKERS) <= {p.name for p in cl.LUME_PATCH_DIR.iterdir()}
    for v in cl.VARIANTS:
        text = cl.target_path(v).read_text()
        marker = cl.PATCH_MARKERS.get(v.upstream)
        checked = marker is not None and bool(cl.lume_patches(v))
        assert ("the Lume patches are not in" in text) is checked, v.package
        if checked:
            assert f'grep -qF "{marker}" "$_so"' in text
    text = (cl.APORTS / "libretro-gambatte-lume" / "APKBUILD").read_text()
    assert 'grep -qF "pair: start as the " "$_so"' in text


def test_gambatte_link_patch_text():
    # the patch keeps the wire frames of upstream (both consoles run the same core version, but
    # a PC with the upstream core still links) and never blocks the game
    patch = (cl.LUME_PATCH_DIR / "libretro-gambatte" /
             "0001-libretro-network-link-cable-that-never-freezes-the-game.patch").read_text()
    assert "+#define LINK_ANSWER_TIMEOUT_MS 100" in patch
    assert "+#define LINK_FRAME_ANSWER 128" in patch
    assert "MSG_NOSIGNAL" in patch and "TCP_NODELAY" in patch and "EINPROGRESS" in patch
    # the server binds the address of the core options (D11: only the link interface)
    assert "inet_pton(AF_INET, hostname_.c_str(), &server_addr.sin_addr)" in patch
    assert '+\tfprintf(stderr, "[Gambatte] link: %s\\n", msg);' in patch


def test_flags_per_architecture():
    assert cl.FLAGS == {"armv7": ARMV7, "aarch64": AARCH64, "x86_64": ""}
    assert not re.search(r"-Ofast|-flto|-O\d", ARMV7 + " " + AARCH64)
    # LTO lives apart from the CPU flags, for the LTO variant only (lume-gpu 5.2)
    assert cl.LTO_FLAGS == LTO_FLAGS and cl.LTO_ARCHES == ("armv7", "aarch64")


def test_upstream_cflags_are_covered_by_the_lume_flags():
    # pcsx-rearmed and picodrive pass -marm and -mfpu=neon on armv7 themselves; the lume
    # build empties that variable because its own flags have both (neon-vfpv4 is NEON)
    seen = set()
    for v in PLAIN:
        for m in re.finditer(r'\b_cflags="([^"]*)"', _upstream(v)):
            seen |= set(m.group(1).split())
    assert seen == {"-marm", "-mfpu=neon"} == cl.UPSTREAM_CFLAGS_COVERED
    assert "-marm" in ARMV7.split()


# --- build(): what make sees ---

def _bin(tmp_path, readelf=None):
    bindir = tmp_path / "bin"
    bindir.mkdir(exist_ok=True)
    # make, and cmake for the CMake cores (PPSSPP): both only print what they would get
    for tool in ("make", "cmake"):
        fake = bindir / tool
        fake.write_text('#!/bin/sh\nprintf "CFLAGS=%s\\nCXXFLAGS=%s\\nARGS=%s\\n" '
                        '"$CFLAGS" "$CXXFLAGS" "$*"\n')
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
    if readelf is not None:
        fake = bindir / "readelf"
        fake.write_text(f"#!/bin/sh\n{readelf}\n")
        fake.chmod(fake.stat().st_mode | stat.S_IEXEC)
    return bindir


def _fake_profiles(tmp_path, v):
    """What abuild unpacks from the profile sources; build() stops without it."""
    for arch in v.profile_arches:
        d = tmp_path / "src" / f"pgo-profile-{arch}"
        d.mkdir(parents=True)
        (d / "a.gcda").write_bytes(b"x")


def _run_build(tmp_path, apkbuild, carch, distro=DISTRO):
    """Source an APKBUILD for CARCH and run build() with a fake make on PATH; returns the
    CFLAGS, CXXFLAGS and arguments of the last make call. The FFmpeg copy PPSSPP builds first
    is skipped (test_aports.test_ppsspp_ffmpeg_configure covers it)."""
    script = (f'CFLAGS="{distro}"\nCXXFLAGS="{distro}"\nexport CFLAGS CXXFLAGS\n. "$1"\n'
              "_ffmpeg_build() { :; }\nbuild\n")
    out = subprocess.run(["sh", "-c", script, "sh", str(apkbuild)],
                         env={"CARCH": carch, "srcdir": str(tmp_path / "src"),
                              "PATH": f"{_bin(tmp_path)}:/usr/bin:/bin"},
                         capture_output=True, text=True, check=True).stdout.splitlines()
    got =dict(line.split("=", 1) for line in out[-3:])
    return got["CFLAGS"].split(), got["CXXFLAGS"].split(), got["ARGS"].split()


@pytest.mark.parametrize("v", PLAIN, ids=PLAIN_IDS)
@pytest.mark.parametrize("carch,flags", [("armv7", ARMV7), ("aarch64", AARCH64), ("x86_64", "")])
def test_flags_reach_make_and_nothing_else_changes(tmp_path, v, carch, flags):
    _fake_profiles(tmp_path, v)
    cflags, cxxflags, args = _run_build(tmp_path, cl.target_path(v), carch)
    assert any(f.startswith("-fprofile-use=") for f in cflags) is (carch in v.profile_arches)
    expected, base = flags.split(), DISTRO.split()
    for got in (cflags, cxxflags):
        # the distro flags first, then the CPU flags, once each and at the end
        assert got[:len(base)] == base
        assert got[len(base):len(base) + len(expected)] == expected
        rest = got[len(base) + len(expected):]
        assert not [f for f in rest if f.startswith(("-O", "-flto", "-march", "-mtune", "-mfpu", "-mcpu"))]
        assert sum(f.startswith("-mcpu") for f in got) == (1 if expected else 0)
    # the make command line is the one of the upstream aport, plus the recompiler variables of
    # the RECOMPILERS cores (lume-gpu 5.11) and nothing else; an aport that passes CFLAGS on the
    # command line (blueMSX) gets there the same flags the upstream build would with them
    assert args == _run_build(tmp_path, cl.upstream_path(v.upstream), carch,
                              " ".join([DISTRO, flags]).strip())[2] + \
        RECOMPILER_ARGS.get(v.upstream, {}).get(carch, [])
    assert not [a for a in args if a.startswith(("CFLAGS=", "CXXFLAGS=", "USE_CYCLONE", "USE_DRZ80", "ARM="))]


# --- the PGO variant (lume-gpu 5.8) ---

def test_pgo_variants_only_for_the_cores_with_a_profile():
    assert [v.upstream for v in PGO] == list(cl.PGO_PROFILES)
    from lume_tool.packages import is_test_only
    for v in PGO:
        assert v.package == v.upstream + "-pgo-lume" and not v.lto and not v.cyclone
        text = cl.target_path(v).read_text()
        if v.package in cl.ADOPTED:
            # adopted: in the image, every architecture of the upstream (the ones without a
            # profile build the plain _lume flags)
            assert not is_test_only(cl.target_path(v))
            assert _arch(text) == _arch(cl.upstream_path(v.upstream).read_text())
        else:
            # out of every image build until the A/B adopts it (only `lume pkg` builds it)
            assert is_test_only(cl.target_path(v))
            assert _arch(text) == " ".join(cl.PGO_PROFILES[v.upstream])
    # a core takes its profile in one build only: its own package or the plain _lume build
    assert not set(cl.PGO_PROFILES) & set(cl.PGO_IN_LUME)
    assert [v.upstream for v in PROFILED if not v.pgo] == list(cl.PGO_IN_LUME)
    for v in PROFILED:
        text = cl.target_path(v).read_text()
        if not v.pgo:
            # in the image under the same core id (the options on the cards stay valid), on
            # every architecture of the upstream
            assert v.package in cl.ADOPTED and not is_test_only(cl.target_path(v))
            assert _arch(text) == _arch(_upstream(v))
        assert f'_lume_pgo_arches="{" ".join(v.profile_arches)}"' in text
        for name in _pgo_files(v):
            # one top folder pgo-profile-<arch>/ of .gcda files named relative to the build
            # folder (no absolute, mangled build path left in them)
            arch = name.removesuffix(".tar.xz").rsplit("-", 1)[1]
            with tarfile.open(cl.PGO_DIR / name) as tar:
                names = tar.getnames()
            assert names and all(n.startswith(f"pgo-profile-{arch}/") for n in names)
            assert all(n.endswith(".gcda") and "#pgo#" not in n for n in names)


@pytest.mark.parametrize("v", PROFILED, ids=[v.package for v in PROFILED])
def test_pgo_build_reads_the_profile_from_any_build_folder(tmp_path, v):
    arch = v.profile_arches[0]
    src = tmp_path / "src"
    (src / f"pgo-profile-{arch}").mkdir(parents=True)
    (src / f"pgo-profile-{arch}" / "a.gcda").write_bytes(b"x")
    script = (f'CFLAGS="{DISTRO}"\nCXXFLAGS="{DISTRO}"\nexport CFLAGS CXXFLAGS\n'
              f'srcdir="{src}"\n. "$1"\nbuild\n')
    env = {"CARCH": arch, "PATH": f"{_bin(tmp_path)}:/usr/bin:/bin"}
    out = subprocess.run(["sh", "-c", script, "sh", str(cl.target_path(v))], env=env,
                         capture_output=True, text=True, check=True).stdout.splitlines()
    cflags = dict(line.split("=", 1) for line in out[-3:])["CFLAGS"].split()
    builddir = re.search(r'^builddir="\$srcdir/([^"]+)"$', cl.target_path(v).read_text(), re.M)
    commit = re.search(r'^_commit="([^"]+)"$', cl.target_path(v).read_text(), re.M).group(1)
    assert f"-fprofile-use={src}/pgo-profile-{arch}" in cflags
    assert f"-fprofile-prefix-path={src}/" + builddir.group(1).replace("$_commit", commit) in cflags
    # a function that no longer matches its profile warns in the log, it does not stop the image
    assert {"-fprofile-partial-training", "-fprofile-correction",
            "-Wno-error=coverage-mismatch"} <= set(cflags)
    assert "-Wno-coverage-mismatch" not in cflags
    # the CPU flags still come first, the profile flags after them
    cpu = {"armv7": "-mcpu=cortex-a7", "aarch64": "-mcpu=cortex-a35"}[arch]
    assert cflags.index(cpu) < cflags.index(f"-fprofile-use={src}/pgo-profile-{arch}")
    # no profile: the build stops instead of building without it
    (src / f"pgo-profile-{arch}" / "a.gcda").unlink()
    bad = subprocess.run(["sh", "-c", "error() { echo \"$@\" >&2; }\n" + script, "sh",
                          str(cl.target_path(v))], env=env, capture_output=True, text=True)
    assert bad.returncode != 0 and "no profile" in bad.stderr


@pytest.mark.parametrize("v", [v for v in PROFILED if v.upstream in cl.PGO_STRICT],
                         ids=lambda v: v.package)
@pytest.mark.parametrize("message, stops", [
    ("number of counters in profile data for function 'f' does not match its profile data", True),
    ("the control flow of function 'f' does not match its profile data", True),
    ("source locations for function 'f' have changed, the profile data may be out of date", False)])
def test_a_strict_build_stops_when_a_function_lost_its_profile(tmp_path, v, message, stops):
    from lume_tool import profile_check
    arch = v.profile_arches[0]
    line = f"a.c:1:2: warning: {message} [-Wcoverage-mismatch]"
    assert bool(profile_check.parse(line).lost) == stops      # the recipe and the tool agree
    src = tmp_path / "src"
    (src / f"pgo-profile-{arch}").mkdir(parents=True)
    (src / f"pgo-profile-{arch}" / "a.gcda").write_bytes(b"x")
    script = ('error() { echo "$@" >&2; }\nsrcdir="$2"\n. "$1"\n'
              '_upstream_build() { echo "$LINE"; }\nbuild\n')
    run = subprocess.run(["sh", "-c", script, "sh", str(cl.target_path(v)), str(src)],
                         env={"CARCH": arch, "LINE": line, "PATH": "/usr/bin:/bin"}, capture_output=True, text=True)
    assert (run.returncode != 0) == stops, run.stderr
    assert line in run.stdout and ("lost their profile" in run.stderr) == stops
    assert (src / profile_check.LOG_NAME).is_file()


def test_pgo_training_builds_write_the_profile_named_for_any_build_folder(tmp_path):
    assert [v.upstream for v in PGO_GEN] == list(cl.PGO_TRAIN)
    from lume_tool.packages import is_test_only
    for v in PGO_GEN:
        assert v.package == v.upstream + "-pgogen-lume" and not v.lto and not v.pgo
        # a test package, never in an image, built only for the architectures it trains
        assert is_test_only(cl.target_path(v))
        assert _arch(cl.target_path(v).read_text()) == " ".join(cl.PGO_TRAIN[v.upstream])
        arch = cl.PGO_TRAIN[v.upstream][0]
        script = (f'CFLAGS="{DISTRO}"\nCXXFLAGS="{DISTRO}"\nexport CFLAGS CXXFLAGS\n'
                  f'srcdir="{tmp_path}"\n. "$1"\nbuild\n')
        out = subprocess.run(["sh", "-c", script, "sh", str(cl.target_path(v))],
                             env={"CARCH": arch, "PATH": f"{_bin(tmp_path)}:/usr/bin:/bin"},
                             capture_output=True, text=True, check=True).stdout.splitlines()
        cflags = dict(line.split("=", 1) for line in out[-3:])["CFLAGS"].split()
        core = cl.core_id(_upstream(v))
        # the distro flags and the CPU flags of every _lume build first (the official -pgo-lume
        # build uses the same, so GCC accepts the profile), then the counters
        base = DISTRO.split() + ARMV7.split()
        assert cflags[:len(base)] == base
        assert f"-fprofile-generate={cl.PGO_CARD_DIR}/{core}" in cflags
        assert any(f.startswith(f"-fprofile-prefix-path={tmp_path}/") for f in cflags)


def test_pack_profile_is_reproducible_and_refuses_absolute_names(tmp_path, monkeypatch):
    monkeypatch.setattr(cl, "PGO_DIR", tmp_path / "_pgo")
    up = next(iter(cl.PGO_TRAIN))
    arch = cl.PGO_TRAIN[up][0]
    d = tmp_path / "gcda"
    d.mkdir()
    (d / "src#burn#a.gcda").write_bytes(b"a")
    (d / "src#burn#b.gcda").write_bytes(b"bb")
    (d / "notes.txt").write_text("ignored")
    out = cl.pack_profile(up, arch, d)
    first = out.read_bytes()
    assert cl.pack_profile(up, arch, d).read_bytes() == first      # same input, same bytes
    with tarfile.open(out) as tar:
        assert tar.getnames() == [f"pgo-profile-{arch}/src#burn#a.gcda",
                                  f"pgo-profile-{arch}/src#burn#b.gcda"]
    (d / "#pgo#src#X#c.gcda").write_bytes(b"c")                     # a hand build's name
    with pytest.raises(cl.CoresLumeError, match="absolute"):
        cl.pack_profile(up, arch, d)
    with pytest.raises(cl.CoresLumeError):
        cl.pack_profile("libretro-fceumm", arch, d)                  # no training build
    (d / "#pgo#src#X#c.gcda").unlink()
    # a package written by hand that takes a profile, on its own architecture only
    assert cl.pack_profile("libretro-yabause", "armv7", d).name == "libretro-yabause-armv7.tar.xz"
    with pytest.raises(cl.CoresLumeError):
        cl.pack_profile("libretro-yabause", "aarch64", d)


# --- the recompilers (lume-gpu 5.11) ---

# What upstream's own ARM builds set (jni/Android.mk of each core, read in the pinned sources)
RECOMPILER_ARGS = {
    "libretro-picodrive": {"armv7": ["use_sh2drc=1"]},
    "libretro-gpsp": {"armv7": ["HAVE_DYNAREC=1", "CPU_ARCH=arm"],
                      "aarch64": ["HAVE_DYNAREC=1", "CPU_ARCH=arm64"]},
}
RECOMPILER_SYMBOLS = {"libretro-picodrive": "sh2_execute_drc",
                      "libretro-gpsp": "execute_arm_translate_internal"}
REC = [v for v in cl.VARIANTS if v.upstream in RECOMPILER_ARGS and not v.cyclone]
REC_IDS = [v.package for v in REC]


def test_recompilers_table():
    assert {k: dict(r.make_args) for k, r in cl.RECOMPILERS.items()} == {
        k: {a: " ".join(args) for a, args in d.items()} for k, d in RECOMPILER_ARGS.items()}
    assert {k: r.symbol for k, r in cl.RECOMPILERS.items()} == RECOMPILER_SYMBOLS
    # the _lume build and its LTO variant of each, its PGO training build when it has one (the
    # profile must match the official build), its PGO build when it has a profile, and no other
    assert sorted(REC_IDS) == sorted(
        f"{u}{s}-lume" for u in RECOMPILER_ARGS
        for s in ("", "-lto") + (("-pgogen",) if u in cl.PGO_TRAIN else ())
        + (("-pgo",) if u in cl.PGO_PROFILES else ()))
    assert [v.package for v in cl.VARIANTS if cl.recompiler(v)] == REC_IDS
    # x86_64 keeps the upstream build (gpsp already has its x86 dynarec there)
    assert not [a for r in cl.RECOMPILERS.values() for a, _ in r.make_args if a == "x86_64"]


@pytest.mark.parametrize("v", REC, ids=REC_IDS)
@pytest.mark.parametrize("carch", ["armv7", "aarch64", "x86_64"])
def test_recompiler_variables_reach_make_per_arch(tmp_path, v, carch):
    if v.lto and carch == "x86_64":
        pytest.skip("the LTO variant is built for the consoles only")
    if v.pgo and carch not in v.profile_arches:
        pytest.skip("the PGO build is made only for the architectures of its profile")
    if v.lto:
        run = _run_lto_build(tmp_path, cl.target_path(v), carch)
        assert run.returncode == 0, run.stderr
        args = dict(line.split("=", 1) for line in run.stdout.splitlines()[-3:])["ARGS"].split()
    else:
        _fake_profiles(tmp_path, v)
        args = _run_build(tmp_path, cl.target_path(v), carch)[2]
    upstream = _run_build(tmp_path, cl.upstream_path(v.upstream), carch)[2]
    assert args == upstream + RECOMPILER_ARGS[v.upstream].get(carch, [])


@pytest.mark.parametrize("upstream", sorted(RECOMPILER_ARGS))
@pytest.mark.parametrize("carch", ["armv7", "aarch64", "x86_64"])
def test_upstream_build_stays_without_the_recompiler(tmp_path, upstream, carch):
    # the baseline the _lume builds are measured against: the upstream make line, untouched
    args = _run_build(tmp_path, cl.upstream_path(upstream), carch)[2]
    assert not [a for a in args if a.startswith(("use_sh2drc", "HAVE_DYNAREC", "CPU_ARCH"))]
    text = _upstream(cl.Variant(upstream))
    assert not re.search(r"use_sh2drc|HAVE_DYNAREC=|CPU_ARCH=", text.split("build() {", 1)[1])


@pytest.mark.parametrize("v", REC, ids=REC_IDS)
@pytest.mark.parametrize("carch", ["armv7", "aarch64"])
def test_recompiler_package_needs_the_symbol(tmp_path, v, carch):
    sym = RECOMPILER_SYMBOLS[v.upstream]
    run, _ = _package(tmp_path, v, carch, readelf=f"echo '{NEON}'; echo '42: 0 FUNC {sym}'")
    assert run.returncode == 0, run.stderr
    (tmp_path / "b").mkdir()
    # a near name (a prefix of another symbol) does not count
    run, _ = _package(tmp_path / "b", v, carch, readelf=f"echo '{NEON}'; echo '42: 0 FUNC {sym}_x'")
    assert run.returncode != 0 and f"{sym} is not in" in run.stderr


@pytest.mark.parametrize("v", REC, ids=REC_IDS)
def test_recompiler_check_not_on_x86_64(tmp_path, v):
    run, _ = _package(tmp_path, v, "x86_64", readelf="echo")
    assert run.returncode == 0, run.stderr


@pytest.mark.parametrize("v", [v for v in cl.VARIANTS if v not in REC],
                         ids=[v.package for v in cl.VARIANTS if v not in REC])
def test_no_recompiler_block_in_the_other_builds(v):
    text = cl.target_path(v).read_text()
    assert "_lume_make" not in text and "the recompiler is off" not in text


@pytest.mark.parametrize("v", CYCLONE, ids=CYCLONE_IDS)
def test_cyclone_builds_pass_the_assembly_cpu_cores(tmp_path, v):
    cflags, _, args = _run_build(tmp_path, cl.target_path(v), "armv7")
    assert cflags[-4:] == ARMV7.split()
    upstream_args = _run_build(tmp_path, cl.upstream_path(v.upstream), "armv7")[2]
    assert args[:len(upstream_args)] == upstream_args
    # mame2000 needs ARM=1 (the board platforms of its Makefile set it together with the
    # assembly cores); the mame2003-plus Makefile reads it only inside its board platforms
    assert args[len(upstream_args):] == (["ARM=1"] if v.upstream == "libretro-mame2000" else []) + [
        "USE_CYCLONE=1", "USE_DRZ80=1"]
    # a suspended variant is not built (arch=""), the others only on armv7
    assert aport_arches(cl.target_path(v)) == ([] if v.package in cl.SUSPENDED else ["armv7"])


# --- the LTO variants (lume-gpu 5.2) ---

def _run_lto_build(tmp_path, apkbuild, carch, lto_objects=True):
    """build() of an LTO variant in a fake build folder with one object, the fake make and a
    fake readelf that shows LTO sections or not; returns the process."""
    work = tmp_path / "work"
    work.mkdir()
    (work / "obj").mkdir()
    (work / "obj" / "core.o").write_text("o")
    section = "  [ 5] .gnu.lto_.symtab.0 PROGBITS" if lto_objects else "  [ 1] .text PROGBITS"
    bindir = _bin(tmp_path, readelf=f"echo '{section}'")
    script = (f'CFLAGS="{DISTRO}"\nCXXFLAGS="{DISTRO}"\nexport CFLAGS CXXFLAGS\n'
              'error() { echo "error: $*" >&2; }\n. "$1"\nbuild\n')
    return subprocess.run(["sh", "-c", script, "sh", str(apkbuild)], cwd=work,
                          env={"CARCH": carch, "PATH": f"{bindir}:/usr/bin:/bin"},
                          capture_output=True, text=True)


def test_every_plain_lume_build_has_one_lto_variant():
    assert [v.upstream for v in LTO] == [v.upstream for v in PLAIN]
    assert all(v.label == "Lume, LTO" and not v.cyclone and not v.make_args for v in LTO)
    assert LTO_IDS == [p.removesuffix("-lume") + "-lto-lume" for p in PLAIN_IDS]
    # none of the suspended Cyclone builds gets one
    assert not [v for v in LTO if v.package in cl.SUSPENDED]


@pytest.mark.parametrize("v", LTO, ids=LTO_IDS)
@pytest.mark.parametrize("carch,flags", [("armv7", ARMV7), ("aarch64", AARCH64)])
def test_lto_variant_adds_lto_and_nothing_else(tmp_path, v, carch, flags):
    run = _run_lto_build(tmp_path, cl.target_path(v), carch)
    assert run.returncode == 0, run.stderr
    got = dict(line.split("=", 1) for line in run.stdout.splitlines()[-3:])
    plain = next(p for p in PLAIN if p.upstream == v.upstream)
    _fake_profiles(tmp_path, plain)
    want_c, want_cxx, want_args = _run_build(tmp_path, cl.target_path(plain), carch)
    if plain.profile_arches:
        # the profile is the plain build's alone (PGO_IN_LUME), never in the LTO variant
        profile = ("-fprofile-", *cl.PGO_FLAGS.split())
        want_c, want_cxx = ([f for f in w if not f.startswith(profile)] for w in (want_c, want_cxx))
    # the flags of the _lume build without LTO, with LTO_FLAGS once, right after the CPU flags
    # (an upstream aport may add its own warning flags after them); the LTO_FAT cores get fat
    # objects too, and nothing else
    at = len(DISTRO.split()) + len(flags.split())
    added = cl.lto_flags(v).split()
    assert added == [LTO_FLAGS] + ([cl.LTO_FAT_FLAGS] if v.upstream in cl.LTO_FAT else [])
    for key, want in (("CFLAGS", want_c), ("CXXFLAGS", want_cxx)):
        assert got[key].split() == want[:at] + added + want[at:], key
        assert sum(f.startswith("-flto") for f in got[key].split()) == 1, key
    # an aport that passes CFLAGS on the command line (blueMSX) has the LTO flag there too
    assert [a for a in got["ARGS"].split() if a not in added] == want_args


@pytest.mark.parametrize("v", LTO, ids=LTO_IDS)
def test_lto_variant_fails_without_lto_bytecode(tmp_path, v):
    run = _run_lto_build(tmp_path, cl.target_path(v), "aarch64", lto_objects=False)
    assert run.returncode != 0 and "no LTO bytecode" in run.stderr


@pytest.mark.parametrize("v", PLAIN + CYCLONE, ids=PLAIN_IDS + CYCLONE_IDS)
def test_lto_only_in_the_lto_variant(v):
    # the _lume build stays the one measured so far: no LTO flag of the generator in it
    text = cl.target_path(v).read_text()
    block = text.split("\n# --- Lume build", 1)[1]
    code = "\n".join(line.split("#", 1)[0] for line in block.splitlines())
    assert "-flto" not in code and "_lto" not in code


def test_load_cores_covers_the_lto_variants():
    # tests/cores/load_cores.sh loads every LTO variant in an armv7 or aarch64 container
    text = (REPO_ROOT / "tests/cores/load_cores.sh").read_text()
    listed = re.search(r'^LTO_CORES="([^"]*)"$', text, re.M).group(1).split()
    assert ["libretro-" + c for c in listed] == LTO_IDS
    assert re.search(r'^armv7\|aarch64\) CORES="\$CORES \$LTO_CORES" ;;$', text, re.M)


@pytest.mark.parametrize("v", LTO, ids=LTO_IDS)
def test_lto_variant_is_built_for_the_consoles_only(v):
    lists = [REPO_ROOT / "rootfs/packages.txt",
             *sorted((REPO_ROOT / "board").glob("*/hw-packages.txt"))]
    if v.package in cl.ADOPTED:
        # an adopted LTO build (doom-core 4.8: prboom) is the image's core: every architecture of
        # the upstream, like an adopted PGO build, and in the common list
        assert aport_arches(cl.target_path(v)) == aport_arches(cl.upstream_path(v.upstream))
        assert v.package in _lines(REPO_ROOT / "rootfs/packages.txt")
        return
    # under measurement: the consoles the upstream aport builds for; never the vm (x86_64) and
    # never the image
    assert aport_arches(cl.target_path(v)) == [
        a for a in ("armv7", "aarch64") if builds_for(cl.upstream_path(v.upstream), a)]
    assert not [p for p in lists if v.package in _lines(p)]


# --- package(): library and info file ---

def _package(tmp_path, v, carch, info_text=INFO, readelf=None):
    """Run package() of the generated APKBUILD with a stub upstream package() and an info
    folder in the test directory; returns the process and $pkgdir."""
    pkgdir, infodir = tmp_path / "pkg", tmp_path / "info"
    infodir.mkdir()
    core = re.search(r'^_lume_core="(\w+)"$', cl.target_path(v).read_text(), re.M).group(1)
    # the lines that the build replaces, as in libretro-core-info
    known = "".join(f'{key} = "of upstream"\n' for key, _ in cl.INFO_OVERRIDES.get(v.upstream, ())
                    if f"{key} = " not in info_text) if info_text is INFO or v in REC else ""
    (infodir / f"{core}_libretro.info").write_text(info_text + known)
    script = (
        'error() { echo "error: $*" >&2; }\n'
        f'pkgdir="{pkgdir}"\n'
        '. "$1"\n'
        f'_lume_infodir="{infodir}"\n'
        # the upstream package() only matters for the library it installs
        '_upstream_package() { mkdir -p "$pkgdir"/usr/lib/libretro; '
        f'echo "so {cl.PATCH_MARKERS.get(v.upstream, "")}" > "$pkgdir"/usr/lib/libretro/{core}_libretro.so; }}\n'
        'package\n'
    )
    run = subprocess.run(["sh", "-c", script, "sh", str(cl.target_path(v))],
                         env={"CARCH": carch, "PATH": f"{_bin(tmp_path, readelf)}:/usr/bin:/bin"},
                         capture_output=True, text=True)
    return run, pkgdir


def test_package_renames_the_library_and_writes_the_info(tmp_path):
    v = PLAIN[0]
    run, pkgdir = _package(tmp_path, v, "aarch64")
    assert run.returncode == 0, run.stderr
    ident = cl.lume_id(v)
    assert [p.name for p in (pkgdir / "usr/lib/libretro").iterdir()] == [f"{ident}_libretro.so"]
    lines = (pkgdir / "usr/share/libretro/info" / f"{ident}_libretro.info").read_text().splitlines()
    assert lines == ['display_name = "Nintendo - NES (FCEUmm) (Lume)"', 'corename = "FCEUmm (Lume)"',
                     'supported_extensions = "nes|fds"']      # nothing else of the info changes


def test_cyclone_info_names_the_variant(tmp_path):
    v = CYCLONE[0]
    run, pkgdir = _package(tmp_path, v, "x86_64")
    assert run.returncode == 0, run.stderr
    lines = (pkgdir / "usr/share/libretro/info" / f"{cl.lume_id(v)}_libretro.info").read_text().splitlines()
    assert 'corename = "FCEUmm (Lume, Cyclone)"' in lines


def test_info_without_corename_fails_the_package(tmp_path):
    run, _ = _package(tmp_path, PLAIN[0], "x86_64", info_text='display_name = "x"\n')
    assert run.returncode != 0 and "no corename" in run.stderr


def test_armv7_package_needs_neon(tmp_path):
    run, _ = _package(tmp_path, PLAIN[0], "armv7", readelf=f"echo '{NEON}'")
    assert run.returncode == 0, run.stderr
    (tmp_path / "b").mkdir()
    run, _ = _package(tmp_path / "b", PLAIN[0], "armv7", readelf="echo '  Tag_CPU_arch: v7'")
    assert run.returncode != 0 and "no NEON" in run.stderr


def test_cyclone_package_needs_the_assembly_cpu_cores(tmp_path):
    run, _ = _package(tmp_path, CYCLONE[0], "armv7",
                      readelf=f"echo '{NEON}'; echo '0: CycloneRun'; echo '1: DrZ80Run'")
    assert run.returncode == 0, run.stderr
    (tmp_path / "b").mkdir()
    run, _ = _package(tmp_path / "b", CYCLONE[0], "armv7", readelf=f"echo '{NEON}'")
    assert run.returncode != 0 and "CycloneRun is not in" in run.stderr


# --- lists, fixtures, pins ---

def test_arch_and_placement_in_the_lists():
    common = _lines(REPO_ROOT / "rootfs/packages.txt")
    ga36 = _lines(REPO_ROOT / "board/ga36/hw-packages.txt")
    r36s = _lines(REPO_ROOT / "board/r36s/hw-packages.txt")
    for v in PLAIN:
        # the arch of the upstream aport (all: x86_64 is the upstream build, not built)
        assert aport_arches(cl.target_path(v)) == aport_arches(cl.upstream_path(v.upstream))
        # only the adopted _lume builds are in the image, in place of the upstream build
        assert (v.package in common) is (v.package in cl.ADOPTED), v.package
        if v.package in cl.ADOPTED:
            assert (v.upstream in common) is (v.upstream in cl.UPSTREAM_ALSO_IN_IMAGE), v.upstream
    ga36_text = (REPO_ROOT / "board/ga36/hw-packages.txt").read_text()
    for v in CYCLONE:
        assert v.package not in common and v.package not in r36s
        if v.package in cl.SUSPENDED:
            # out of the image for a recorded reason, the line kept commented out
            assert v.package not in ga36 and f"#{v.package}" in ga36_text
        else:
            assert v.package in ga36
    for t in ("vm", "r36s", "ga36"):
        names = local_aports(get_target(t))
        assert all(v.package in names for v in PLAIN), t
        # the Cyclone builds only for the GA36, and not at all while suspended
        assert all((v.package in names) is (t == "ga36" and v.package not in cl.SUSPENDED)
                   for v in CYCLONE), t
        # the LTO variants for both consoles, never for the vm; an adopted one (the image's
        # core, doom-core 4.8) for every target
        assert all((v.package in names) is (t != "vm" or v.package in cl.ADOPTED)
                   for v in LTO), t
    # the upstream copies of the Alpine cores are not aports
    assert not [n for n in local_aports() if n.startswith("_")]


def test_corename_fixture_has_the_lume_names():
    names = _corenames()
    for v in cl.VARIANTS:
        base = names[cl.core_id(_upstream(v))]
        assert names[cl.lume_id(v)] == f"{base} ({v.label})", v.package


def test_the_four_alpine_cores_are_pinned_to_the_commit_the_image_has_today():
    pinned = {"libretro-fceumm": "449db5de6b56e9d44fc685e1b38399f0b233bd28",
              "libretro-nestopia": "5b56b6b98ed5f0d7871be4c957fc9d39a608a7c0",
              "libretro-gambatte": "cd1e180b1edf6e6853cf4d501adac0538076de34",
              "libretro-gpsp": "b0d5d27ae51c23f514974ddffa5760f1e1d05d9b"}
    for name, commit in pinned.items():
        text = (cl.APORTS / f"{name}-lume" / "APKBUILD").read_text()
        assert f'_commit="{commit}"' in text
        # the tarball, then the Lume patches of the core, if any (lume-link: gpsp)
        v = next(x for x in cl.VARIANTS if x.package == f"{name}-lume")
        assert [n for _, n in _sums(text)] == \
            [f"{name}-lume-{commit}.tar.gz", *cl.lume_patches(v)]
        assert not (cl.APORTS / name).exists()      # Alpine keeps providing the upstream build
