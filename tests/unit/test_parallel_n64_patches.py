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


LOADS = r"""
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define INLINE inline
#define SWAP32(x) __builtin_bswap32(x)
%s
static void load(const uint32_t *src, uint32_t *dst, uint32_t off, int dxt, int cnt)
{
    uint32_t v16 = 0;
    int32_t length = cnt;
    const uint32_t *from = (const uint32_t*)((const uint8_t*)src + off);
%s
}
/* word k has its halves swapped where the top bit of k steps is set */
static void plain(const uint32_t *src, uint32_t *dst, uint32_t dxt, int cnt)
{
    for (int k = 0; k < cnt; k++) {
        const int swap = (uint32_t)k * dxt >> 31;
        dst[2 * k] = SWAP32(src[2 * k + swap]);
        dst[2 * k + 1] = SWAP32(src[2 * k + !swap]);
    }
}
int main(void)
{
    static const uint32_t steps[] = { 0, 1u << 20, 0x100u << 20, 0x101u << 20, 0x7ffu << 20, 0x800u << 20, 0xfffu << 20, 0x7fffffffu };
    static uint32_t src[1100], a[1100], b[1100];
    int bad = 0;
    for (int i = 0; i < 1100; i++) src[i] = i * 0x9E3779B1u;
    for (int s = 0; s < 8; s++)
        for (int cnt = 0; cnt <= 512; cnt++) {
            memset(a, 0xA5, sizeof a); memset(b, 0xA5, sizeof b);
            load(src, a, 8, (int)steps[s], cnt);
            plain(src + 2, b, steps[s], cnt);
            bad += memcmp(a, b, sizeof a) != 0;
        }
    printf("%%d\n", bad);
    return 0;
}
"""


@pytest.mark.skipif(not shutil.which("cc"), reason="no C compiler")
def test_a_texture_load_swaps_the_words_of_every_other_line(tmp_path):
    """Patch 0019: the runs of words loaded together end where the line changes, whatever the step."""
    added = _added("0019-*.patch")
    words = re.search(r"^static INLINE void load_words\(.*?^}$", added, re.S | re.M).group(0)
    runs = re.search(r"^      while \(length > 0\)\n.*?^      }$", added, re.S | re.M).group(0)
    (tmp_path / "t.c").write_text(LOADS % (words, runs))
    subprocess.run(["cc", "-Wall", "-o", str(tmp_path / "t"), str(tmp_path / "t.c")], check=True)
    assert subprocess.run([str(tmp_path / "t")], capture_output=True, text=True, check=True).stdout == "0\n"


def test_the_crc_reads_its_words_without_the_fortified_memcpy():
    """Patch 0021: only the 8 byte reads of the CRC go round the C library's checks; nothing turns them off elsewhere."""
    added = _added("0021-*.patch")
    assert added.count("__builtin_memcpy(") == 1
    assert "__builtin_memcpy(&v, p, sizeof(v));" in added
    assert added.count("__crc32d(") == 4
    assert len(re.findall(r"__crc32d\(\w+, crc32_arm_load\(", added)) == 4
    for patch in PATCHES.glob("*.patch"):
        assert not re.search(r"^\+.*_FORTIFY_SOURCE", patch.read_text(), re.M), patch.name
