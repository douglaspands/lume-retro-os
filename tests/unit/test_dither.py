"""game-integrity-effects 2.3: the filter that joins the dithering, in the two Mega Drive cores. The
pictures are proved in C (tests/dither/run_tests.sh); here, what the patches must keep."""

import re
import shutil
import subprocess

import pytest

from lume_tool import cores_lume as cl

PATCHES = {
    "libretro-genesis-plus-gx": ("0005-lume-dither.patch", "libretro", "genesis_plus_gx_dither_blend"),
    "libretro-picodrive": ("0003-lume-dither.patch", "platform/libretro", "picodrive_dither_blend"),
}


def _patch(aport: str) -> str:
    return (cl.APORTS / aport / PATCHES[aport][0]).read_bytes().decode()


def _files(patch: str) -> dict[str, str]:
    """The part of the patch of each file, by its name."""
    parts = re.split(r"^diff --git a/\S+ b/(\S+)\n", patch, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


def _header(aport: str) -> str:
    part = _files(_patch(aport))[f"{PATCHES[aport][1]}/lume_dither.h"]
    count = int(re.search(r"^@@ -0,0 \+1,(\d+) @@$", part, re.M).group(1))
    body = part.split("@@\n", 1)[1].split("\n")[:count]
    assert all(line.startswith("+") for line in body)
    return "\n".join(line[1:] for line in body)


def test_the_two_cores_have_the_same_header():
    headers = {_header(a) for a in PATCHES}
    assert len(headers) == 1
    header = headers.pop()
    # the rule of the measurement (docs/tuning/screen-effects.md)
    assert re.search(r"^#define LUME_DITHER_RUN +7$", header, re.M)
    assert re.search(r"^#define LUME_DITHER_CLOSE +192$", header, re.M)


ARCADE = cl.LUME_PATCH_DIR / "libretro-fbalpha2012" / "0015-join-the-dots-that-the-tube-joined.patch"


def test_the_arcade_core_has_the_same_header():
    part = ARCADE.read_bytes().decode().split("+++ b/src/burner/libretro/lume_dither.h\n")[1].split("\n--- a/")[0]
    header = "\n".join(line[1:] for line in part.split("@@\n", 1)[1].split("\n"))
    assert header.rstrip("\n") == _header("libretro-genesis-plus-gx").rstrip("\n")


def test_the_arcade_core_joins_the_dots_of_what_0008_joined():
    text = ARCADE.read_bytes().decode()
    # the threads end before the core goes
    assert "+   lume_helpers_end();\n" in text
    # every picture that the core shows goes through the filter with the width and the pitch it comes with
    assert "+      lume_dither_show(lume_video_cb, environ_cb, data, width, height, pitch / 2, lume_alternate_board);\n" in text
    assert "+   video_cb      = lume_video;\n" in text
    assert text.count("+      lume_dither_option(environ_cb, LUME_DITHER_KEY);\n") == 2
    # the values of the other cores in three languages; the first one is the default: off only on the 32-bit ARM build
    assert text.count('"fbneo-dither-blend", ') == 3 and text.count('; " LUME_DITHER_VALUES };') == 3
    assert ('+#ifdef __arm__\n+#define LUME_DITHER_VALUES "disabled|enabled|half"\n+#else\n'
            '+#define LUME_DITHER_VALUES "enabled|half|disabled"\n+#endif\n') in text
    assert "Juntar o pontilhado" in text and "Unir el tramado" in text


CC = shutil.which("cc") or shutil.which("gcc")


@pytest.mark.skipif(not CC, reason="no C compiler")
@pytest.mark.parametrize("flag, factory", [("-D__arm__", "0"), ("-U__arm__", "1")], ids=["ga36", "r36s"])
def test_the_arcade_filter_of_each_console(tmp_path, flag, factory):
    """The factory value of each build, and then what the player saved: the core does what the frontend says."""
    added = [line[1:] for line in ARCADE.read_bytes().decode().splitlines() if line.startswith("+")]
    values = added[added.index("#ifdef __arm__"):]
    option = added[added.index("static void lume_dither_option(retro_environment_t environ_cb, const char *key)"):]
    (tmp_path / "t.c").write_text("""#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#define RETRO_ENVIRONMENT_GET_VARIABLE 15
struct retro_variable { const char *key, *value; };
typedef bool (*retro_environment_t)(unsigned cmd, void *data);
static bool lume_dither_on, lume_dither_full;
static const char *saved;
""" + "\n".join(values[:values.index("#endif") + 1] + option[:option.index("}") + 1]) + """
static bool environment(unsigned cmd, void *data)
{
   static char first[64];

   /* as RetroArch: the value of the card, or the first one of the list */
   snprintf(first, sizeof(first), "%.*s", (int)strcspn(LUME_DITHER_VALUES, "|"), LUME_DITHER_VALUES);
   ((struct retro_variable *)data)->value = saved ? saved : first;
   return cmd == RETRO_ENVIRONMENT_GET_VARIABLE;
}
int main(void)
{
   const char *cards[] = { NULL, "enabled", "half", "disabled" };

   for (int n = 0; n < 4; n++) {
      saved = cards[n];
      lume_dither_option(environment, "fbneo-dither-blend");
      printf("%d%d ", lume_dither_on, lume_dither_on && lume_dither_full);
   }
   return 0;
}
""")
    subprocess.run([CC, "-w", flag, "-o", tmp_path / "t", tmp_path / "t.c"], check=True)
    out = subprocess.run([tmp_path / "t"], capture_output=True, text=True, check=True).stdout.split()
    assert out == [factory * 2, "11", "10", "00"]


def test_no_factory_file_touches_the_choice_of_the_arcade_filter():
    """A line in the factory options, or in the list of those that win once, would go over what the player saved"""
    files = [p for p in (cl.APORTS / "lume-retroarch-cfg/files").rglob("*") if p.is_file()]
    assert files and not [p.name for p in files if b"fbneo-dither-blend" in p.read_bytes()]


@pytest.mark.parametrize("aport", PATCHES)
def test_every_build_carries_the_patch(aport):
    name = PATCHES[aport][0]
    builds = [v for v in cl.VARIANTS if v.upstream == aport]
    assert builds and all(name in cl.local_sources(v) for v in builds)
    assert f"\t{name}\n" in cl.upstream_path(aport).read_text()


@pytest.mark.parametrize("aport", PATCHES)
def test_on_by_default_with_text_in_three_languages(aport):
    _, folder, key = PATCHES[aport]
    files = _files(_patch(aport))
    english = files[f"{folder}/libretro_core_options.h"].replace("\r", "")
    others = files[f"{folder}/libretro_core_options_intl.h"].replace("\r", "")
    assert english.count(f'+      "{key}",') == 1 and others.count(f'+      "{key}",') == 2
    assert english.count('+      "enabled"\n') == 1 and others.count('+      "enabled"\n') == 2
    # 32X games pass 15.5 ms a frame with it on the GA36: there PicoDrive has it off, in every language
    off = '/\n+      "disabled"\n+#else\n+      "enabled"\n+#endif\n+   },\n'
    expected = (1, 2) if aport == "libretro-picodrive" else (0, 0)
    assert (english.count(off), others.count(off)) == expected == (english.count("+#ifdef __arm__"), others.count("+#ifdef __arm__"))
    assert "transparência da TV" in others and "transparencia de TV" in others


def test_picodrive_edits_keep_the_profile():
    # GCC finds the profile of a static function by its line and drops the one of a function whose
    # flow changed: libretro.c gets one line for each line it loses, and retro_run keeps its flow
    part = _files(_patch("libretro-picodrive"))["platform/libretro/libretro.c"]
    hunks = re.findall(r"^@@ -(\d+),(\d+) \+(\d+),(\d+) @@", part, re.M)
    assert hunks and all(old == new and a == b for old, a, new, b in hunks)
    added = [line[1:].strip() for line in part.split("\n") if re.match(r"\+(?!\+\+)", line)]
    # the end of the threads is one call more in retro_deinit(), which runs once: only that function changes
    assert "+   lume_helpers_end(); size_t i;" in part
    assert len(added) == 5 and not any(re.match(r"(if|for|while|switch)\b", line) for line in added)
    # one call for one call: a call more is one more arc in the flow
    assert "-   video_cb((short *)buff, vout_width, vout_height, vout_width * 2);\n" in part
    assert "__attribute__((noinline))\nstatic void lume_dither_show(" in _header("libretro-picodrive")
