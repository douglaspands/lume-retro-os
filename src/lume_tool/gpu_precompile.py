"""Shader pre-compilation on the console (lume-gpu task 4.13, design D14): `lume gpu precompile`.

In the spirit of the Steam Deck's shader pre-caching: the shader corpus the user captured on
the device (task 4.2: GLES `.shader_test` files; task 4.11: Fossilize databases of the R36S's
Vulkan pipelines) is replayed on the console's real driver, so Mesa's persistent shader cache
on the card (task 4.12, `MESA_SHADER_CACHE_DIR=/storage/.cache/mesa`) already holds the
compiled shaders when a game asks for them.

Pieces, all out of the image until the bench shows a gain:
- GLES: `gles-shader-replay` (aports/gles-shader-replay, test package, armv7 and aarch64),
  unpacked on the card by `lume gpu precompile install` under `DEVICE_DIR/<arch>/root`. It
  compiles and links each file in an OpenGL ES context; panfrost compiles the default variant
  at link time, lima only with `LIMA_DEBUG=precompile` (lima_program.c), set by the job.
- Vulkan (R36S): `fossilize-replay` of the Fossilize test package, already unpacked by
  `lume gpu corpus layer-install` (gpu_corpus.LAYER_DIR). The databases go with their
  `apiVersion` capped at PanVK's (gpu_foz.cap_api_version, as in the shader-db replay of 4.11).
  The replayer creates its device with the features the game recorded, so the pipeline keys
  should match the game's (to be proven on the device: the cache must not grow when the game
  opens after a pre-compilation).

The trigger lives on the PC for now (`lume gpu precompile run`, over SSH): a system-menu entry
would put the replayer and a new screen in the image before the bench shows a gain. It writes
the selected corpus and a generated job script on the card and starts the job detached; the
PC only polls. Never at boot: nothing on the console starts the job by itself. Two modes:
- `demand` (the user asked, e.g. after a new Mesa or a new core and its new capture): runs
  unless a game is open or a job already runs;
- `idle` (the console idle and charging, the condition a future service on the console would
  check): also needs the battery charging or full, the console up for `IDLE_MIN_UPTIME_S`
  (well away from the boot) and a stale stamp: the Mesa on the console or the selected corpus
  changed since the last complete run (`DEVICE_DIR/stamp-<board>`). Mesa itself keys every
  entry with the driver's build id, so a new Mesa needs a new run; a new core changes nothing
  in Mesa's keys, only its shaders, which arrive with its new capture (a new corpus hash).

The job (busybox sh, `job_script`) runs the corpus in small steps (`GLES_BATCH` files or
`PIPELINE_BATCH` pipelines of one database: `--graphics-pipeline-range` / `--compute-pipeline-
range`, end excluded, fossilize_replay.cpp), at low priority (nice). Between two steps it:
- stops when `STATE_DIR/cancel` exists (state `cancelled`): the cancel waits for the step in
  flight, never kills a replayer in the middle of a cache write;
- stops when a game starts (`scenario game` in the power service's state, state `interrupted`):
  the game gets the GPU;
- writes the progress, `STATE_DIR/status` (key=value lines: state, done, total, errors,
  started, updated; written atomically).
A run again replays everything; what is already in the cache is a hit, so it is fast. Nothing
is written on the card but the corpus copy, the job, the stamp and Mesa's own cache.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import re
import shlex
import sys
import tarfile
import time
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool import gpu_corpus

DEVICE_DIR = "/storage/.lume-gpu/precompile"
STATE_DIR = "/run/lume/gpu-precompile"
REPLAY_PACKAGE = "gles-shader-replay"
REPLAY_BIN = "usr/bin/gles-shader-replay"
FOSSILIZE_BIN = f"{gpu_corpus.LAYER_DIR}/root/usr/bin/fossilize-replay"
# A game is open while the power service's scenario is `game` (lume-run tells it at every game,
# RetroArch, PPSSPP and ports alike). Not `pidof lume-run`: lume-run is the session supervisor,
# the launcher's parent, and runs all the time (seen on the R36S, 2026-12-14: no job ever started)
# Its state is power/state (the channel contract since lume-integration 3.2); an image from before
# has only power.state (on a newer one, a link to the same file)
POWER_STATE = "/run/lume/power/state"
POWER_STATE_OLD = "/run/lume/power.state"
GLES_BATCH = 16                     # .shader_test files per replayer process
PIPELINE_BATCH = 16                 # pipelines of one database per fossilize-replay process
IDLE_MIN_UPTIME_S = 600             # the idle mode keeps well away from the boot (P-58)
DEFAULT_NICE = 10
POLL_S = 2.0
CHARGING = ("Charging", "Full")
STATES = ("running", "done", "cancelled", "interrupted", "failed")
# exit codes of the job (also in the status file as the state)
EXIT = {"done": 0, "failed": 1, "cancelled": 3, "interrupted": 4}

SESSION_FILE = "aports/lume-core/files/usr/libexec/lume/session"
STORAGE = "/storage"

_HASH_RE = re.compile(r"^[0-9a-f]{64}$")


class PrecompileError(RuntimeError):
    """A pre-compilation that cannot start, or an answer of the console that makes no sense."""


@dataclass(frozen=True)
class Board:
    name: str
    arch: str
    vulkan: bool
    env: tuple[tuple[str, str], ...]     # driver variables of the job (beyond the cache ones)
    threads: int                         # fossilize-replay worker threads


BOARDS = {
    # lima compiles a shader at link time only with its precompile option (lima_program.c)
    "ga36": Board("ga36", "armv7", False, (("LIMA_DEBUG", "precompile"),), 1),
    # panfrost always compiles the default variant at link (st_program.c, pan_shader.c); PanVK
    # starts on the Mali-G31 (v7) only when asked, as for PPSSPP (ppsspp-run)
    "r36s": Board("r36s", "aarch64", True, (("PAN_I_WANT_A_BROKEN_VULKAN_DRIVER", "1"),), 4),
}


# ---------------------------------------------------------------------------------------------
# The Mesa cache environment: the one of lume-session, read from it (never a second copy)


_EXPORT_RE = re.compile(r'^export (MESA_[A-Z_]+)=("?)([^"\s]*)\2\s*$')


def session_cache_env(text: str | None = None, storage: str = STORAGE) -> list[tuple[str, str]]:
    """The `export MESA_*=...` lines of lume-session, `$STORAGE` resolved: the job replays
    with exactly the cache the games use."""
    if text is None:
        from lume_tool.paths import REPO_ROOT

        text = (REPO_ROOT / SESSION_FILE).read_text()
    env = []
    for line in text.splitlines():
        m = _EXPORT_RE.match(line.strip())
        if m:
            env.append((m.group(1), m.group(3).replace("$STORAGE", storage)))
    if not any(k == "MESA_SHADER_CACHE_DIR" for k, _ in env):
        raise PrecompileError(f"{SESSION_FILE}: no MESA_SHADER_CACHE_DIR export")
    return env


# ---------------------------------------------------------------------------------------------
# The plan: what to replay, in steps


@dataclass(frozen=True)
class Step:
    kind: str                 # "gles" or "vulkan"
    weight: int               # shaders or pipelines (the progress unit)
    hashes: tuple[str, ...]   # gles: the files of the batch; vulkan: the one database
    graphics: tuple[int, int] = (0, 0)   # vulkan: [start, end) of each pipeline kind
    compute: tuple[int, int] = (0, 0)


@dataclass
class Plan:
    board: str
    steps: list[Step] = field(default_factory=list)

    @property
    def total(self) -> int:
        return sum(s.weight for s in self.steps)

    @property
    def gles(self) -> list[str]:
        return sorted({h for s in self.steps if s.kind == "gles" for h in s.hashes})

    @property
    def databases(self) -> list[str]:
        return sorted({s.hashes[0] for s in self.steps if s.kind == "vulkan"})

    def digest(self) -> str:
        """The identity of the selected corpus (the `corpus` of the stamp)."""
        h = hashlib.sha256(self.board.encode())
        for s in self.steps:
            h.update(f"\n{s.kind} {s.graphics} {s.compute} {' '.join(s.hashes)}".encode())
        return h.hexdigest()


def _matches(uses: list[dict], origin: str | None, cls: str | None, core: str | None) -> bool:
    return any((origin is None or u["origin"] == origin) and (cls is None or u["class"] == cls)
               and (core is None or u.get("core") == core) for u in uses)


def _ranges(count: int, batch: int) -> list[tuple[int, int]]:
    return [(i, min(i + batch, count)) for i in range(0, count, batch)]


def make_plan(manifest: gpu_corpus.Manifest, board: str, *, origin: str | None = None,
              cls: str | None = None, core: str | None = None, gles_batch: int = GLES_BATCH,
              pipeline_batch: int = PIPELINE_BATCH) -> Plan:
    """The steps for `board`: every GLES shader of the selection (both consoles; a version the
    driver does not give is skipped by the replayer), then, on a Vulkan board, every Fossilize
    database in chunks of pipelines (graphics first, then compute)."""
    if board not in BOARDS:
        raise PrecompileError(f"unknown console {board!r} (one of {', '.join(sorted(BOARDS))})")
    if gles_batch < 1 or pipeline_batch < 1:
        raise PrecompileError("batches hold at least one shader or pipeline")
    plan = Plan(board)
    gles = sorted(h for h, s in manifest.shaders.items()
                  if s.api == "gles" and _matches(s.uses, origin, cls, core))
    for i in range(0, len(gles), gles_batch):
        chunk = tuple(gles[i:i + gles_batch])
        plan.steps.append(Step("gles", len(chunk), chunk))
    if BOARDS[board].vulkan:
        for h in sorted(manifest.foz):
            f = manifest.foz[h]
            if not _matches(f.uses, origin, cls, core):
                continue
            for r in _ranges(f.graphics, pipeline_batch):
                plan.steps.append(Step("vulkan", r[1] - r[0], (h,), graphics=r))
            for r in _ranges(f.compute, pipeline_batch):
                plan.steps.append(Step("vulkan", r[1] - r[0], (h,), compute=r))
    return plan


# ---------------------------------------------------------------------------------------------
# The job script (busybox sh on the console)


def corpus_dir(board: str, base: str = DEVICE_DIR) -> str:
    return f"{base}/corpus-{board}"


def stamp_text(mesa: str, plan: Plan) -> str:
    return f"mesa={mesa}\ncorpus={plan.digest()}\n"


def _step_line(step: Step, corpus: str, threads: int) -> str:
    q = shlex.quote
    if step.kind == "gles":
        files = " ".join(q(f"{corpus}/gles/{h}.shader_test") for h in step.hashes)
        return f'step {step.weight} "$G" {files}'
    (h,) = step.hashes
    return (f'step {step.weight} "$F" --num-threads {int(threads)}'
            f" --graphics-pipeline-range {step.graphics[0]} {step.graphics[1]}"
            f" --compute-pipeline-range {step.compute[0]} {step.compute[1]}"
            f" {q(f'{corpus}/vulkan/{h}.foz')}")


# -q: a match in either file is a game, a missing one is no error (-s)
GAME_CHECK = f"grep -qxs 'scenario game' {POWER_STATE} {POWER_STATE_OLD}"


def job_script(plan: Plan, mesa: str, *, base: str = DEVICE_DIR, state: str = STATE_DIR,
               nice: int = DEFAULT_NICE, threads: int | None = None,
               cache_env: list[tuple[str, str]] | None = None,
               fossilize: str = FOSSILIZE_BIN, game_check: str = GAME_CHECK) -> str:
    """The job: runs the plan step by step, with progress, cancel and the game check between
    steps; the stamp only after a complete run. (`fossilize` and `game_check` change only for
    the tests, which run the script on the PC with fake replayers.)"""
    if not plan.steps:
        raise PrecompileError("nothing to pre-compile: the selection of the corpus is empty")
    if not -20 <= nice <= 19:
        raise PrecompileError("nice is -20 to 19")
    b = BOARDS[plan.board]
    q = shlex.quote
    env = (cache_env if cache_env is not None else session_cache_env()) + list(b.env)
    corpus = corpus_dir(plan.board, base)
    stamp = f"{base}/stamp-{plan.board}"
    lines = [
        "#!/bin/sh",
        "# Shader pre-compilation job of lume-gpu (D14, task 4.13), written by",
        "# lume_tool.gpu_precompile; test only. Progress in $S/status, cancel by creating",
        "# $S/cancel (checked between steps), stops by itself when a game starts.",
        f"S={q(state)}",
        f"TOTAL={plan.total}",
        f"NICE={int(nice)}",
        f"G={q(f'{base}/{b.arch}/root/{REPLAY_BIN}')}",
        f"F={q(fossilize)}",
        *(f"export {k}={q(v)}" for k, v in env),
        'mkdir -p "$S"',
        'exec 2>>"$S/log"',
        'echo $$ > "$S/pid"',
        'rm -f "$S/cancel"',
        "done=0",
        "errors=0",
        "started=$(date +%s)",
        "status() {",
        "\tprintf 'state=%s\\ndone=%s\\ntotal=%s\\nerrors=%s\\nstarted=%s\\nupdated=%s\\n' \\",
        '\t\t"$1" "$done" "$TOTAL" "$errors" "$started" "$(date +%s)" > "$S/status.tmp"',
        '\tmv -f "$S/status.tmp" "$S/status"',
        "}",
        "finish() {",
        '\tstatus "$1"',
        '\techo "precompile: $1 ($done of $TOTAL, $errors failed steps)" >> "$S/log"',
        '\trm -f "$S/pid" "$S/cancel"',
        '\texit "$2"',
        "}",
        "step() {",
        "\tw=$1",
        "\tshift",
        f'\t[ -e "$S/cancel" ] && finish cancelled {EXIT["cancelled"]}',
        f'\t{game_check} && finish interrupted {EXIT["interrupted"]}',
        '\tnice -n "$NICE" "$@" >> "$S/log" 2>&1 || errors=$((errors + 1))',
        "\tdone=$((done + w))",
        "\tstatus running",
        "}",
        f"trap 'finish failed {EXIT['failed']}' HUP INT TERM",
        'mkdir -p "$MESA_SHADER_CACHE_DIR"',
        f'[ -x "$G" ] || finish failed {EXIT["failed"]}',
        *([f'[ -x "$F" ] || finish failed {EXIT["failed"]}'] if plan.databases else []),
        "status running",
        *(_step_line(s, corpus, threads or b.threads) for s in plan.steps),
        f"printf '%s' {q(stamp_text(mesa, plan))} > {q(stamp + '.tmp')}",
        f"mv -f {q(stamp + '.tmp')} {q(stamp)}",
        "sync",
        f"finish done {EXIT['done']}",
        "",
    ]
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# What the console says: facts before a start, status while it runs


@dataclass
class Facts:
    board: str
    uptime_s: int
    game: bool              # a game is open
    running: bool           # a job is alive
    battery: str            # power_supply status of the battery ("" without one)
    mesa: str               # the Mesa package version on the console
    stamp: dict[str, str]   # the last complete run (empty: never)
    replayer: bool          # gles-shader-replay on the card
    fossilize: bool         # fossilize-replay on the card


def facts_command(board_hint: str | None = None, base: str = DEVICE_DIR,
                  state: str = STATE_DIR) -> str:
    """One SSH round trip: key=value lines (stamp lines prefixed `stamp.`)."""
    q = shlex.quote
    arches = sorted({b.arch for b in BOARDS.values()})
    return "; ".join([
        "b=$(cat /etc/lume/board 2>/dev/null)",
        'echo "board=$b"',
        'echo "uptime=$(cut -d. -f1 /proc/uptime)"',
        f'{GAME_CHECK} && echo game=1 || echo game=0',
        f'p=$(cat {q(state + "/pid")} 2>/dev/null); '
        '[ -n "$p" ] && kill -0 "$p" 2>/dev/null && echo running=1 || echo running=0',
        'for d in /sys/class/power_supply/*; do [ "$(cat $d/type 2>/dev/null)" = Battery ] '
        '&& echo "battery=$(cat $d/status 2>/dev/null)"; done',
        "m=$(awk '/^P:/{p=substr($0,3)} /^V:/{if(p==\"mesa\")print substr($0,3)}' "
        "/lib/apk/db/installed 2>/dev/null)",
        'echo "mesa=$m"',
        f'sed "s/^/stamp./" {q(base)}/stamp-"$b" 2>/dev/null',
        *(f'test -x {q(f"{base}/{a}/root/{REPLAY_BIN}")} && echo replayer.{a}=1' for a in arches),
        f"test -x {q(FOSSILIZE_BIN)} && echo fossilize=1",
        "true",
    ])


def parse_facts(text: str) -> Facts:
    kv: dict[str, str] = {}
    stamp: dict[str, str] = {}
    for line in text.splitlines():
        k, sep, v = line.partition("=")
        if not sep:
            continue
        if k.startswith("stamp."):
            stamp[k[len("stamp."):]] = v.strip()
        else:
            kv[k] = v.strip()
    board = kv.get("board", "")
    if board not in BOARDS:
        raise PrecompileError(f"the console says it is {board or 'unknown'!r}, not one of "
                              f"{', '.join(sorted(BOARDS))}")
    up = kv.get("uptime", "")
    return Facts(board=board, uptime_s=int(up) if up.isdigit() else 0,
                 game=kv.get("game") == "1", running=kv.get("running") == "1",
                 battery=kv.get("battery", ""), mesa=kv.get("mesa", ""), stamp=stamp,
                 replayer=kv.get(f"replayer.{BOARDS[board].arch}") == "1",
                 fossilize=kv.get("fossilize") == "1")


def decide(facts: Facts, plan: Plan, mode: str = "demand") -> str | None:
    """None when the job may start now; else why not (one sentence)."""
    if mode not in ("demand", "idle"):
        raise PrecompileError(f"unknown mode {mode!r}")
    if facts.board != plan.board:
        return f"the plan is for {plan.board}, the console is {facts.board}"
    if facts.running:
        return "a pre-compilation is already running (status, or cancel it)"
    if facts.game:
        return "a game is open: close it first (the game gets the GPU)"
    if not facts.replayer and plan.gles:
        return f"{REPLAY_PACKAGE} is not on the card: `lume gpu precompile install`"
    if not facts.fossilize and plan.databases:
        return "fossilize-replay is not on the card: `lume gpu corpus layer-install`"
    if mode == "idle":
        if facts.battery not in CHARGING:
            return f"not charging (battery {facts.battery or 'unknown'})"
        if facts.uptime_s < IDLE_MIN_UPTIME_S:
            return f"up for {facts.uptime_s} s only (idle runs wait {IDLE_MIN_UPTIME_S} s)"
        if facts.stamp.get("mesa") == facts.mesa and facts.stamp.get("corpus") == plan.digest():
            return "nothing changed since the last run (same Mesa, same corpus)"
    return None


@dataclass
class Status:
    state: str              # one of STATES, or "none" (never ran this boot), "lost" (died)
    done: int = 0
    total: int = 0
    errors: int = 0
    started: int = 0
    updated: int = 0

    @property
    def percent(self) -> int:
        return 100 * self.done // self.total if self.total else 0

    def line(self) -> str:
        if self.state == "none":
            return "precompile: no run since the boot"
        return (f"precompile: {self.state}, {self.percent}% ({self.done}/{self.total}), "
                f"{self.errors} failed steps")


def status_command(state: str = STATE_DIR) -> str:
    q = shlex.quote
    return (f"cat {q(state + '/status')} 2>/dev/null; p=$(cat {q(state + '/pid')} 2>/dev/null); "
            '[ -n "$p" ] && kill -0 "$p" 2>/dev/null && echo alive=1; true')


def parse_status(text: str) -> Status:
    kv = dict(ln.split("=", 1) for ln in text.splitlines() if "=" in ln)
    state = kv.get("state", "none").strip()
    if state not in STATES and state != "none":
        raise PrecompileError(f"unknown state {state!r} in the status")
    if state == "running" and kv.get("alive") != "1":
        state = "lost"      # the job died without writing its end (killed, out of memory)

    def num(k: str) -> int:
        v = kv.get(k, "0").strip()
        return int(v) if v.isdigit() else 0

    return Status(state, num("done"), num("total"), num("errors"), num("started"),
                  num("updated"))


def cancel_command(state: str = STATE_DIR) -> str:
    """Ask the job to stop at the next step (nothing when no job runs)."""
    q = shlex.quote
    return (f"p=$(cat {q(state + '/pid')} 2>/dev/null); "
            f'[ -n "$p" ] && kill -0 "$p" 2>/dev/null && touch {q(state + "/cancel")} '
            "&& echo asked; true")


# ---------------------------------------------------------------------------------------------
# Sending and starting


def corpus_tar(plan: Plan, store: Path, out: Path, vk_api: tuple[int, int] | None) -> Path:
    """The selected corpus as a tar (gles/<h>.shader_test, vulkan/<h>.foz), the databases with
    their apiVersion capped at the driver's."""
    from lume_tool import gpu_foz

    store = Path(store)
    missing = [h for h in plan.gles if not (store / "gles" / f"{h}.shader_test").is_file()]
    missing += [h for h in plan.databases if not (store / "vulkan" / f"{h}.foz").is_file()]
    if missing:
        raise PrecompileError(f"{len(missing)} corpus files are not in {store} (e.g. "
                              f"{missing[0][:16]}): import the capture again")
    out.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(out, "w", format=tarfile.GNU_FORMAT) as tf:
        def add(name: str, data: bytes) -> None:
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), 0o644
            tf.addfile(info, io.BytesIO(data))

        for h in plan.gles:
            add(f"gles/{h}.shader_test", (store / "gles" / f"{h}.shader_test").read_bytes())
        for h in plan.databases:
            data = (store / "vulkan" / f"{h}.foz").read_bytes()
            if vk_api:
                data = gpu_foz.cap_api_version(data, gpu_foz.vk_version(*vk_api))
            add(f"vulkan/{h}.foz", data)
    return out


