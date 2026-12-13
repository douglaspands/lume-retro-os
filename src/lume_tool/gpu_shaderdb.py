"""Shader-db on the PC (lume-gpu task 4.1, design D3): `lume gpu shaderdb <corpus>`.

The project's Mesa (the tarball and patch series of `aports/mesa`, the same tree as the console
images, lume-gpu D2) is built for x86_64 with `-Dtools=drm-shim` and only the `lima` and
`panfrost` gallium drivers (plus PanVK), inside a podman image that also carries Mesa's
shader-db and Fossilize. Mesa's `drm-shim` (`lib<driver>_noop_drm_shim.so`, LD_PRELOAD) fakes
the console's GPU, and shader-db's `run` compiles the GLES corpus (4.2) through the real
gallium driver path. Each compiled shader reports its statistics through GL_KHR_debug, which
`run` prints as `<file> - <STAGE> shader: <stats>`.

The fake GPU, read from Mesa 26.1.6:
- R36S, Mali-G31 (Bifrost v7): `PAN_GPU_ID=7093`. The panfrost shim answers
  DRM_PANFROST_PARAM_GPU_PROD_ID with PAN_GPU_ID (hex) (src/panfrost/drm-shim/panfrost_noop.c);
  panfrost_kmod.c makes gpu_id = prod_id << 16 | revision; pan_model.h decodes
  arch_major 7, arch_minor 0, product_major 3 = PAN_PROD_ID(7, 0, 3), the "G31" entry of
  src/panfrost/model/pan_model.c. The default without PAN_GPU_ID is a G52 (0x7212), so the
  variable is required.
- GA36, Mali-400: the lima shim is fixed to a Mali-450 with 6 PP
  (src/gallium/drivers/lima/drm-shim/lima_noop.c, no override). The gp and pp compilers do not
  look at the GPU type (only lima_job.c and the PLB size in lima_screen.c do), so the
  statistics are those of the Mali-400.

Stages reported by panfrost include the IDVS halves (`position`, `varying`) and `blend`. The
statistics are recorded per corpus hash and stage in the shader-db record (format below), and
`summarize` turns two records into the `shaderdb` block of the patch record of 1.1
(bench_formats.PatchRecord).

Vulkan: PanVK starts on a v7 GPU only with PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1
(panvk_physical_device.c); `--vulkan-probe` checks it on the shim with `vulkaninfo`.
`--vulkan-replay` (4.11) replays the clean Fossilize databases of the corpus
(`<store>/vulkan/<sha256>.foz`, gpu_corpus/gpu_foz) with `fossilize-replay` on PanVK through
the same shim, one process per database, with `--enable-pipeline-stats` (a CSV of the
VK_KHR_pipeline_executable_properties statistics per pipeline executable). The CSVs and logs
stay in the cache (`lume-gpu/shaderdb-vulkan/<console>/`); turning them into the shader-db
record waits for the first real capture (the statistic names PanVK reports).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import shlex
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from lume_tool.bench_formats import CONSOLES, FormatError, check_no_names
from lume_tool.paths import REPO_ROOT

SCHEMA_VERSION = 1

# --- pinned inputs ---------------------------------------------------------------------------

CONTAINERFILE = REPO_ROOT / "containers" / "shaderdb.Containerfile"
IMAGE_REPO = "localhost/lume-shaderdb"
SHADERDB_URL = "https://gitlab.freedesktop.org/mesa/shader-db.git"
SHADERDB_COMMIT = "6ec450899fb1cb9d6d4829bbf864288c4e7a5dbb"  # master, 2026-12-05
FOSSILIZE_URL = "https://github.com/ValveSoftware/Fossilize.git"
FOSSILIZE_COMMIT = "556da9ff7d7616704dda515756219ab1dab693ec"  # master, 2026-12-05

MESA_PREFIX = "/opt/mesa"         # install prefix inside the container (a cache folder)
SHADERDB_DIR = "/opt/shader-db"
MESA_SAMPLE = SHADERDB_DIR + "/shaders/glmark"  # shader-db's own GLSL ES 1.00 samples
SHIM_LIBS = {
    "panfrost": "src/panfrost/drm-shim/libpanfrost_noop_drm_shim.so",
    "lima": "src/gallium/drivers/lima/drm-shim/liblima_noop_drm_shim.so",
}
MARKER = ".lume-shaderdb-key"     # written last by the Mesa build: the build is complete


@dataclass(frozen=True)
class Gpu:
    console: str
    driver: str
    gpu: str                      # what the shim fakes (recorded)
    env: tuple[tuple[str, str], ...]
    metric: str                   # default statistic of `summarize`
    vk_api: tuple[int, int] | None = None   # the Vulkan version its driver gives (major, minor)


GPUS: dict[str, Gpu] = {
    # PanVK on the Mali-G31 (Bifrost v7) gives Vulkan 1.0 (vulkaninfo on the R36S, 2026-12-12)
    "r36s": Gpu("r36s", "panfrost", "Mali-G31", (("PAN_GPU_ID", "7093"),), "cycles", (1, 0)),
    "ga36": Gpu("ga36", "lima", "Mali-400 (shim: Mali-450, same compiler)", (), "inst"),
}
assert set(GPUS) == set(CONSOLES)

# statistics where a larger value is better (shader_stats.xml: more="better")
MORE_IS_BETTER = frozenset({"threads"})


class ShaderDbError(ValueError):
    """A shader-db run or record that cannot be used."""


# --- the image -------------------------------------------------------------------------------

def image_build_args() -> dict[str, str]:
    from lume_tool.glibc_base import SNAPSHOT_URL, TOOLS_IMAGE, TOOLS_LLVM, TOOLS_SUITE

    return {
        "BASE_IMAGE": TOOLS_IMAGE,
        "SNAPSHOT_URL": SNAPSHOT_URL,
        "SUITE": TOOLS_SUITE,
        "LLVM": TOOLS_LLVM,
        "SHADERDB_URL": SHADERDB_URL,
        "SHADERDB_COMMIT": SHADERDB_COMMIT,
        "FOSSILIZE_URL": FOSSILIZE_URL,
        "FOSSILIZE_COMMIT": FOSSILIZE_COMMIT,
    }


def image_tag(containerfile_text: str, args: dict[str, str]) -> str:
    """Tag that changes with the Containerfile or any pinned input."""
    h = hashlib.sha256(containerfile_text.encode())
    h.update(json.dumps(args, sort_keys=True).encode())
    return f"{IMAGE_REPO}:{h.hexdigest()[:12]}"


def image_build_argv(tag: str, args: dict[str, str], containerfile: Path = CONTAINERFILE) -> list[str]:
    cmd = ["podman", "build", "-t", tag, "--platform", "linux/amd64"]
    for k in sorted(args):
        cmd += ["--build-arg", f"{k}={args[k]}"]
    return cmd + ["-f", str(containerfile), str(containerfile.parent)]


def ensure_image(rebuild: bool = False) -> str:
    from lume_tool.container import image_exists, run

    args = image_build_args()
    tag = image_tag(CONTAINERFILE.read_text(), args)
    if rebuild or not image_exists(tag):
        run(image_build_argv(tag, args))
    return tag


# --- Mesa ------------------------------------------------------------------------------------

def mesa_options() -> list[str]:
    """meson options of the PC build: lima and panfrost (and PanVK) with their drm-shims.

    LLVM only for mesa_clc and the precompiled panfrost shaders (as glibc_base stage 1); no
    shader cache, so every run compiles every shader; assertions on, so a patch that breaks
    an invariant of the compiler stops at the shader-db gate instead of on the device.
    """
    return [
        f"--prefix={MESA_PREFIX}",
        "--libdir=lib",
        "--buildtype=release",
        "-Db_ndebug=false",
        "-Dgallium-drivers=lima,panfrost",
        "-Dvulkan-drivers=panfrost",
        "-Dvulkan-layers=",
        "-Dtools=drm-shim",
        "-Dplatforms=",
        "-Dglx=disabled",
        "-Degl=enabled",
        "-Dgbm=enabled",
        "-Dglvnd=disabled",
        "-Dopengl=true",
        "-Dgles1=disabled",
        "-Dgles2=enabled",
        "-Dllvm=enabled",
        "-Dshared-llvm=enabled",
        "-Ddraw-use-llvm=false",
        "-Dmesa-clc=enabled",
        "-Dprecomp-compiler=enabled",
        "-Dshader-cache=disabled",
        "-Dgallium-rusticl=false",
        "-Dgallium-va=disabled",
        "-Dvideo-codecs=",
        "-Dlibunwind=disabled",
        "-Dlmsensors=disabled",
        "-Dvalgrind=disabled",
        "-Dexpat=enabled",
        "-Dxmlconfig=enabled",
        "-Dzstd=enabled",
        "-Dbuild-tests=false",
    ]


def mesa_key(mesa, tag: str) -> str:
    """Build key of the PC Mesa: version, tarball, patch series, options and image."""
    data = {
        "version": mesa.version,
        "sha512": mesa.sha512,
        "patches": [list(p) for p in mesa.patches],
        "options": mesa_options(),
        "image": tag,
    }
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()[:16]


def _q(argv: list[str]) -> str:
    return " ".join(shlex.quote(a) for a in argv)


def mesa_build_script(mesa, key: str, jobs: int) -> str:
    """Container script: the aports/mesa tree, configured for the PC, installed in MESA_PREFIX.

    Volumes: /src (distfiles), /patches (aports/mesa), MESA_PREFIX (the cache folder of the
    key). The shims are not installed by meson; they are copied next to the libraries.
    """
    from lume_tool.glibc_base import patch_commands

    shims = " ".join(f"_build/{p}" for p in SHIM_LIBS.values())
    return (
        f"find {MESA_PREFIX} -mindepth 1 -delete\n"
        "rm -rf /build\nmkdir -p /build\n"
        f"tar -xJf /src/{mesa.tarball} -C /build\n"
        f"cd /build/mesa-{mesa.version}\n"
        + patch_commands(mesa)
        + "meson setup _build " + _q(mesa_options()) + "\n"
        + f"ninja -C _build -j {int(jobs)}\n"
        + "meson install -C _build --no-rebuild\n"
        + f"cp {shims} {MESA_PREFIX}/lib/\n"
        + f"printf '%s\\n' {key} > {MESA_PREFIX}/{MARKER}\n"
    )


def _shim_prefix(gpu: Gpu) -> str:
    shim = f"{MESA_PREFIX}/lib/{Path(SHIM_LIBS[gpu.driver]).name}"
    env = [f"LD_PRELOAD={shim}"] + [f"{k}={shlex.quote(v)}" for k, v in gpu.env]
    return " ".join(env)


def run_script(gpu: Gpu, shaders: str, jobs: int) -> str:
    """Container script: shader-db's `run` over `shaders` (a folder or file in the container)
    with the console's shim. stdout (the statistics) to /out/run.txt, stderr to /out/run.err,
    the exit status to /out/status."""
    return (
        f"export LD_LIBRARY_PATH={MESA_PREFIX}/lib\n"
        "export MESA_SHADER_CACHE_DISABLE=true\n"
        f"cd {SHADERDB_DIR}\n"
        "rc=0\n"
        f"{_shim_prefix(gpu)} ./run -j {int(jobs)} {shlex.quote(shaders)}"
        " > /out/run.txt 2> /out/run.err || rc=$?\n"
        "printf '%s\\n' \"$rc\" > /out/status\n"
    )


def vulkan_probe_script(gpu: Gpu) -> str:
    """Container script: does PanVK start on the shim? (vulkaninfo, startup log of PanVK)."""
    if gpu.driver != "panfrost":
        raise ShaderDbError(f"{gpu.console}: no Vulkan driver (the Mali-400 has no Vulkan)")
    return (
        f"export LD_LIBRARY_PATH={MESA_PREFIX}/lib\n"
        f"export VK_DRIVER_FILES=$(ls {MESA_PREFIX}/share/vulkan/icd.d/panfrost_icd.*.json)\n"
        f"{_shim_prefix(gpu)} PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1 PANVK_DEBUG=startup"
        " vulkaninfo --summary\n"
    )


def vulkan_replay_script(gpu: Gpu, databases: list[str], jobs: int) -> str:
    """Container script: each corpus database (`/corpus/<hash>.foz`) replayed by
    fossilize-replay on PanVK with the shim; `/out/<hash>.csv` (pipeline statistics),
    `/out/<hash>.log` and `/out/<hash>.status` (the exit status)."""
    if gpu.driver != "panfrost":
        raise ShaderDbError(f"{gpu.console}: no Vulkan driver (the Mali-400 has no Vulkan)")
    lines = [
        f"export LD_LIBRARY_PATH={MESA_PREFIX}/lib",
        "export MESA_SHADER_CACHE_DISABLE=true",
        f"export VK_DRIVER_FILES=$(ls {MESA_PREFIX}/share/vulkan/icd.d/panfrost_icd.*.json)",
    ]
    for h in databases:
        if not _HASH_RE.match(h):
            raise ShaderDbError("a database that is not a corpus database (<sha256>.foz)")
        lines += [
            "rc=0",
            f"{_shim_prefix(gpu)} PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1 fossilize-replay"
            f" --num-threads {int(jobs)} --enable-pipeline-stats /out/{h}.csv /corpus/{h}.foz"
            f" > /out/{h}.log 2>&1 || rc=$?",
            f"printf '%s\\n' \"$rc\" > /out/{h}.status",
        ]
    return "\n".join(lines) + "\n"


def parse_replay_csv(text: str) -> dict[str, int]:
    """Pipelines and executables with statistics in a `--enable-pipeline-stats` CSV."""
    import csv
    import io

    rows = list(csv.DictReader(io.StringIO(text)))
    if rows and "Pipeline hash" not in rows[0]:
        raise ShaderDbError("pipeline statistics CSV without a 'Pipeline hash' column")
    return {"pipelines": len({r["Pipeline hash"] for r in rows}), "executables": len(rows)}


def vulkan_databases(store: Path) -> list[str]:
    """Hashes of the clean Fossilize databases of a corpus store (`<store>/vulkan/*.foz`)."""
    folder = Path(store) / "vulkan" if (Path(store) / "vulkan").is_dir() else Path(store)
    return sorted(p.stem for p in folder.glob("*.foz") if _HASH_RE.match(p.stem))


# --- parsing shader-db's output --------------------------------------------------------------

_LINE_RE = re.compile(r"^(?P<src>.+?) - MESA_SHADER_(?P<stage>[A-Z_]+) shader: (?P<stats>.*)$")
_STAGES = {
    "VERTEX": "vertex", "TESS_CTRL": "tess-ctrl", "TESS_EVAL": "tess-eval",
    "GEOMETRY": "geometry", "FRAGMENT": "fragment", "COMPUTE": "compute",
    "POSITION": "position", "VARYING": "varying", "BLEND": "blend",
}
STAGES = tuple(_STAGES.values())
_NUM_RE = re.compile(r"^-?\d+(?:\.\d+)?$")
_STAT_KEY_RE = re.compile(r"^[a-z][a-z0-9_]{0,31}$")
_HASH_RE = re.compile(r"^[0-9a-f]{64}$")


def _number(text: str) -> int | float:
    if not _NUM_RE.match(text):
        raise ShaderDbError(f"not a number: {text!r}")
    return float(text) if "." in text else int(text)


def _stat_key(name: str) -> str:
    key = re.sub(r"[^a-z0-9]+", "_", name.strip().lower()).strip("_")
    if not _STAT_KEY_RE.match(key):
        raise ShaderDbError(f"statistic name {name!r}")
    return key


def parse_stats(text: str) -> dict[str, int | float]:
    """`12 instrs, 1.500000 cycles, 0:0 spills:fills` -> {instrs: 12, cycles: 1.5, spills: 0,
    fills: 0} (the GL report format of Mesa's src/util/process_shader_stats.py and of lima)."""
    out: dict[str, int | float] = {}
    for item in text.strip().split(","):
        item = item.strip()
        if not item:
            continue
        value, sep, name = item.partition(" ")
        if not sep:
            raise ShaderDbError(f"statistic without a name: {item!r}")
        if ":" in value:
            values, names = value.split(":"), name.split(":")
            if len(values) != len(names):
                raise ShaderDbError(f"paired statistic {item!r}")
            pairs = zip(names, values)
        else:
            pairs = [(name, value)]
        for n, v in pairs:
            key = _stat_key(n)
            if key in out:
                raise ShaderDbError(f"statistic {key!r} twice")
            out[key] = _number(v)
    if not out:
        raise ShaderDbError("no statistics")
    return out


@dataclass(frozen=True)
class Entry:
    source: str                   # the file name `run` printed
    stage: str
    stats: dict


def parse_run_output(text: str) -> list[Entry]:
    """Every statistics line of `run`'s stdout, in order; other lines are ignored."""
    out = []
    for line in text.splitlines():
        m = _LINE_RE.match(line.rstrip())
        if not m:
            continue
        stage = _STAGES.get(m.group("stage"))
        if stage is None:
            raise ShaderDbError(f"unknown stage MESA_SHADER_{m.group('stage')}")
        out.append(Entry(m.group("src"), stage, parse_stats(m.group("stats"))))
    return out


def _hash_of(source: str) -> str:
    name = source.rsplit("/", 1)[-1]
    h = name.removesuffix(".shader_test")
    if h == name or not _HASH_RE.match(h):
        raise ShaderDbError("statistics for a file that is not a corpus shader "
                            "(<sha256>.shader_test)")
    return h


# --- the shader-db record --------------------------------------------------------------------

def build_record(entries: list[Entry], gpu: Gpu, mesa, key: str, corpus: list[str]) -> dict:
    """Shader-db record (JSON) of one run over the corpus.

    One entry per (hash, stage); a stage compiled twice keeps its first statistics. A corpus
    shader with no statistics (skipped, failed to compile, crashed) is listed in `failed`.
    """
    seen: set[tuple[str, str]] = set()
    shaders = []
    for e in entries:
        h = _hash_of(e.source)
        if (h, e.stage) in seen:
            continue
        seen.add((h, e.stage))
        shaders.append({"hash": h, "stage": e.stage, "stats": dict(e.stats)})
    shaders.sort(key=lambda s: (s["hash"], STAGES.index(s["stage"])))
    compiled = {h for h, _ in seen}
    unknown = compiled - set(corpus)
    if unknown:
        raise ShaderDbError(f"{len(unknown)} shader(s) with statistics are not in the corpus")
    record = {
        "schema_version": SCHEMA_VERSION,
        "console": gpu.console,
        "driver": gpu.driver,
        "gpu": gpu.gpu,
        "mesa": {"version": mesa.version,
                 "patches": [p for p, _ in mesa.patches],
                 "build_key": key},
        "shaders": shaders,
        "failed": sorted(set(corpus) - compiled),
    }
    return parse_record(record)


_RECORD_KEYS = ("schema_version", "console", "driver", "gpu", "mesa", "shaders", "failed")


def parse_record(data: Any) -> dict:
    """Validate a shader-db record; returns it. No names, no paths (check_no_names)."""
    w = "shaderdb"
    if not isinstance(data, dict):
        raise ShaderDbError(f"{w}: expected an object")
    try:
        check_no_names(data, w)
    except FormatError as e:
        raise ShaderDbError(str(e)) from e
    if set(data) != set(_RECORD_KEYS):
        raise ShaderDbError(f"{w}: fields {list(_RECORD_KEYS)} required, no others")
    if data["schema_version"] != SCHEMA_VERSION:
        raise ShaderDbError(f"{w}: schema_version must be {SCHEMA_VERSION}")
    gpu = GPUS.get(data["console"])
    if gpu is None or data["driver"] != gpu.driver:
        raise ShaderDbError(f"{w}: console/driver must be one of "
                            f"{[(g.console, g.driver) for g in GPUS.values()]}")
    if not isinstance(data["gpu"], str) or not data["gpu"]:
        raise ShaderDbError(f"{w}.gpu: non-empty string")
    m = data["mesa"]
    if not isinstance(m, dict) or set(m) != {"version", "patches", "build_key"}:
        raise ShaderDbError(f"{w}.mesa: fields version, patches, build_key")
    if not isinstance(m["patches"], list) or not all(isinstance(p, str) for p in m["patches"]):
        raise ShaderDbError(f"{w}.mesa.patches: list of patch file names")
    seen = set()
    if not isinstance(data["shaders"], list):
        raise ShaderDbError(f"{w}.shaders: expected a list")
    for i, s in enumerate(data["shaders"]):
        ws = f"{w}.shaders[{i}]"
        if not isinstance(s, dict) or set(s) != {"hash", "stage", "stats"}:
            raise ShaderDbError(f"{ws}: fields hash, stage, stats")
        if not isinstance(s["hash"], str) or not _HASH_RE.match(s["hash"]):
            raise ShaderDbError(f"{ws}.hash: 64 lowercase hex characters")
        if s["stage"] not in STAGES:
            raise ShaderDbError(f"{ws}.stage: not in {list(STAGES)}")
        if (s["hash"], s["stage"]) in seen:
            raise ShaderDbError(f"{ws}: duplicate hash and stage")
        seen.add((s["hash"], s["stage"]))
        st = s["stats"]
        if not isinstance(st, dict) or not st:
            raise ShaderDbError(f"{ws}.stats: non-empty object")
        for k, v in st.items():
            if not _STAT_KEY_RE.match(k) or isinstance(v, bool) or not isinstance(v, (int, float)) \
                    or v < 0:
                raise ShaderDbError(f"{ws}.stats.{k}: a non-negative number")
    if not isinstance(data["failed"], list) or not all(
            isinstance(h, str) and _HASH_RE.match(h) for h in data["failed"]):
        raise ShaderDbError(f"{w}.failed: list of hashes")
    if {h for h, _ in seen} & set(data["failed"]):
        raise ShaderDbError(f"{w}: a hash is both compiled and failed")
    return data


def dump_record(path: Path, record: dict) -> None:
    parse_record(json.loads(json.dumps(record)))
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(record, indent=1) + "\n", encoding="utf-8")


