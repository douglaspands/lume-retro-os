"""The N64 core's own patches: what can be proved without the emulator (emulator-code-tuning)."""
import re
import shutil
import subprocess
from pathlib import Path

import pytest

PATCHES = Path(__file__).resolve().parents[2] / "aports/_lume_patches/libretro-parallel-n64"

HARNESS = r"""
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
enum { TASK_DATA_PTR = 0xff0 };
struct hle_t { uint32_t dram[0x800000 / 4]; uint32_t dmem[0x1000 / 4]; };
static uint32_t *dram_u32(struct hle_t *h, uint32_t a) { return &h->dram[(a & 0x7fffff) / 4]; }
static uint32_t *dmem_u32(struct hle_t *h, uint32_t a) { return &h->dmem[a / 4]; }
%s
static struct hle_t h;
static uint32_t at;
static void list(uint32_t a) { at = a; }
static void cmd(uint32_t w0, uint32_t w1) { h.dram[at / 4] = w0; h.dram[at / 4 + 1] = w1; at += 8; }
static void start(uint32_t a) { memset(&h, 0, sizeof h); h.dmem[TASK_DATA_PTR / 4] = a; list(a); }
static void say(const char *what) { printf("%%s %%d\n", what, f3dex2_dlist_is_complete(&h)); }
int main(void)
{
    start(0x1000); cmd(0xe7000000, 0); cmd(0xdf000000, 0);
    say("whole");
    /* a call returns, a branch does not */
    start(0x1000); cmd(0xde000000, 0x2000); cmd(0xde010000, 0x3000);
    list(0x2000); cmd(0xdf000000, 0); list(0x3000); cmd(0xdf000000, 0);
    say("call_and_branch");
    /* the live tail: a branch to its own address */
    start(0x1000); cmd(0xe7000000, 0); cmd(0xde010000, 0x1008);
    say("live_tail");
    /* the same tail in a list that was called, its address by a segment */
    start(0x1000); cmd(0xdb060014, 0x80002000); cmd(0xde000000, 0x05000000); cmd(0xdf000000, 0);
    list(0x2000); cmd(0xe7000000, 0); cmd(0xde010000, 0x05000008);
    say("live_tail_by_segment");
    list(0x2008); cmd(0xdf000000, 0);
    say("extended_by_segment");
    start(0x1000); cmd(0xdd000000, 0x4000); cmd(0xdf000000, 0);
    say("other_microcode");
    /* a list that calls itself for ever ends the walk */
    start(0x1000); cmd(0xe7000000, 0); cmd(0xde000000, 0x1000);
    say("endless_calls");
    start(0x1000); cmd(0xe7000000, 0); cmd(0xde010000, 0x1000);
    say("endless_branch");
    /* no end at all: memory full of other commands */
    start(0x1000);
    say("no_end");
    return 0;
}
"""


def _added(patch: str) -> str:
    text = next(PATCHES.glob(patch)).read_text()
    return "\n".join(ln[1:] for ln in text.splitlines() if ln.startswith("+") and not ln.startswith("+++"))


@pytest.mark.skipif(not shutil.which("cc"), reason="no C compiler")
def test_only_a_whole_list_goes_to_the_renderer(tmp_path):
    """Patch 0013: a list the CPU still extends (the live tail) stays on the LLE RSP."""
    function = re.search(r"^static bool f3dex2_dlist_is_complete\(.*?^}$", _added("0013-*.patch"), re.S | re.M).group(0)
    (tmp_path / "t.c").write_text(HARNESS % function)
    subprocess.run(["cc", "-Wall", "-Werror", "-o", str(tmp_path / "t"),
                    str(tmp_path / "t.c")], check=True)
    out = subprocess.run([str(tmp_path / "t")], capture_output=True, text=True, check=True).stdout.split()
    assert dict(zip(out[::2], out[1::2])) == {
        "whole": "1", "call_and_branch": "1", "extended_by_segment": "1", "live_tail": "0", "live_tail_by_segment": "0",
        "other_microcode": "0", "endless_calls": "0", "endless_branch": "0", "no_end": "0"}


def test_a_task_half_way_stays_on_the_lle_rsp():
    """Patch 0013: the renderer takes a task only at its start, and never one that resumes a yield."""
    added = _added("0013-*.patch")
    assert re.search(r"if \(hle->hle_gfx && !resume && \(\*hle->sp_pc & 0xfff\) == 0\s+&& f3dex2_dlist_is_complete\(hle\)\)", added)


def test_the_scissor_is_put_back_after_the_change_of_size():
    """Patch 0014: ChangeSize sets the VI's area; the game's own scissor comes back after it."""
    text = next(PATCHES.glob("0014-*.patch")).read_text()
    for side in ("xh", "yh", "xl", "yl"):
        assert re.search(rf"^\+ +const int32_t clip_{side} += g_gdp\.__clip\.{side};$", text, re.M)
        assert re.search(rf"^\+ +g_gdp\.__clip\.{side} += clip_{side};$", text, re.M)
    assert "-   rdp.scissor_set      = false;" in text