def _scratch() -> Path:
    from lume_tool.paths import cache_dir, ensure_dir

    return ensure_dir(cache_dir() / "gpu-precompile")


def install(remote, board: str | None = None, base: str = DEVICE_DIR, out=print,
            find=None, tar_of=None) -> str:
    """Unpack the newest published gles-shader-replay of the console's arch on the card."""
    from lume_tool import push_hot

    facts = parse_facts(remote.run(facts_command(base=base)))
    if board and board != facts.board:
        raise PrecompileError(f"the console on the cable is {facts.board}, not {board}")
    arch = BOARDS[facts.board].arch
    pkg = (find or push_hot.find_package)(REPLAY_PACKAGE, arch)
    root = shlex.quote(f"{base}/{arch}/root")
    remote.run(f"rm -rf {root} && mkdir -p {root}")
    out(f"send: {pkg.name} {pkg.version} ({len(pkg.files)} files)")
    # -o: ROMS is exFAT, no owners
    remote.run(f"tar -xof - -C {root}", stdin=(tar_of or push_hot.hot_tar)(pkg))
    if remote.run(f"test -x {shlex.quote(f'{base}/{arch}/root/{REPLAY_BIN}')} && echo ok || true"
                  ).strip() != "ok":
        raise PrecompileError(f"{pkg.name} {pkg.version}: no {REPLAY_BIN} after unpacking")
    return pkg.version


