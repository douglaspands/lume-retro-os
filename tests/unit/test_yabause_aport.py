"""saturn-emulator 2.1 (D3, D4, D11): the shape of the Yabause aport and of its test program.

What the core does is proved in the armv7 builder (tests/yabause); here, what would silently
bring back the interpreter, the old CHD reader or a single thread.
"""

import hashlib
import re
import subprocess
import sys
import tarfile

import pytest

from lume_tool import cores_lume as cl
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/libretro-yabause"
APKBUILD = (APORT / "APKBUILD").read_text()
COMMIT = "80f30ebb54f5799b5eab577cef4fffb94c9f5ece"
LIBCHDR = "0.3.0"
PATCHES = ["0001-lume-sh2-dynarec-arm.patch", "0002-lume-libchdr.patch",
           "0003-lume-video-threads.patch", "0004-lume-sound-thread.patch",
           "0005-lume-saved-states.patch", "0006-lume-50hz-discs.patch",
           "0007-lume-cd-audio.patch", "0008-lume-refuse-bad-disc.patch",
           "0009-lume-frame-skipping-by-default.patch", "0010-lume-buttons-by-position.patch",
           "0011-lume-draw-at-the-frame-change.patch", "0012-lume-fast-lines.patch",
           "0013-lume-skipped-frames-keep-the-vdp1.patch",
           "0014-lume-line-registers-of-the-new-field.patch",
           "0015-lume-copy-only-written-video-ram.patch",
           "0016-lume-pass-over-waiting-loops.patch",
           "0017-lume-late-pictures.patch", "0018-lume-layers-by-cells.patch",
           "0019-lume-free-blocks-after-a-reset.patch",
           "0020-lume-frame-skipping-after-a-fast-forward.patch",
           "0021-lume-mac-reads-ram-directly.patch",
           "0022-lume-wake-the-sound-every-second-line.patch",
           "0023-lume-cells-hidden-or-cut.patch",
           "0024-lume-zoomed-layers-by-cells.patch",
           "0025-lume-fast-lines-for-8-bit-framebuffers.patch",
           "0026-lume-little-lateness-is-kept.patch",
           "0027-lume-second-sh2-finds-its-blocks.patch",
           "0030-lume-less-work-for-each-slice.patch"]
TOOLS = REPO_ROOT / "tests/yabause"
PROFILE = "libretro-yabause-armv7.tar.xz"


def _added(patch):
    # some files of upstream have CRLF line ends
    return [line[1:].rstrip("\r\n") for line in (APORT / patch).read_bytes().decode("latin-1").split("\n")
            if line.startswith("+")]


def test_aport_is_pinned_and_only_for_the_32_bit_console():
    assert f'_commit="{COMMIT}"' in APKBUILD
    assert f'_libchdr_ver="{LIBCHDR}"' in APKBUILD
    assert "https://github.com/libretro/yabause/archive/$_commit.tar.gz" in APKBUILD
    assert "https://github.com/rtissera/libchdr/archive/refs/tags/v$_libchdr_ver.tar.gz" in APKBUILD
    assert aport_arches(APORT / "APKBUILD") == ["armv7"]
    assert "libretro-yabause" in local_aports(get_target("ga36"))
    assert "libretro-yabause" not in local_aports(get_target("r36s"))


def test_sources_are_pinned_by_their_checksum():
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    assert sorted(sums) == sorted([f"libretro-yabause-{COMMIT}.tar.gz",
                                   f"libchdr-{LIBCHDR}.tar.gz", *PATCHES, PROFILE])
    for name in [*PATCHES, PROFILE]:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name


def test_the_patches_are_applied_in_order():
    source = re.search(r'^source="([^"]*)"$', APKBUILD, re.M).group(1).split()
    assert [s for s in source if s.endswith(".patch")] == PATCHES
    assert sorted(p.name for p in APORT.iterdir()) == [*PATCHES, "APKBUILD", PROFILE]


MOVED = "a.c:9:1: warning: source locations for function 'Fine' have changed, the profile data may be out of date [-Wcoverage-mismatch]"
LOST = ("a.c:9:1: warning: the control flow of function 'Changed' does not match its profile data (counter 'arcs') [-Wcoverage-mismatch]",
        "a.c:9:1: warning: number of counters in profile data for function 'Changed' does not match its profile data (counter 'arcs', expected 10 and have 9) [-Wcoverage-mismatch]")