def load_record(path: Path) -> dict:
    try:
        return parse_record(json.loads(Path(path).read_text(encoding="utf-8")))
    except json.JSONDecodeError as e:
        raise ShaderDbError(f"{path}: invalid JSON: {e}") from e


def summarize(before: dict, after: dict, metric: str | None = None) -> dict:
    """The `shaderdb` block of the 1.1 patch record from two shader-db records.

    Compared: every (hash, stage) with `metric` in both records. `mean_delta_pct` is the mean
    of the per-shader changes in percent (after vs before; negative = fewer instructions or
    cycles), over the shaders whose value before is not zero. For a statistic where more is
    better (threads), improved means it went up.
    """
    if (before["console"], before["driver"]) != (after["console"], after["driver"]):
        raise ShaderDbError("the two records are of different consoles or drivers")
    metric = metric or GPUS[before["console"]].metric
    a = {(s["hash"], s["stage"]): s["stats"] for s in before["shaders"]}
    b = {(s["hash"], s["stage"]): s["stats"] for s in after["shaders"]}
    improved = worsened = unchanged = 0
    deltas = []
    for k in sorted(set(a) & set(b)):
        if metric not in a[k] or metric not in b[k]:
            continue
        x, y = a[k][metric], b[k][metric]
        better = y > x if metric in MORE_IS_BETTER else y < x
        if x == y:
            unchanged += 1
        elif better:
            improved += 1
        else:
            worsened += 1
        if x:
            deltas.append((y - x) / x * 100.0)
    if improved + worsened + unchanged == 0:
        raise ShaderDbError(f"no shader with '{metric}' in both records")
    mean = round(sum(deltas) / len(deltas), 3) if deltas else 0.0
    return {"improved": improved, "worsened": worsened, "unchanged": unchanged,
            "mean_delta_pct": mean}