def start(remote, plan: Plan, store: Path, *, mode: str = "demand", base: str = DEVICE_DIR,
          state: str = STATE_DIR, nice: int = DEFAULT_NICE, threads: int | None = None,
          scratch: Path | None = None, cache_env: list[tuple[str, str]] | None = None,
          out=print) -> str | None:
    """Check the console, send the corpus and the job, start it detached. None when started,
    else why it did not start (`idle` mode: nothing to do is not an error)."""
    from lume_tool.gpu_shaderdb import GPUS

    q = shlex.quote
    facts = parse_facts(remote.run(facts_command(base=base, state=state)))
    why = decide(facts, plan, mode)
    if why:
        return why
    scratch = scratch or _scratch()
    tar = corpus_tar(plan, store, scratch / f"corpus-{plan.board}.tar",
                     GPUS[plan.board].vk_api if plan.databases else None)
    corpus = corpus_dir(plan.board, base)
    remote.run(f"rm -rf {q(corpus)} && mkdir -p {q(corpus)} && tar -xof - -C {q(corpus)}",
               stdin=tar)
    job = scratch / f"job-{plan.board}.sh"
    job.write_text(job_script(plan, facts.mesa, base=base, state=state, nice=nice,
                              threads=threads, cache_env=cache_env))
    dest = f"{base}/job-{plan.board}.sh"
    remote.run(f"cat > {q(dest + '.tmp')} && mv -f {q(dest + '.tmp')} {q(dest)}", stdin=job)
    # the log of the previous run goes; the status is rewritten by the job at once
    remote.run(f"mkdir -p {q(state)} && rm -f {q(state + '/log')} {q(state + '/status')} "
               f"{q(state + '/cancel')}")
    remote.run(f"nohup sh {q(dest)} </dev/null >/dev/null 2>&1 &")
    out(f"precompile started on the {plan.board}: {len(plan.gles)} GLES shaders, "
        f"{len(plan.databases)} Fossilize databases, {plan.total} units "
        f"(Mesa {facts.mesa or 'unknown'})")
    return None


