"""PC check of the picodrive TMSS boot ROM patch (aports/_lume_patches/libretro-picodrive).

usage: tmss_check.py <runner> <picodrive patched .so> <picodrive upstream .so>
                     <genesis_plus_gx .so> <sysdir with bios_MD.bin> <rom> [<rom> ...]

Per ROM (printed by position, never by name):
  off      option disabled: the patched core plays 1800 frames with the same pictures and
           sound as the upstream core (hash of every frame and sample, from a loaded state)
  screen   option enabled: frames 60 and 120 (the license screen) are the same pictures as
           Genesis Plus GX with its boot ROM, and the boot ROM hands over to the cartridge
  replay   option enabled: a state saved during the boot ROM, loaded twice, replays up to
           30 frames after the hand-over with the same pictures (netplay rollback)
Exit status 0 only if every check passes.
"""
import re
import subprocess
import sys


def run(runner, core, rom, frames, sysdir, *args):
    p = subprocess.run([runner, core, rom, str(frames), sysdir, *args],
                       capture_output=True, text=True)
    if p.returncode != 0:
        raise RuntimeError(f"runner failed ({p.returncode}): {p.stderr.strip()[-300:]}")
    return p.stdout, p.stderr


def det_hashes(err):
    m = re.search(r"determinism av ([0-9a-f]+) ([0-9a-f]+) state (\S+)", err)
    if not m:
        raise RuntimeError("no determinism line")
    return m.group(1), m.group(2), m.group(3)


def frame_shapes(out):
    # the shape hash: the two cores scale the console's colour levels differently
    return {int(n): h for n, h in
            re.findall(r"^FRAMEHASH (\d+) [0-9a-f]+ \S+ shape ([0-9a-f]+)", out, re.M)}


def main():
    runner, patched, upstream, gx, sysdir, *roms = sys.argv[1:]
    failed = 0
    for pos, rom in enumerate(roms, 1):
        checks = {}
        # off: the patch changes nothing while the option is disabled
        _, e_up = run(runner, upstream, rom, 1800, sysdir, "-q", "-d", "0:1800", "-L")
        _, e_pa = run(runner, patched, rom, 1800, sysdir, "-q", "-d", "0:1800", "-L")
        checks["off"] = det_hashes(e_up)[0] == det_hashes(e_pa)[0]
        # screen: the same license screen as Genesis Plus GX, then the cartridge
        o_pa, e_pa = run(runner, patched, rom, 600, sysdir, "-i", "none", "-x", "60", "-x", "120",
                         "-o", "picodrive_bios=enabled")
        o_gx, _ = run(runner, gx, rom, 600, sysdir, "-q", "-i", "none", "-x", "60", "-x", "120",
                      "-o", "genesis_plus_gx_bios=enabled")
        h_pa, h_gx = frame_shapes(o_pa), frame_shapes(o_gx)
        # the core log lines start with "<frame>:<line>:"
        tmss = re.findall(r"(\d+):\d+: tmss: (boot ROM|cartridge) mapped", e_pa)
        checks["screen"] = (h_pa.get(60) == h_gx.get(60) and h_pa.get(120) == h_gx.get(120)
                            and bool(tmss) and tmss[0][1] == "boot ROM"
                            and tmss[-1][1] == "cartridge")
        # replay: a state during the boot ROM, replayed up to 30 frames after the hand-over.
        # Pictures only: picodrive's sound is not replay exact, and its end state can differ
        # in a few bytes from the first frames of some games on, with the upstream core too
        # (docs/tuning/picodrive-ab.md)
        handover = int(tmss[-1][0]) if tmss else 300
        _, e_pa = run(runner, patched, rom, handover + 60, sysdir, "-q", "-i", "none",
                      "-d", f"30:{handover}", "-L", "-H", "video", "-o", "picodrive_bios=enabled")
        h1, h2, _ = det_hashes(e_pa)
        checks["replay"] = h1 == h2
        ok = all(checks.values())
        failed += not ok
        print(f"rom #{pos}: " + " ".join(f"{k}={'PASS' if v else 'FAIL'}" for k, v in checks.items()))
    print("RESULT", "PASS" if not failed else f"FAIL ({failed} of {len(roms)})")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