# --- running it ------------------------------------------------------------------------------

def corpus_dir(path: Path) -> Path:
    """The GLES folder of a corpus store (`<store>/gles`), or the folder itself."""
    path = Path(path)
    return path / "gles" if (path / "gles").is_dir() else path


def corpus_hashes(gles: Path) -> list[str]:
    out = []
    for p in sorted(Path(gles).glob("*.shader_test")):
        h = p.name.removesuffix(".shader_test")
        if _HASH_RE.match(h):
            out.append(h)
    return out


def _work(sub: str) -> Path:
    from lume_tool.paths import cache_dir, ensure_dir

    return ensure_dir(cache_dir() / "lume-gpu" / sub)


def ensure_mesa(rebuild: bool = False) -> tuple[str, Path, Any, str]:
    """The image and the PC Mesa of the current patch series (built when missing).

    Returns (image tag, Mesa folder, MesaSource, build key)."""
    from lume_tool import jobs
    from lume_tool.container import Container
    from lume_tool.glibc_base import MESA_APORT, PATCHES_GUEST, _distfile, check_patches, \
        mesa_source
    from lume_tool.paths import cache_dir, ensure_dir

    mesa = mesa_source()
    check_patches(mesa)
    distfile = _distfile(cache_dir(), mesa)
    tag = ensure_image(rebuild=False)
    key = mesa_key(mesa, tag)
    out = ensure_dir(_work("shaderdb-mesa") / key)
    marker = out / MARKER
    if rebuild or not marker.is_file() or marker.read_text().strip() != key:
        Container(image=tag, platform="linux/amd64",
                  volumes={distfile.parent: "/src", MESA_APORT: PATCHES_GUEST,
                           out: MESA_PREFIX}).sh(mesa_build_script(mesa, key, jobs.jobs()))
        if not marker.is_file() or marker.read_text().strip() != key:
            raise ShaderDbError(f"{out}: the Mesa build did not complete")
    return tag, out, mesa, key