def status(remote, state: str = STATE_DIR) -> Status:
    return parse_status(remote.run(status_command(state)))


def cancel(remote, state: str = STATE_DIR) -> bool:
    """True when a running job was asked to stop."""
    return remote.run(cancel_command(state)).strip() == "asked"


# Right after `start` the job may not have written its status yet: "no run" means "not started
# yet" for this long (seen on the R36S, 2026-12-14: the wait gave up while the job then did all
# 89 units in 7 s)
START_GRACE_S = 30.0


def wait(remote, state: str = STATE_DIR, out=print, sleep=time.sleep, poll: float = POLL_S,
         on_interrupt=None, start_grace: float = START_GRACE_S) -> Status:
    """Poll until the job ends, one line per change. Ctrl-C asks the job to stop (once) and
    keeps waiting for it to stop at the next step. A missing status counts as not started yet
    for `start_grace` seconds."""
    last = None
    asked = False
    waited = 0.0
    while True:
        try:
            st = status(remote, state)
            if st.state == "none" and waited < start_grace:
                sleep(poll)
                waited += poll
                continue
            if st.line() != last:
                out(st.line())
                last = st.line()
            if st.state != "running":
                return st
            sleep(poll)
        except KeyboardInterrupt:
            if asked:
                raise
            asked = True
            out("cancelling: the job stops after the step in flight (Ctrl-C again to leave it)")
            (on_interrupt or (lambda: cancel(remote, state)))()