def _build(srcdir, says="", status=0):
    script = ('CFLAGS="-Os"; CXXFLAGS="-Os"; srcdir="$2"; SAYS="$3"; STATUS="$4"\n'
              'make() { printf "%s\\n" "$CFLAGS" "$CXXFLAGS" "$@" "$SAYS"; return "$STATUS"; }\nerror() { echo "$@" >&2; }\n. "$1"\nbuild\n')
    return subprocess.run(["sh", "-c", script, "sh", str(APORT / "APKBUILD"), str(srcdir), says, str(status)],
                          capture_output=True, text=True)


def test_build_asks_for_the_arm_recompiler_threads_and_the_cpu_of_the_console(tmp_path):
    (tmp_path / "pgo-profile-armv7").mkdir()
    (tmp_path / "pgo-profile-armv7/a.gcda").write_bytes(b"x")
    out = _build(tmp_path).stdout.splitlines()
    # exact floating point: with fast-math the profile changed pictures
    flags = ("-Os -marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard -ffp-contract=off "
             f"-fprofile-use={tmp_path}/pgo-profile-armv7 -fprofile-prefix-path={tmp_path}/yabause-{COMMIT} "
             + cl.PGO_FLAGS)
    assert out[:2] == [flags, flags]
    assert {"platform=unix-armv", "DYNAREC=3", "FASTMATH=0", "HAVE_THREADS=1", f"GIT_VERSION={COMMIT[:7]}"} <= set(out)


def test_build_stops_without_the_profile(tmp_path):
    (tmp_path / "pgo-profile-armv7").mkdir()
    out = _build(tmp_path)
    assert out.returncode != 0 and "no profile" in out.stderr and not out.stdout


def test_build_stops_with_a_profile_older_than_a_function(tmp_path):
    (tmp_path / "pgo-profile-armv7").mkdir()
    (tmp_path / "pgo-profile-armv7/a.gcda").write_bytes(b"x")
    # lines that only moved keep their profile
    assert _build(tmp_path, MOVED).returncode == 0
    for lost in LOST:
        out = _build(tmp_path, lost)
        assert out.returncode != 0 and "'Changed'" in out.stdout and "tests/yabause/train.sh" in out.stderr
    assert (TOOLS / "train.sh").is_file()
    # a failed make is still a failed build, with its output
    out = _build(tmp_path, "a.c:1: error: broken", 2)
    assert out.returncode != 0 and "broken" in out.stdout


def test_the_profile_is_the_packed_one_and_named_for_any_build_folder():
    assert cl.PGO_BY_HAND["libretro-yabause"] == ("armv7",)
    assert (APORT / PROFILE).read_bytes() == (cl.PGO_DIR / PROFILE).read_bytes()
    with tarfile.open(APORT / PROFILE) as tar:
        names = tar.getnames()
    assert names and all(n.startswith("pgo-profile-armv7/") and n.endswith(".gcda") for n in names)
    # the hot files of the core: the recompiler's helpers, both video chips and the sound
    for part in ("sh2_dynarec", "vidsoft", "scsp"):
        assert [n for n in names if part in n], part


def test_the_libchdr_of_the_aport_is_the_one_built():
    assert 'cp -r "$srcdir/libchdr-$_libchdr_ver" yabause/src/libchdr-lume' in APKBUILD
    assert "LIBCHDR_DIR ?= $(SOURCE_DIR)/libchdr-lume" in _added(PATCHES[1])


@pytest.mark.parametrize("patch,key,default", [
    (PATCHES[0], "yabause_sh2_core", "dynarec"),
    (PATCHES[2], "yabause_numthreads", "4"),
    (PATCHES[3], "yabause_sound_thread", "enabled"),
])
def test_recompiler_and_threads_are_on_by_default(patch, key, default):
    text = (APORT / patch).read_bytes().decode("latin-1")
    # the default follows the list of values, that ends in { NULL, NULL}
    option = text[text.index(f'"{key}",\n'):]
    found = re.search(r'\{ NULL, NULL\},\n[ +]\s*\},\n(?:-.*\n)?[ +]\s*"([^"]*)"\n', option)
    assert found and found.group(1) == default