def run_container(tag: str, mesa_dir: Path, gpu: Gpu, shaders_guest: str,
                  corpus: Path | None) -> tuple[str, str, int]:
    from lume_tool import jobs
    from lume_tool.container import Container

    out = _work(f"shaderdb-run/{gpu.console}")
    for f in ("run.txt", "run.err", "status"):
        (out / f).unlink(missing_ok=True)
    volumes = {mesa_dir: MESA_PREFIX, out: "/out"}
    if corpus is not None:
        volumes[corpus] = "/corpus"
    Container(image=tag, platform="linux/amd64", volumes=volumes).sh(
        run_script(gpu, shaders_guest, jobs.jobs()))
    status = (out / "status").read_text().strip() if (out / "status").is_file() else "?"
    return ((out / "run.txt").read_text(errors="replace"),
            (out / "run.err").read_text(errors="replace"),
            int(status) if status.lstrip("-").isdigit() else -1)


def run_vulkan_replay(tag: str, mesa_dir: Path, gpu: Gpu, folder: Path,
                      databases: list[str], out=print) -> int:
    """Replay the databases in the container; one line per database. 0 when every database
    replayed (exit 0) and reported statistics for at least one pipeline."""
    from lume_tool import jobs
    from lume_tool.container import Container

    from lume_tool import gpu_foz

    work = _work(f"shaderdb-vulkan/{gpu.console}")
    for h in databases:
        for ext in (".csv", ".log", ".status"):
            (work / (h + ext)).unlink(missing_ok=True)
    # the replay copies: the application info's apiVersion capped at what the GPU's driver gives
    # (fossilize-replay refuses a device below it; the game ran at the driver's version)
    replay_in = _work(f"shaderdb-vulkan/{gpu.console}-in")
    for old in replay_in.glob("*.foz"):
        old.unlink()
    for h in databases:
        data = (folder / f"{h}.foz").read_bytes()
        if gpu.vk_api:
            data = gpu_foz.cap_api_version(data, gpu_foz.vk_version(*gpu.vk_api))
        (replay_in / f"{h}.foz").write_bytes(data)
    Container(image=tag, platform="linux/amd64",
              volumes={mesa_dir: MESA_PREFIX, replay_in: "/corpus", work: "/out"}).sh(
        vulkan_replay_script(gpu, databases, jobs.jobs()), check=False)
    ok = True
    for h in databases:
        st = (work / f"{h}.status").read_text().strip() if (work / f"{h}.status").is_file() else "?"
        csv_path = work / f"{h}.csv"
        counts = parse_replay_csv(csv_path.read_text()) if csv_path.is_file() else \
            {"pipelines": 0, "executables": 0}
        good = st == "0" and counts["pipelines"] > 0
        ok = ok and good
        out(f"{h[:16]}: exit {st}, {counts['pipelines']} pipelines, "
            f"{counts['executables']} executables with statistics"
            + ("" if good else f" (see {work / (h + '.log')})"))
    out(f"vulkan replay {gpu.console} ({gpu.gpu}): {len(databases)} databases; "
        f"statistics in {work}")
    return 0 if ok else 1