# ---------------------------------------------------------------------------------------------
# CLI


def add_parser(gs: argparse._SubParsersAction) -> None:
    """`lume gpu precompile <action>` under the `lume gpu` parser of gpu_corpus."""
    p = gs.add_parser("precompile", help="replay the shader corpus on the console's driver to "
                                         "fill Mesa's shader cache (D14, test only)")
    ps = p.add_subparsers(dest="precompile_command", required=True, metavar="<action>")

    def select(a):
        a.add_argument("--origin", choices=gpu_corpus.ORIGINS)
        a.add_argument("--class", dest="cls", choices=gpu_corpus.CLASSES,
                       help="only the shaders of this bench class")
        a.add_argument("--core", help="only the shaders of this libretro core id")
        a.add_argument("--manifest", type=Path,
                       help="corpus manifest (default: docs/gpu/corpus-manifest.toml)")

    def host(a):
        a.add_argument("--host", help="console address (default: the USB cable address)")

    pl = ps.add_parser("plan", help="what a run would replay on a console (no console needed)")
    pl.add_argument("--board", required=True, choices=sorted(BOARDS))
    select(pl)
    i = ps.add_parser("install", help=f"send {REPLAY_PACKAGE} (out/repo) to the card "
                                      f"({DEVICE_DIR}/<arch>)")
    i.add_argument("--board", choices=sorted(BOARDS), help="refuse another console")
    host(i)
    r = ps.add_parser("run", help="send the corpus and start the job; waits with progress "
                                  "(Ctrl-C cancels)")
    r.add_argument("--board", choices=sorted(BOARDS), help="refuse another console")
    r.add_argument("--when", choices=("demand", "idle"), default="demand",
                   help="demand (default) or idle: only when charging, away from the boot "
                        "and something changed")
    r.add_argument("--nice", type=int, default=DEFAULT_NICE)
    r.add_argument("--threads", type=int, help="fossilize-replay threads (default per console)")
    r.add_argument("--store", type=Path, help="corpus folder (default: var/lume-gpu/corpus/)")
    r.add_argument("--no-wait", action="store_true", help="start it and return")
    select(r)
    host(r)
    s = ps.add_parser("status", help="progress of the job on the console")
    host(s)
    c = ps.add_parser("cancel", help="stop the job after the step in flight")
    c.add_argument("--no-wait", action="store_true", help="ask and return")
    host(c)


