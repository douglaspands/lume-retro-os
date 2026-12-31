"""A match of two RetroArch whose sound clocks are not the same, as on two consoles (patch 0043).

  netplay_pace.py <folder of netplay_build.sh> [seconds of each match] [versions, comma separated]

The versions of netplay_build.sh are `before` (up to 0042) and `after`. The sound (paced_audio.c)
sets the pace of each side: 60.1 frames a second for one and 59.02 for the other, either way round,
both the same, and a host that stands still for a moment. The buttons never stop. What must hold with
0043 in the last 15 s: the faster side is not further ahead (the frames of a rollback stay few), with
almost no stall, and is slower by the difference of the clocks only; and the states compared are the
same. `before` is shown, not judged.
Ends with 1 when something is not as expected.
"""
import re
import sys
from pathlib import Path

import netplay

FAST, SLOW = 48080, 47216    # samples a second for a core of 60 fps at 48000: 60.1 and 59.02 fps
MATCHES = [("the member is faster", SLOW, FAST, 1, 0), ("the host is faster", FAST, SLOW, 1, 0),
           ("both the same", FAST, FAST, 1, 0), ("the member is faster, 20 ms", SLOW, FAST, 20, 0),
           ("the host stops for 150 ms", SLOW, FAST, 1, 0.15)]
TRIES = 4        # a match in which a busy PC stopped a side says nothing: once more
STATS = re.compile(r"Lume stats: (\d+) frames, (\d+) rollbacks replaying (\d+) frames in \d+ ms, stalled (\d+)"
                   r"[^\n]*?(?:ahead (-?[\d.]+), slowed ([\d.]+)%|us\.)")


def rows_of(text):
    """[frames, frames of each rollback, stalled, ahead, slowed] of each 5 s."""
    return [(int(f), round(int(n) / max(1, int(r)), 1), int(s), a or "-", p or "-") for f, r, n, s, a, p in STATS.findall(text)]


def silence_of(folder, version, number, side):
    """The milliseconds without sound of each second."""
    text = (folder / f"matchpace-{version}-{number}-{side}.txt").read_text(errors="replace")
    return [float(x) for x in re.findall(r"paced: ([\d.]+) ms of silence", text)]


def main(folder, seconds, versions):
    folder.joinpath("netplay.cfg").write_text(
        netplay.CONFIG.replace('audio_driver = "null"', 'audio_driver = "paced"\naudio_sync = "true"\naudio_out_rate = "48000"\n'
                               'audio_latency = "64"\naudio_rate_control = "true"\naudio_rate_control_delta = "0.005"')
        .replace('vrr_runloop_enable = "true"', 'vrr_runloop_enable = "false"')
        .replace('frames_min = "2"', 'frames_min = "0"').replace('frames_range = "2"', 'frames_range = "3"')
        + f'libretro_info_path = "{folder}"\n')
    folder.joinpath("state_core_libretro.info").write_text(netplay.INFO)
    folder.joinpath("home").mkdir(exist_ok=True)
    bad = 0
    for version in versions:
        for i, (label, host_hz, member_hz, delay, hiccup) in enumerate(MATCHES):
            for _ in range(TRIES):
                alive, sides = netplay.match(folder, f"pace-{version}-{i}", version, version, netplay.SMALL, delay, None, seconds,
                                             ({"RA_TEST_AUDIO_HZ": str(host_hz)}, {"RA_TEST_AUDIO_HZ": str(member_hz)}), hiccup)
                gaps = [ms for side in ("host", "member") for ms in silence_of(folder, version, i, side)[2:] if ms >= 30]
                if len(gaps) <= bool(hiccup):       # the one we made
                    break
                print(f"-- {version}: {label}: this PC stopped a side too (ms: {gaps}), again")
            print(f"== {version}: {label}")
            ok = alive and sides[1]["same"] >= seconds and not sides[1]["desync"]
            for side in ("host", "member"):
                text = (folder / f"matchpace-{version}-{i}-{side}.txt").read_text(errors="replace")
                rows = rows_of(text)
                silence = silence_of(folder, version, i, side)[2:]
                print(f"   {side:6} frames {[r[0] for r in rows]} deep {[r[1] for r in rows]} stalled {[r[2] for r in rows]}"
                      f" ahead {[r[3] for r in rows]} slowed {[r[4] for r in rows]} silence {sum(silence):.0f} ms")
                late = rows[-3:]
                ok = ok and len(late) > 1 and all(r[1] <= 6 for r in late) and sum(r[2] for r in late) <= 2 * len(late) \
                    and all(r[4] == "-" or float(r[4]) <= (0 if host_hz == member_hz else 2.5) for r in late)
            print("  ", "ok" if ok else "NOT", f"states the same {sides[1]['same']}, not {sides[1]['desync']}", flush=True)
            bad += version == "after" and not ok
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]).resolve(), int(sys.argv[2]) if len(sys.argv) > 2 else 40,
                  sys.argv[3].split(",") if len(sys.argv) > 3 else ["before", "after"]))