def default_out(console: str, key: str) -> Path:
    from lume_tool.paths import _main_repo_root

    return _main_repo_root(REPO_ROOT) / "var" / "lume-gpu" / "shaderdb" / f"{console}-{key}.json"


def add_parser(gs: argparse._SubParsersAction) -> None:
    """`lume gpu shaderdb` and `lume gpu shaderdb-diff` (gs: the `lume gpu` actions)."""
    s = gs.add_parser("shaderdb", help="compile the GLES corpus for the console's GPU on the PC "
                                       "(Mesa drm-shim + shader-db, podman) and record the "
                                       "statistics per shader")
    s.add_argument("corpus", type=Path, nargs="?",
                   help="corpus store or its gles/ folder (default: var/lume-gpu/corpus/)")
    s.add_argument("--console", required=True, choices=sorted(GPUS))
    s.add_argument("--out", type=Path, help="record (default: var/lume-gpu/shaderdb/"
                                            "<console>-<build key>.json)")
    s.add_argument("--rebuild", action="store_true", help="rebuild the PC Mesa")
    s.add_argument("--build-only", action="store_true",
                   help="only build the image and the PC Mesa")
    s.add_argument("--mesa-sample", action="store_true",
                   help="compile shader-db's own samples (shaders/glmark) and print the "
                        "statistics, instead of the corpus")
    s.add_argument("--vulkan-probe", action="store_true",
                   help="check whether PanVK starts on the shim (r36s), instead of the corpus")
    s.add_argument("--vulkan-replay", action="store_true",
                   help="replay the corpus Fossilize databases (vulkan/*.foz) on PanVK through "
                        "the shim (r36s), instead of the GLES corpus")
    d = gs.add_parser("shaderdb-diff", help="the shaderdb block of the patch record (1.1) "
                                            "from two shader-db records")
    d.add_argument("before", type=Path)
    d.add_argument("after", type=Path)
    d.add_argument("--metric", help="statistic to compare (default: cycles on r36s, inst on "
                                    "ga36)")


