"""Boot times of a console over several boots (change fast-boot, task 1.2; design D10).

    uv run python tests/device/boot_timing.py run --host <addr> --boots N --out <file>
    uv run python tests/device/boot_timing.py read --host <addr> --last N --out <file>
    uv run python tests/device/boot_timing.py compare <a> <b> [--build-a ID] [--build-b ID]

`run` reboots the console N times with the clean reboot `lume push` uses (never a hard reset,
never a suspend), waits for each new boot and reads the `== boot steps` section of its
boot/boot-<n>.log (docs/LOGS.md, "Tempos do boot"). The series stops at the first boot that does
not come back. `read` takes the last N boots of the console already on the card, with no reboot.

A boot with a flag is listed but left out of the statistics: a card check, a device tree switch,
a step with no mark (first frame included), an ERROR line of the init, a boot number that jumped
(`run` only) or a FAIL event of that boot (`--allow-fail <category>` accepts one category).

`compare` reads two saved files and, per step, gives the difference of the medians (b - a). The
variation is the larger of the two series' spreads (maximum - minimum); the difference counts
only when it is larger than that variation.

Only times, boot number, boot_id, build, console and flag names are stored: no log line, game
name or path ever leaves the parser.
"""
from __future__ import annotations

import argparse
import json
import re
import statistics
import sys
import time
from dataclasses import asdict, dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src"))

from lume_tool import push  # noqa: E402

STEPS = ("initramfs", "root", "roms", "services", "frontend", "first-frame")
FILE_VERSION = 1
MIN_BOOTS = 3               # fewer comparable boots on a side: no verdict
WANTED_BOOTS = 5            # design D10
SETTLE_S = 30.0             # after `boot OK completed`: late events of the boot, a quiet console
LOG_TIMEOUT = 60.0          # seconds for the boot log once the boot completed
LOGS_DIR = "/storage/logs"
RUN_DIR = "/run/lume/logs"
REBOOT = "(sleep 1; reboot) >/dev/null 2>&1 &"      # the reboot of `lume push`
IDENTITY = (f'n=; read -r n < {RUN_DIR}/boot-n; echo "${{n:--}}"; '
            "cat /proc/sys/kernel/random/boot_id")

# the parts of a boot log that are read: the header, the step section, the init's kernel lines
_EXTRACT = (
    '/^== kernel \\(dmesg\\)/{s="k";next} /^== services /{s="";next} '
    '/^== boot steps/{s="b";print;next} '
    '/^== (Lume Retro OS: boot|console:|boot_id:) /{print;next} '
    's=="b"{if($0=="")s="";else print;next} '
    's=="k" && /lume(-bootsel)?: /{print}'
)

CARD_CHECK_RE = re.compile(r"lume: (ROMS (?!clean:)[a-z]+: |ROMS partition created"
                           r"|ROMS boot region repaired|first boot: )")
DTB_SWITCH_RE = re.compile(r"\(before (kexec|reboot)\)|lume-bootsel: before kexec: "
                           r"|lume: (restarting the kernel with|rebooting into the boot image with)")
INIT_ERROR_RE = re.compile(r"lume: ERROR|lume-bootsel: (before kexec: )*ERROR")
BUILD_RE = re.compile(r"lume: slots: \S+ \(build ([^)\s]+)\)")


class SeriesError(RuntimeError):
    pass


@dataclass
class Sample:
    boot: int
    boot_id: str
    console: str
    build: str
    steps: dict            # step -> seconds from the kernel start, or None
    flags: list = field(default_factory=list)


# ---- reading a boot log ---------------------------------------------------------------------

def fetch_script(console: str, last: int, number: int | None = None,
                 logs: str = LOGS_DIR, run_dir: str = RUN_DIR) -> str:
    """Prints, per boot log of `console` (newest first, at most `last`; only `number` when
    given): `@@boot <n>`, the parts of the log that are read, `@@fails` and the categories of the
    FAIL events of that boot (never their text). Ends with `@@end`."""
    numbers = (str(number) if number is not None else
               f"$(ls {logs}/boot 2>/dev/null | sed -n 's/^boot-\\([0-9][0-9]*\\)\\.log$/\\1/p' "
               "| sort -rn)")
    events = " ".join(f"{logs}/{f}" for f in
                      ("events.3.log", "events.2.log", "events.1.log", "events.log"))
    return (
        f"k=0; for n in {numbers}; do f={logs}/boot/boot-$n.log; "
        f'grep -qx "== console: {console}" "$f" 2>/dev/null || continue; '
        'echo "@@boot $n"; '
        f"awk '{_EXTRACT}' \"$f\"; "
        "echo '@@fails'; "
        f"cat {events} {run_dir}/events.pending 2>/dev/null | "
        "awk -v n=\"$n\" '$2 == n && $4 == \"FAIL\" {print $3}' | sort -u; "
        f"k=$((k + 1)); [ $k -ge {last} ] && break; done; echo '@@end'"
    )