def test_no_check_of_the_recompiler_left_from_the_tests():
    # an assert that fails would close the whole frontend
    assert not [x for p in PATCHES for x in _added(p) if "undef NDEBUG" in x]


def test_the_test_disc_is_the_same_for_the_same_seed(tmp_path):
    def make(name, *args):
        subprocess.run([sys.executable, str(TOOLS / "make_disc.py"), str(tmp_path / name), *args],
                       check=True)
        return (tmp_path / name).read_bytes()

    one = make("a.iso", "--seed", "3")
    assert one == make("b.iso", "--seed", "3") != make("c.iso", "--seed", "4")
    assert one.startswith(b"SEGA SEGASATURN ")
    # the disc whose pictures change now and then, for a core that would leave some out
    changes = make("d.iso", "--seed", "3", "--changes")
    assert changes == make("e.iso", "--seed", "3", "--changes") != make("f.iso", "--seed", "4", "--changes")
    assert changes != one
    # the disc of the loops that wait with a limit
    waits = make("g.iso", "--seed", "3", "--waits")
    assert waits == make("h.iso", "--seed", "3", "--waits") != make("i.iso", "--seed", "4", "--waits")
    assert waits not in (one, changes)


def test_frame_skipping_is_on_by_default():
    # D4: the GA36 keeps the speed of the game and drops only drawing
    lines = (APORT / PATCHES[8]).read_text().splitlines()
    assert '-      "disabled"' in lines and '+      "enabled"' in lines
    # the first option of the table is yabause_frameskip: the next one starts right after it
    at = lines.index('+      "enabled"')
    assert lines[at + 1:at + 4] == ["    },", "    {", '       "yabause_force_hle_bios",']


def test_the_sprite_list_is_drawn_only_when_the_frame_changes():
    # upstream drew it at every field: three times for a game of 20 pictures a second
    text = (APORT / PATCHES[10]).read_bytes().decode("latin-1").replace("\r", "")
    assert text.count("\n-      if (Vdp1Regs->PTMR == 2) Vdp1Draw();") == 2
    assert "\n+   if (Vdp1Regs->PTMR == 2 && change)\n+      Vdp1Draw();" in text
    # the state loaded starts the field again, without a second change of frame
    assert "\n-   VIDSoftVdp2DrawStart();\n+   VidsoftFieldStart();" in text


def test_the_buttons_are_by_position_as_on_the_r36s():
    # D6 and factory/saturn/es_input.cfg of the R36S
    new = (APORT / PATCHES[9]).read_text()
    for pad, button in {"Y": "A", "B": "B", "A": "C", "L": "X", "X": "Y", "R": "Z"}.items():
        assert re.search(rf'RETRO_DEVICE_ID_JOYPAD_{pad}, +"{button}" ', new), pad


def test_a_late_picture_is_not_waited_for_and_one_list_draws_at_a_time():
    added = "\n".join(_added(PATCHES[16]))
    assert "if (emulation_behind && !WorkersDone(vdp2_workers))\n      return;" in added
    # the functions of the VDP1 share their variables between the threads
    assert "   DRAW_ALONE();\n" in added and "   DRAW_ENDED();\n" in added
    # with the frame skipping off every field has its picture
    assert "      late = 0;\n      VIDSoftSetBehind(0);" in added


def test_the_fast_line_is_only_for_layers_without_zoom_or_mosaic():
    added = "\n".join(_added(PATCHES[17]))
    assert "if (info->coordincx == 1.0f && info->mosaicxmask == 1 && !bad_cycle)" in added


def test_a_layer_with_zoom_goes_by_cells_only_when_its_columns_are_exact():
    added = "\n".join(_added(PATCHES[23]))
    assert "step / 256.0f != info->coordincx" in added
    # what the cells cannot do is left to the drawing by points
    assert "      if (!bad_cycle)\n" in added and "         if (columns_zoom >= 0)\n" in added


def test_lines_of_8_bits_only_replace_and_the_other_calculations_stay_with_16_bits():
    added = "\n".join(_added(PATCHES[24]))
    assert "	if (vdp1pixelsize != 2) {\n		LINE_MODES(LINE_BYTE)\n		return 1;\n	}" in added
    assert "if (vdp1pixelsize == 2 && (cmd->CMDPMOD & 0x7) > 4 && !(cmd->CMDPMOD & 0x8000)) return 0;" in added