def _print_entries(entries: list[Entry]) -> None:
    for e in entries:
        stats = ", ".join(f"{k}={v}" for k, v in e.stats.items())
        print(f"{e.source.rsplit('/', 1)[-1]} {e.stage}: {stats}")


def main_shaderdb(args: argparse.Namespace) -> int:
    from lume_tool.cli import _heat_guarded
    from lume_tool.glibc_base import GlibcBaseError

    gpu = GPUS[args.console]
    vulkan_replay = getattr(args, "vulkan_replay", False)
    try:
        if args.vulkan_probe:
            vulkan_probe_script(gpu)  # refuses the GA36 before any build
        if vulkan_replay:
            store = args.corpus or _default_store()
            databases = vulkan_databases(store)
            vulkan_replay_script(gpu, databases, 1)  # refuses the GA36 before any build
            if not databases:
                raise ShaderDbError(f"{store}: no corpus Fossilize database (<sha256>.foz)")
            folder = Path(store) / "vulkan" if (Path(store) / "vulkan").is_dir() else Path(store)
        if not (args.build_only or args.mesa_sample or args.vulkan_probe or vulkan_replay):
            gles = corpus_dir(args.corpus or _default_store())
            corpus = corpus_hashes(gles)
            if not corpus:
                raise ShaderDbError(f"{gles}: no corpus shader (<sha256>.shader_test)")
        tag, mesa_dir, mesa, key = _heat_guarded(lambda: ensure_mesa(args.rebuild))
        if args.build_only:
            print(f"shaderdb: image {tag}, Mesa {mesa.version} build {key} in {mesa_dir}")
            return 0
        if args.vulkan_probe:
            from lume_tool.container import Container

            rc = Container(image=tag, platform="linux/amd64",
                           volumes={mesa_dir: MESA_PREFIX}).sh(
                vulkan_probe_script(gpu), check=False).returncode
            return 0 if rc == 0 else 1
        if vulkan_replay:
            return run_vulkan_replay(tag, mesa_dir, gpu, folder, databases)
        if args.mesa_sample:
            text, err, rc = run_container(tag, mesa_dir, gpu, MESA_SAMPLE, None)
            entries = parse_run_output(text)
            _print_entries(entries)
            if not entries:
                print(err, file=sys.stderr)
                raise ShaderDbError(f"no statistics from the sample (run exit {rc})")
            return 0
        text, err, rc = run_container(tag, mesa_dir, gpu, "/corpus", gles)
        record = build_record(parse_run_output(text), gpu, mesa, key, corpus)
        if not record["shaders"]:
            print(err, file=sys.stderr)
            raise ShaderDbError(f"no statistics (run exit {rc})")
        out = args.out or default_out(gpu.console, key)
        dump_record(out, record)
    except (ShaderDbError, GlibcBaseError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    n = len({s["hash"] for s in record["shaders"]})
    print(f"shaderdb {gpu.console} ({gpu.gpu}): {n} compiled, {len(record['failed'])} "
          f"without statistics, run exit {rc}; record {out}")
    return 0


def main_shaderdb_diff(args: argparse.Namespace) -> int:
    try:
        summary = summarize(load_record(args.before), load_record(args.after), args.metric)
    except ShaderDbError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(json.dumps(summary))
    return 0


def _default_store() -> Path:
    from lume_tool.gpu_corpus import default_store

    return default_store()