def parse_sample(number: int, lines: list[str], fails: list[str]) -> Sample:
    console = boot_id = header = ""
    build = "unknown"
    steps: dict = {}
    section = False
    flags: set = set()
    for line in lines:
        if line.startswith("== Lume Retro OS: boot "):
            header = line.split()[5]
        elif line.startswith("== console: "):
            console = line[len("== console: "):].strip()
        elif line.startswith("== boot_id: "):
            boot_id = line[len("== boot_id: "):].strip()
        elif line.startswith("== boot steps"):
            section = True
        else:
            name, _, value = line.partition(" ")
            if section and name in STEPS:
                steps[name] = float(value) if re.fullmatch(r"[0-9]+(\.[0-9]+)?", value) else None
                continue
            if (m := BUILD_RE.search(line)):
                build = m.group(1)
            if CARD_CHECK_RE.search(line):
                flags.add("card-check")
            if DTB_SWITCH_RE.search(line):
                flags.add("dtb-switch")
            if INIT_ERROR_RE.search(line):
                flags.add("init-error")
    if header and header != str(number):
        flags.add("log-number-mismatch")
    if not section:
        flags.add("no-boot-steps")
    else:
        flags.update(f"no-{s}" for s in STEPS if steps.get(s) is None)
    flags.update(f"fail:{c}" for c in fails if re.fullmatch(r"[a-z0-9_-]+", c))
    return Sample(number, boot_id, console, build, {s: steps.get(s) for s in STEPS},
                  sorted(flags))


def parse_fetch(text: str) -> list[Sample]:
    lines = text.splitlines()
    if "@@end" not in lines:
        raise SeriesError("the answer of the console was cut (no end mark)")
    samples: list[Sample] = []
    number, body, fails, in_fails = None, [], [], False
    for line in lines:
        if line.startswith("@@boot ") or line == "@@end":
            if number is not None:
                samples.append(parse_sample(number, body, fails))
            if line == "@@end":
                break
            number, body, fails, in_fails = int(line.split()[1]), [], [], False
        elif line == "@@fails":
            in_fails = True
        elif number is not None:
            (fails if in_fails else body).append(line)
    return samples


def read_boots(remote, console: str, last: int) -> list[Sample]:
    """The last `last` boots of `console` on the card, oldest first, each boot_id once."""
    seen: set = set()
    out = []
    for s in parse_fetch(remote.run(fetch_script(console, last))):
        if s.boot_id and s.boot_id in seen:
            continue
        seen.add(s.boot_id)
        out.append(s)
    return sorted(out, key=lambda s: s.boot)


# ---- the reboot series ----------------------------------------------------------------------

def identity(remote) -> tuple[int, str]:
    """(boot number, boot_id) of the running boot."""
    lines = remote.run(IDENTITY).split()
    if len(lines) < 2 or not lines[0].isdigit():
        raise SeriesError(f"the console has no boot number ({RUN_DIR}/boot-n)")
    return int(lines[0]), lines[1]


def wait_boot_log(remote, sleep, now) -> None:
    """bootlog leaves the path of the log in RAM once the file is whole on the card."""
    end = now() + LOG_TIMEOUT
    while True:
        if remote.run(f"cat /run/lume/bootlog 2>/dev/null || true").strip():
            return
        if now() >= end:
            raise SeriesError(f"no boot log {LOG_TIMEOUT:g}s after the boot completed")
        sleep(push.POLL_INTERVAL)