def _plan_from_args(args, board: str) -> Plan:
    manifest = gpu_corpus.load_manifest_full(args.manifest or gpu_corpus.default_manifest())
    return make_plan(manifest, board, origin=args.origin, cls=args.cls, core=args.core)


def main_precompile(args: argparse.Namespace, remote=None) -> int:
    from lume_tool.push import PushError, Remote, cable_host

    cmd = args.precompile_command
    try:
        if cmd == "plan":
            plan = _plan_from_args(args, args.board)
            print(f"{args.board}: {len(plan.gles)} GLES shaders, {len(plan.databases)} "
                  f"Fossilize databases, {len(plan.steps)} steps, {plan.total} units")
            return 0
        remote = remote or Remote(args.host or cable_host(getattr(args, "board", None)))
        if cmd == "install":
            v = install(remote, args.board)
            print(f"{REPLAY_PACKAGE} {v}: on the card ({DEVICE_DIR}), used only by "
                  "`lume gpu precompile run`")
            return 0
        if cmd == "status":
            print(status(remote).line())
            return 0
        if cmd == "cancel":
            if not cancel(remote):
                print("precompile: no job running")
                return 0
            if args.no_wait:
                print("precompile: asked to stop after the step in flight")
                return 0
            st = wait(remote)
            return 0 if st.state in ("cancelled", "done") else 1
        if cmd == "run":
            board = args.board or parse_facts(remote.run(facts_command())).board
            plan = _plan_from_args(args, board)
            why = start(remote, plan, args.store or gpu_corpus.default_store(), mode=args.when,
                        nice=args.nice, threads=args.threads)
            if why:
                print(f"precompile: not started: {why}")
                return 0 if args.when == "idle" else 1
            if args.no_wait:
                return 0
            st = wait(remote)
            return 0 if st.state == "done" and not st.errors else 1
    except (PrecompileError, gpu_corpus.CorpusError, PushError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 2