def reboot_once(remote, console: str, settle: float, sleep, now) -> Sample:
    """One clean reboot and the sample of the boot that follows."""
    old_n, old_id = identity(remote)
    build = push.read_boot_state(remote).build
    remote.run(REBOOT)
    push.verify_boot(remote, build, str(old_n), sleep, now, checks=[])
    found = push.identify_console(remote.run)
    if found != console:
        raise SeriesError(f"the console that came back is {found or 'unknown'}, not {console}")
    wait_boot_log(remote, sleep, now)
    sleep(settle)
    number, boot_id = identity(remote)
    if boot_id == old_id or number <= old_n:
        raise SeriesError(f"boot {number} is not a new boot after boot {old_n}")
    samples = parse_fetch(remote.run(fetch_script(console, 1, number)))
    if not samples:
        raise SeriesError(f"no boot-{number}.log of the {console} on the card")
    sample = samples[0]
    if sample.boot_id != boot_id:
        raise SeriesError(f"boot-{number}.log is of another boot (boot_id differs)")
    if number != old_n + 1:
        sample.flags.append("boot-number-jump")
    return sample


def run_series(remote, console: str, boots: int, settle: float = SETTLE_S, sleep=time.sleep,
               now=time.monotonic, out=print, save=lambda samples: None) -> tuple[list, str]:
    """(samples, error): `boots` reboots; the first that fails stops the series."""
    samples: list[Sample] = []
    for i in range(1, boots + 1):
        out(f"boot {i}/{boots}: rebooting the {console.upper()}")
        try:
            sample = reboot_once(remote, console, settle, sleep, now)
        except (SeriesError, push.PushError) as e:
            return samples, f"series stopped at reboot {i}/{boots}: {e}"
        samples.append(sample)
        save(samples)
        out("  " + sample_line(sample))
    return samples, ""


# ---- statistics -----------------------------------------------------------------------------

def excluded_by(sample: Sample, allow: set) -> list[str]:
    return [f for f in sample.flags if not (f.startswith("fail:") and f[5:] in allow)]


def values(samples: list[Sample]) -> dict[str, dict[str, list[float]]]:
    """step -> {"at": times from the kernel start, "took": since the step before it}."""
    out = {s: {"at": [], "took": []} for s in STEPS}
    for sample in samples:
        before = 0.0
        for step in STEPS:
            t = sample.steps.get(step)
            if t is not None:
                out[step]["at"].append(t)
                if before is not None:
                    out[step]["took"].append(t - before)
            before = t
    return out


def stats(v: list[float]) -> tuple[float, float, float] | None:
    return (statistics.median(v), min(v), max(v)) if v else None


def sample_line(s: Sample) -> str:
    times = " ".join(f"{k}={'-' if s.steps.get(k) is None else format(s.steps[k], '.2f')}"
                     for k in STEPS)
    return (f"boot {s.boot} build {s.build}: {times}"
            + (f"  [{', '.join(s.flags)}]" if s.flags else ""))


def report(console: str, samples: list[Sample], allow: set) -> str:
    out = []
    for build in dict.fromkeys(s.build for s in samples):
        group = [s for s in samples if s.build == build]
        used = [s for s in group if not excluded_by(s, allow)]
        out.append(f"\n== {console} build {build}: {len(used)} of {len(group)} boots comparable"
                   + (f" (boots {', '.join(str(s.boot) for s in used)})" if used else ""))
        for s in group:
            if (why := excluded_by(s, allow)):
                out.append(f"  left out: boot {s.boot}: {', '.join(why)}")
        if not used:
            continue
        if len(used) < WANTED_BOOTS:
            out.append(f"  note: fewer than {WANTED_BOOTS} comparable boots")
        out.append(f"  {'step (s)':<12} {'at: median':>11} {'min':>7} {'max':>7}"
                   f"   {'took: median':>13} {'min':>7} {'max':>7}")
        for step, v in values(used).items():
            at, took = stats(v["at"]), stats(v["took"])
            cells = "".join(f" {x:>{w}.2f}" for x, w in zip(at, (11, 7, 7)))
            cells += "  " + "".join(f" {x:>{w}.2f}" for x, w in zip(took, (13, 7, 7)))
            out.append(f"  {step:<12}{cells}")
    return "\n".join(out) if out else f"no boot of the {console}"


def verdict(a: list[float], b: list[float]) -> str:
    if len(a) < MIN_BOOTS or len(b) < MIN_BOOTS:
        return "too few boots"
    diff = statistics.median(b) - statistics.median(a)
    variation = max(max(a) - min(a), max(b) - min(b))
    if abs(diff) <= variation:
        word = "within variation"
    else:
        word = "faster" if diff < 0 else "slower"
    return f"{diff:+.2f} (variation {variation:.2f}) {word}"


def pick_build(data: dict, build: str | None, allow: set, name: str) -> tuple[str, list[Sample]]:
    samples = [Sample(**s) for s in data["samples"]]
    used = [s for s in samples if not excluded_by(s, allow)]
    builds = list(dict.fromkeys(s.build for s in used))
    if build is None:
        if len(builds) > 1:
            raise SeriesError(f"{name} holds several builds ({', '.join(builds)}): choose one "
                              "with --build-a / --build-b")
        build = builds[0] if builds else "none"
    group = [s for s in used if s.build == build]
    if not group:
        raise SeriesError(f"{name} has no comparable boot"
                          + (f" of build {build}" if build != "none" else ""))
    return build, group


def compare(a: dict, b: dict, allow: set, build_a: str | None = None,
            build_b: str | None = None) -> str:
    if a["console"] != b["console"]:
        raise SeriesError(f"different consoles: {a['console']} and {b['console']}")
    name_a, group_a = pick_build(a, build_a, allow, "the first file")
    name_b, group_b = pick_build(b, build_b, allow, "the second file")
    va, vb = values(group_a), values(group_b)
    out = [f"{a['console']}: a = build {name_a} ({len(group_a)} boots), "
           f"b = build {name_b} ({len(group_b)} boots)",
           "difference = median b - median a; variation = the larger max - min of the two",
           f"  {'step (s)':<12} {'at the step':<42} {'duration of the step'}"]
    for step in STEPS:
        out.append(f"  {step:<12} {verdict(va[step]['at'], vb[step]['at']):<42} "
                   f"{verdict(va[step]['took'], vb[step]['took'])}")
    return "\n".join(out)


# ---- files and command line -----------------------------------------------------------------

def save_file(path: Path, console: str, source: str, samples: list[Sample]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({"version": FILE_VERSION, "console": console, "source": source,
                                "samples": [asdict(s) for s in samples]}, indent=2) + "\n")


def load_file(path: Path) -> dict:
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError) as e:
        raise SeriesError(f"cannot read {path}: {e}") from None
    if not isinstance(data, dict) or data.get("version") != FILE_VERSION:
        raise SeriesError(f"{path} is not a file of boot_timing")
    return data


def positive(text: str) -> int:
    n = int(text)
    if n < 1:
        raise argparse.ArgumentTypeError("must be 1 or more")
    return n


def main(argv: list[str] | None = None, remote_factory=push.Remote) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="what", required=True)
    for name, count in (("run", "--boots"), ("read", "--last")):
        p = sub.add_parser(name)
        p.add_argument("--host", required=True, help="address of the console")
        p.add_argument(count, type=positive, required=True, dest="count", metavar="N")
        p.add_argument("--out", type=Path, required=True, help="file of the raw samples")
        p.add_argument("--console", choices=push.CONSOLES,
                       help="refuse or (read) filter by this console; default: the one at --host")
        if name == "run":
            p.add_argument("--settle", type=float, default=SETTLE_S,
                           help=f"seconds after each boot before reading it (default {SETTLE_S:g})")
    p = sub.add_parser("compare")
    p.add_argument("a", type=Path)
    p.add_argument("b", type=Path)
    p.add_argument("--build-a")
    p.add_argument("--build-b")
    for p in sub.choices.values():
        p.add_argument("--allow-fail", action="append", default=[], metavar="CATEGORY",
                       help="a FAIL event of this category does not leave the boot out")
    args = ap.parse_args(argv)
    allow = set(args.allow_fail)
    try:
        if args.what == "compare":
            print(compare(load_file(args.a), load_file(args.b), allow, args.build_a,
                          args.build_b))
            return 0
        remote = remote_factory(args.host)
        found = push.identify_console(remote.run)
        if found not in push.CONSOLES:
            raise SeriesError(f"the console at {args.host} did not say which one it is")
        error = ""
        if args.what == "read":
            # the card may hold boots of the other console: the one asked for is what counts
            console = args.console or found
            samples = read_boots(remote, console, args.count)
            save_file(args.out, console, "read", samples)
            if len(samples) < args.count:
                print(f"only {len(samples)} boots of the {console.upper()} on the card")
        else:
            console = found
            if refusal := push.console_refusal(found, args.console):
                raise SeriesError(f"{refusal}: nothing was rebooted")
            save_file(args.out, console, "run", [])
            samples, error = run_series(
                remote, console, args.count, args.settle,
                save=lambda s: save_file(args.out, console, "run", s))
        print(report(console, samples, allow))
        print(f"\nsamples: {args.out}")
        if error:
            print(f"error: {error}", file=sys.stderr)
        return 1 if error or not samples else 0
    except (SeriesError, push.PushError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
