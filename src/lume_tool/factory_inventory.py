"""Read-only inventory and counter collection on a factory system (lume-gpu task 1.3).

The factory systems are EmuELEC on the GA36 (vendor kernel 3.4, `libMali.so`) and ArkOS on
the R36S (Rockchip kernel 4.4, `libmali`). Design D9 (frame time on both sides), D12 (fair
clocks), D13 (PC tools); spec `factory-benchmark`, "Coleta só de leitura no sistema de
fábrica".

How it runs: `factory_collect.sh` (next to this file) goes to the console over ssh on stdin
(`ssh <user@host> sh -s -- <mode> ...`). It only reads procfs, sysfs, debugfs and tracefs and
answers on the same connection; the detached mode writes only its own file on a tmpfs and
removes it at the end. Nothing is installed, copied or written to the card, and no kernel
switch is flipped: tracefs events are only reported (present and enabled or not). Whether to
switch one on is a decision of the device window (tasks 2.1 and 2.2), not of this tool.

This module:
- builds the ssh command (the options of `lume push`, without the shared channel and with
  password prompts allowed, since the factory systems use passwords) and runs it through an
  injectable runner (tests use a fake, nothing here opens a connection by itself);
- parses the key=value answer into a `FactoryInventory` (a new frozen structure, separate from
  the run record of `bench_formats` but with the same enums and clock keys), refusing names
  and paths with `bench_formats.check_no_names`;
- parses the per-second samples into series (CPU per core, interrupt rates, GPU load, power).
"""
from __future__ import annotations

import json
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

from lume_tool.bench_formats import (
    CONSOLES,
    FACTORY_OS,
    FRAME_TIME_METHODS,
    GPU_LOAD_METHODS,
    FormatError,
    check_no_names,
)

SCRIPT = Path(__file__).with_name("factory_collect.sh")
INVENTORY_SCHEMA = 1
SCRIPT_SCHEMA = 1

# Status of a measuring method on the factory system, as the inventory sees it.
METHOD_STATUSES = (
    "ready",  # usable now, read-only
    "needs-root",  # exists but the ssh user cannot read it (debugfs as a normal user)
    "needs-menu-option",  # the system's own menu must switch it on (spec: recorded, restored)
    "needs-kernel-write",  # exists but needs a kernel switch (tracefs event): user decision
    "absent",
)
VARIANTS = ("fbdev", "gbm", "x11", "wayland", "unknown")
LIBC_KINDS = ("glibc", "musl", "unknown")
CLOCK_SOURCES = ("cpufreq", "devfreq", "clk", "gpu-param", "none")
PANEL_SOURCES = ("drm-debugfs", "vblank-irq", "disp-sysfs", "mode", "none")
DEBUGFS_STATES = ("readable", "unreadable", "absent")
CLOCK_KEYS = ("cpu_max_mhz", "gpu_max_mhz", "dram_max_mhz")

DEFAULT_IRQ_WINDOW = 2
SSH_TIMEOUT_SLACK = 60
FACTORY_USER = {"arkos": "ark", "emuelec": "root"}

_DISPLAY_IRQ = re.compile(r"vop|lcd|tcon|disp|vblank|dsi|drm", re.IGNORECASE)
_GPU_IRQ = re.compile(r"mali|gpu|\bJOB\b|\bMMU\b", re.IGNORECASE)
_GPU_DEV = re.compile(r"gpu|mali", re.IGNORECASE)
_DRAM_DEV = re.compile(r"dmc|ddr|dram|memory", re.IGNORECASE)
_MALI_VERSION = re.compile(r"\br\d+p\d+-\w+")


class FactoryError(RuntimeError):
    """The factory console did not answer, or answered something this tool cannot read."""


# ---------------------------------------------------------------------------------------------
# key=value answer


def parse_kv(text: str) -> dict[str, str]:
    """The key=value lines of the script's answer (a later key wins; other lines ignored)."""
    out: dict[str, str] = {}
    for line in text.splitlines():
        if "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        if k:
            out[k] = v.strip()
    if out.get("schema") != str(SCRIPT_SCHEMA):
        raise FactoryError(f"the collector answered schema {out.get('schema')!r}, "
                           f"expected {SCRIPT_SCHEMA}")
    if out.get("end") != "1":
        raise FactoryError("the collector answer is truncated (no end marker)")
    return out


def _to_mhz(value: float) -> float:
    """sysfs clocks come in Hz (devfreq, clk), kHz (cpufreq, sunxi-ddrfreq) or MHz."""
    if value >= 10_000_000:
        return round(value / 1e6, 1)
    if value >= 10_000:
        return round(value / 1e3, 1)
    return float(value)


def _nums(text: str | None) -> list[float]:
    if not text:
        return []
    out = []
    for tok in text.replace(",", " ").split():
        try:
            out.append(float(tok))
        except ValueError:
            pass
    return out


def _group(kv: dict[str, str], prefix: str) -> dict[str, dict[str, str]]:
    """{'devfreq.ff400000.gpu.max_freq': v} -> {'ff400000.gpu': {'max_freq': v}}."""
    out: dict[str, dict[str, str]] = {}
    for k, v in kv.items():
        if not k.startswith(prefix + "."):
            continue
        ident, _, attr = k[len(prefix) + 1:].rpartition(".")
        if ident:
            out.setdefault(ident, {})[attr] = v
    return out


def _kernel_tuple(release: str) -> tuple[int, int]:
    m = re.match(r"(\d+)\.(\d+)", release or "")
    return (int(m.group(1)), int(m.group(2))) if m else (0, 0)


# ---------------------------------------------------------------------------------------------
# The inventory structure


@dataclass
class FactoryInventory:
    console: str
    system: dict  # {"kind": "factory", "os", "version", "kernel"}, as in the run record
    kernel_build: str
    gpu_driver: dict  # {"module", "loaded_as", "version", "gpu"}
    gpu_libs: list  # [{"soname", "libdir", "versions", "apis", "symbols"}], real files only
    gpu_variant: str
    gpu_variants_seen: list
    libc: dict  # {"kind", "version"}
    clocks: dict  # the max in use: same keys as the run record (number or null)
    declared_clocks: dict  # the max the system declares (cpuinfo, available frequencies)
    clock_sources: dict  # {"cpu", "gpu", "dram"} -> CLOCK_SOURCES
    panel_hz: float | None
    panel_hz_source: str
    network: dict  # {"interfaces": [{"if", "wireless", "up"}], "usb_gadget": bool}
    frame_time_methods: dict  # every FRAME_TIME_METHODS -> METHOD_STATUSES
    gpu_load_methods: dict  # every GPU_LOAD_METHODS -> METHOD_STATUSES
    energy: dict  # {"battery", "current", "voltage", "power"} booleans
    debugfs: str
    tracefs: str
    trace_drm_events: list
    tmpfs: list  # tmpfs mount points, without the leading slash
    retroarch: dict  # {"present", "network_cmd_enable", "network_cmd_port", "fps_show", "vsync"}
    processes: list
    notes: list = field(default_factory=list)
    raw: dict = field(default_factory=dict)  # the script's answer, minus what looks like a path

    def to_dict(self) -> dict:
        d = {"schema_version": INVENTORY_SCHEMA}
        d.update(self.__dict__)
        return d


_INV_REQ = (
    "schema_version", "console", "system", "kernel_build", "gpu_driver", "gpu_libs",
    "gpu_variant", "gpu_variants_seen", "libc", "clocks", "declared_clocks", "clock_sources",
    "panel_hz", "panel_hz_source", "network", "frame_time_methods", "gpu_load_methods",
    "energy", "debugfs", "tracefs", "trace_drm_events", "tmpfs", "retroarch", "processes",
)
_INV_OPT = ("notes", "raw")


def _enum(v, allowed, where):
    if v not in allowed:
        raise FormatError(f"{where}: {v!r} not in {list(allowed)}")
    return v


def _clock_dict(d, where):
    if not isinstance(d, dict) or set(d) != set(CLOCK_KEYS):
        raise FormatError(f"{where}: expected exactly {list(CLOCK_KEYS)}")
    for k, v in d.items():
        if v is not None and (isinstance(v, bool) or not isinstance(v, (int, float)) or v < 0):
            raise FormatError(f"{where}.{k}: expected a number or null")


def parse_inventory(data: dict) -> FactoryInventory:
    """Validate an inventory (as written by `dump_inventory`) and return it."""
    w = "inventory"
    if not isinstance(data, dict):
        raise FormatError(f"{w}: expected an object")
    check_no_names(data, w)
    for k in _INV_REQ:
        if k not in data:
            raise FormatError(f"{w}: missing required field '{k}'")
    for k in data:
        if k not in _INV_REQ and k not in _INV_OPT:
            raise FormatError(f"{w}: unknown field '{k}'")
    if data["schema_version"] != INVENTORY_SCHEMA:
        raise FormatError(f"{w}: schema_version must be {INVENTORY_SCHEMA}")
    _enum(data["console"], CONSOLES, w + ".console")
    sysd = data["system"]
    if not isinstance(sysd, dict) or set(sysd) != {"kind", "os", "version", "kernel"}:
        raise FormatError(f"{w}.system: expected kind, os, version, kernel")
    _enum(sysd["kind"], ("factory",), w + ".system.kind")
    _enum(sysd["os"], FACTORY_OS, w + ".system.os")
    for k in ("version", "kernel"):
        if not isinstance(sysd[k], str) or not sysd[k]:
            raise FormatError(f"{w}.system.{k}: expected a non-empty string")
    _enum(data["gpu_variant"], VARIANTS, w + ".gpu_variant")
    for v in data["gpu_variants_seen"]:
        _enum(v, VARIANTS, w + ".gpu_variants_seen")
    if not isinstance(data["libc"], dict):
        raise FormatError(f"{w}.libc: expected an object")
    _enum(data["libc"].get("kind"), LIBC_KINDS, w + ".libc.kind")
    if not isinstance(data["gpu_libs"], list):
        raise FormatError(f"{w}.gpu_libs: expected a list")
    _clock_dict(data["clocks"], w + ".clocks")
    _clock_dict(data["declared_clocks"], w + ".declared_clocks")
    cs = data["clock_sources"]
    if not isinstance(cs, dict) or set(cs) != {"cpu", "gpu", "dram"}:
        raise FormatError(f"{w}.clock_sources: expected cpu, gpu, dram")
    for k, v in cs.items():
        _enum(v, CLOCK_SOURCES, f"{w}.clock_sources.{k}")
    if data["panel_hz"] is not None and (not isinstance(data["panel_hz"], (int, float))
                                         or data["panel_hz"] <= 0):
        raise FormatError(f"{w}.panel_hz: expected a positive number or null")
    _enum(data["panel_hz_source"], PANEL_SOURCES, w + ".panel_hz_source")
    if (data["panel_hz"] is None) != (data["panel_hz_source"] == "none"):
        raise FormatError(f"{w}.panel_hz_source: 'none' exactly when panel_hz is null")
    for key, methods in (("frame_time_methods", FRAME_TIME_METHODS),
                         ("gpu_load_methods", GPU_LOAD_METHODS)):
        m = data[key]
        if not isinstance(m, dict) or set(m) != set(methods):
            raise FormatError(f"{w}.{key}: expected exactly {list(methods)}")
        for k, v in m.items():
            _enum(v, METHOD_STATUSES, f"{w}.{key}.{k}")
    _enum(data["debugfs"], DEBUGFS_STATES, w + ".debugfs")
    _enum(data["tracefs"], DEBUGFS_STATES, w + ".tracefs")
    fields = {k: data[k] for k in _INV_REQ if k != "schema_version"}
    return FactoryInventory(**fields, notes=list(data.get("notes", [])),
                            raw=dict(data.get("raw", {})))


def dump_inventory(path: Path, inv: FactoryInventory) -> None:
    data = inv.to_dict()
    parse_inventory(json.loads(json.dumps(data)))  # never write what the loader refuses
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def load_inventory(path: Path) -> FactoryInventory:
    try:
        return parse_inventory(json.loads(Path(path).read_text(encoding="utf-8")))
    except json.JSONDecodeError as e:
        raise FormatError(f"{path}: invalid JSON: {e}") from e


# ---------------------------------------------------------------------------------------------
# From the answer to the inventory


def _guess_console(kv: dict[str, str]) -> str | None:
    hw = kv.get("cpu_hardware", "").lower()
    rel = kv.get("kernel_release", "")
    if "sun8i" in hw or rel.startswith("3.4"):
        return "ga36"
    if "rockchip" in hw or "rk3326" in hw or rel.startswith("4.4"):
        return "r36s"
    return None


def _guess_os(kv: dict[str, str]) -> tuple[str | None, str]:
    words = " ".join(kv.get(k, "") for k in ("os.NAME", "os.ID", "os.PRETTY_NAME")).lower()
    if "emuelec" in words or kv.get("os.emuelec_config") == "1":
        version = kv.get("os.VERSION") or kv.get("os.release") or kv.get("os.VERSION_ID") or ""
        return "emuelec", f"EmuELEC {version}".strip()
    title = kv.get("os.plymouth_title", "")
    if "arkos" in title.lower() or kv.get("os.arkos_home") == "1":
        return "arkos", title or f"ArkOS on {kv.get('os.PRETTY_NAME', 'unknown base')}"
    return None, kv.get("os.PRETTY_NAME", "")


def _devfreq_pick(groups: dict[str, dict[str, str]], pattern: re.Pattern):
    for ident, attrs in sorted(groups.items()):
        if pattern.search(ident):
            return ident, attrs
    return None, None


def _clk_max(kv: dict[str, str], pattern: re.Pattern) -> float | None:
    vals = [float(v) for k, v in kv.items()
            if k.startswith("clk.") and pattern.search(k[4:]) and v.isdigit()]
    return _to_mhz(max(vals)) if vals else None


def _clocks(kv, devfreq):
    used = dict.fromkeys(CLOCK_KEYS)
    declared = dict.fromkeys(CLOCK_KEYS)
    src = {"cpu": "none", "gpu": "none", "dram": "none"}
    cpu_used = _nums(kv.get("cpu_scaling_max_khz")) or _nums(kv.get("cpu_cpuinfo_max_khz"))
    cpu_decl = (_nums(kv.get("cpu_cpuinfo_max_khz"))
                or _nums(kv.get("cpu_available_khz")) or cpu_used)
    if cpu_used:
        used["cpu_max_mhz"] = _to_mhz(max(cpu_used))
        declared["cpu_max_mhz"] = _to_mhz(max(cpu_decl))
        src["cpu"] = "cpufreq"
    for key, name, pattern, clk_pattern in (
        ("gpu_max_mhz", "gpu", _GPU_DEV, re.compile(r"gpu|mali")),
        ("dram_max_mhz", "dram", _DRAM_DEV, re.compile(r"ddr|dmc|dram")),
    ):
        _, attrs = _devfreq_pick(devfreq, pattern)
        if attrs:
            cap = _nums(attrs.get("max_freq"))
            avail = _nums(attrs.get("available_frequencies"))
            if cap or avail:
                used[key] = _to_mhz(max(cap or avail))
                declared[key] = _to_mhz(max(avail or cap))
                src[name] = "devfreq"
                continue
        if name == "gpu":
            params = [float(v) for k, v in kv.items() if k.startswith("gpu_param.")
                      and re.search(r"freq|clk", k) and v.isdigit() and float(v) > 0]
            if params:
                used[key] = declared[key] = _to_mhz(max(params))
                src[name] = "gpu-param"
                continue
        mhz = _clk_max(kv, clk_pattern)
        if mhz is not None:
            used[key] = declared[key] = mhz
            src[name] = "clk"
    return used, declared, src


def _panel_hz(kv: dict[str, str]):
    # (1) the DRM debugfs summary of the Rockchip VOP: pixel clock and the H/V totals
    for ident in sorted({k.split(".")[1] for k in kv if k.startswith("dri.")}):
        lines = [v for k, v in kv.items() if k.startswith(f"dri.{ident}.summary.")]
        clk = h = v = None
        for line in lines:
            m = re.search(r"\bclk\[(\d+)\]", line)
            if m:
                clk = int(m.group(1)) * 1000
            m = re.match(r"\s*H:\s*(?:\d+\s+){3}(\d+)", line)
            if m:
                h = int(m.group(1))
            m = re.match(r"\s*V:\s*(?:\d+\s+){3}(\d+)", line)
            if m:
                v = int(m.group(1))
        if clk and h and v:
            return round(clk / (h * v), 2), "drm-debugfs"
    # (2) the display interrupt over the inventory window
    rate = _best_display_irq_rate(kv)
    if rate is not None:
        return rate, "vblank-irq"
    # (3) the sunxi display driver reports its own rate
    for k, line in sorted(kv.items()):
        if k.startswith("disp_sys."):
            m = re.search(r"\bfps[:\[]\s*([0-9.]+)", line)
            if m and float(m.group(1)) > 0:
                return float(m.group(1)), "disp-sysfs"
    # (4) the mode name (whole Hz only)
    for k, line in sorted(kv.items()):
        if (k.startswith("drm.") and k.endswith(".modes")) or (k.startswith("fb.")
                                                                and k.endswith("modes")):
            m = re.search(r"\d+x\d+[pi]-?(\d+)", line)
            if m and int(m.group(1)) > 0:
                return float(m.group(1)), "mode"
    return None, "none"


def _irq_snapshot(kv: dict[str, str], tag: str) -> dict[str, tuple[int, str]]:
    out = {}
    for k, v in kv.items():
        if k.startswith(tag + ".") and k != tag + ".uptime":
            count, _, desc = v.partition(" ")
            if count.isdigit():
                out[k[len(tag) + 1:]] = (int(count), desc)
    return out


def _best_display_irq_rate(kv: dict[str, str]) -> float | None:
    try:
        t0, t1 = float(kv["irq0.uptime"]), float(kv["irq1.uptime"])
    except (KeyError, ValueError):
        return None
    if t1 - t0 <= 0:
        return None
    a, b = _irq_snapshot(kv, "irq0"), _irq_snapshot(kv, "irq1")
    for irq, (c0, desc) in sorted(a.items()):
        if irq in b and _DISPLAY_IRQ.search(desc):
            rate = (b[irq][0] - c0) / (t1 - t0)
            if 20 <= rate <= 130:
                return round(rate, 2)
    return None


def _gpu_libs(kv):
    libs = []
    seen_variants: list[str] = []
    for ident, attrs in sorted(_group(kv, "gpu_lib").items(), key=lambda x: int(x[0])):
        name = attrs.get("soname", "")
        for v in ("gbm", "x11", "wayland", "fbdev"):
            if re.search(rf"[-_.]{v}[-_.]", name.lower()) and v not in seen_variants:
                seen_variants.append(v)
        if "link" in attrs:
            continue
        symbols = attrs.get("symbols", "").split()
        libs.append({
            "soname": name,
            "libdir": attrs.get("dir", ""),
            "versions": attrs.get("versions", "").split(),
            "apis": [s for s in symbols if s.startswith("Mali-")],
            "symbols": [s for s in symbols if not s.startswith("Mali-")],
        })
    return libs, seen_variants


def _variant(libs, by_name, kv):
    seen = list(by_name)
    sym_map = {"gbm_create_device": "gbm", "fbdev_window": "fbdev", "XOpenDisplay": "x11",
               "xcb_connect": "x11", "wl_display_connect": "wayland"}
    for lib in libs:
        for s in lib["symbols"]:
            v = sym_map.get(s)
            if v and v not in seen:
                seen.append(v)
    ctx = " ".join(v for k, v in kv.items() if k.endswith(".video_context_driver")).lower()
    running = kv.get("processes", "").split()
    if by_name:
        primary = by_name[0]
    elif "Xorg" in running or "X" in running:
        primary = "x11"
    elif "fbdev" in ctx and "fbdev" in seen:
        primary = "fbdev"
    else:
        primary = next((v for v in ("gbm", "fbdev", "wayland", "x11") if v in seen), "unknown")
    if primary not in seen and primary != "unknown":
        seen.append(primary)
    return primary, seen


def _libc(kv):
    names = [a for _, a in sorted(_group(kv, "libc").items(), key=lambda x: int(x[0]))]
    versions = []
    for a in names:
        m = re.match(r"libc-(\d+\.\d+)\.so$", a.get("soname", ""))
        if m:
            versions.append(m.group(1))
        for sv in a.get("symvers", "").split():
            m = re.match(r"GLIBC_(\d+\.\d+)$", sv)
            if m:
                versions.append(m.group(1))
    if versions:
        best = max(versions, key=lambda s: tuple(int(x) for x in s.split(".")))
        return {"kind": "glibc", "version": best}
    if any(a.get("soname", "").startswith("ld-musl") for a in names):
        return {"kind": "musl", "version": None}
    return {"kind": "unknown", "version": None}


def _gpu_driver(kv):
    module = kv.get("gpu_module")
    loaded = kv.get("gpu_module_loaded")
    versions = []
    for k, v in sorted(kv.items()):
        from_debugfs = k.startswith("gpu_debugfs.") and k.endswith(".version")
        if k == "gpu_module_version" or from_debugfs or k.startswith("gpu_dmesg."):
            versions += _MALI_VERSION.findall(v)
    gpu = next((v for k, v in sorted(kv.items())
                if k.startswith("gpu_dev.") and k.endswith(".gpuinfo")), None)
    if gpu is None:
        apis = [v for k, v in kv.items() if k.endswith(".symbols")]
        m = re.search(r"Mali-[A-Z]?\d+", " ".join(apis))
        gpu = m.group(0) if m else None
    return {
        "module": module,
        "loaded_as": "module" if loaded else ("builtin" if module or gpu else None),
        "version": versions[0] if versions else kv.get("gpu_module_version"),
        "srcversion": kv.get("gpu_module_srcversion"),
        "gpu": gpu,
    }


def _retroarch(kv):
    progs = kv.get("programs", "").split()
    cfgs = _group(kv, "ra")
    present = any(p.startswith("retroarch") for p in progs) or bool(cfgs)

    def flag(key):
        vals = [a.get(key) for a in cfgs.values() if key in a]
        if not vals:
            return None
        return any(v == "true" for v in vals)

    ports = [int(a["network_cmd_port"]) for a in cfgs.values()
             if a.get("network_cmd_port", "").isdigit()]
    return {
        "present": present,
        "configs": len(cfgs),
        "network_cmd_enable": flag("network_cmd_enable"),
        "network_cmd_port": ports[0] if ports else None,
        "fps_show": flag("fps_show"),
        "vsync": flag("video_vsync"),
        "video_drivers": sorted({a["video_driver"] for a in cfgs.values() if "video_driver" in a}),
    }


def _frame_time_methods(kv, debugfs, tracefs, drm_events, retroarch):
    m = {}
    if tracefs == "readable" and "drm_vblank_event" in drm_events:
        enabled = kv.get("trace_enabled.drm_vblank_event") == "1"
        m["drm-vblank-trace"] = "ready" if enabled else "needs-kernel-write"
    elif tracefs == "unreadable":
        m["drm-vblank-trace"] = "needs-root"
    else:
        m["drm-vblank-trace"] = "absent"
    irqs = _irq_snapshot(kv, "irq0")
    if any(_DISPLAY_IRQ.search(d) for _, d in irqs.values()) or any(
            k.startswith("disp_sys.") for k in kv):
        m["interrupts-debugfs"] = "ready"
    elif debugfs == "unreadable":
        m["interrupts-debugfs"] = "needs-root"
    else:
        m["interrupts-debugfs"] = "absent"
    if not retroarch["present"]:
        m["retroarch-status"] = "absent"
    elif retroarch["network_cmd_enable"]:
        m["retroarch-status"] = "ready"
    else:
        m["retroarch-status"] = "needs-menu-option"
    has_screen = kv.get("dev_fb0") == "1" or any(
        k.startswith("drm.") and k.endswith(".status") and v == "connected" for k, v in kv.items())
    m["overlay-capture"] = "ready" if has_screen else "absent"
    return m


def _gpu_load_methods(kv, debugfs, devfreq, drm_driver):
    m = {}
    k = _kernel_tuple(kv.get("kernel_release", ""))
    m["fdinfo"] = "ready" if k >= (5, 19) and drm_driver in ("panfrost", "lima") else "absent"
    _, attrs = _devfreq_pick(devfreq, _GPU_DEV)
    load = (attrs or {}).get("load")
    if load is None:
        m["devfreq"] = "absent"
    elif load == "unreadable":
        m["devfreq"] = "needs-root"
    else:
        m["devfreq"] = "ready"
    util = [k2 for k2 in kv if re.match(r"gpu_debugfs\.[^.]+\.entries$", k2)
            and "utiliz" in kv[k2]]
    util_sysfs = [k2 for k2 in kv if re.match(r"gpu_dev\..+\.(utilisation|utilization)$", k2)]
    if util or any(kv[k2] != "unreadable" for k2 in util_sysfs):
        m["debugfs"] = "ready"
    elif debugfs == "unreadable" and kv.get("gpu_module"):
        m["debugfs"] = "needs-root"
    elif util_sysfs:
        m["debugfs"] = "needs-root"
    else:
        m["debugfs"] = "absent"
    m["none"] = "ready"
    return m


def _network(kv):
    ifs = []
    for ident, attrs in sorted(_group(kv, "net").items()):
        ifs.append({"if": ident, "wireless": attrs.get("wireless") == "1",
                    "up": attrs.get("operstate") == "up"})
    gadget = bool(kv.get("usb_udc")) or bool(kv.get("usb_gadget_configfs")) or any(
        k.startswith("usb_gadget_module.") for k in kv)
    return {"interfaces": ifs, "usb_gadget": gadget}


def _energy(kv):
    bats = [a for a in _group(kv, "psu").values() if a.get("type") == "Battery"]
    b = bats[0] if bats else {}
    return {"battery": bool(bats), "current": "current_now" in b,
            "voltage": "voltage_now" in b, "power": "power_now" in b}


def _safe_raw(kv: dict[str, str]) -> tuple[dict[str, str], int]:
    raw, dropped = {}, 0
    for k, v in kv.items():
        try:
            check_no_names({"v": v})
        except FormatError:
            dropped += 1
            continue
        raw[k] = v
    return raw, dropped


def build_inventory(kv: dict[str, str], console: str | None = None,
                    factory_os: str | None = None) -> FactoryInventory:
    """The inventory from the script's key=value answer."""
    guessed_console = _guess_console(kv)
    console = console or guessed_console
    if console not in CONSOLES:
        raise FactoryError("cannot tell the console from the answer; pass --console")
    if guessed_console and guessed_console != console:
        raise FactoryError(f"the answer looks like the {guessed_console.upper()}, "
                           f"not the {console.upper()}")
    gos, version = _guess_os(kv)
    factory_os = factory_os or gos
    if factory_os not in FACTORY_OS:
        raise FactoryError("cannot tell the factory system from the answer; pass --os")
    devfreq = _group(kv, "devfreq")
    used, declared, sources = _clocks(kv, devfreq)
    panel, panel_src = _panel_hz(kv)
    libs, by_name = _gpu_libs(kv)
    variant, seen = _variant(libs, by_name, kv)
    debugfs = _enum(kv.get("debugfs", "absent"), DEBUGFS_STATES, "answer.debugfs")
    tracefs = _enum(kv.get("tracefs", "absent"), DEBUGFS_STATES, "answer.tracefs")
    drm_events = kv.get("trace_drm_events", "").split()
    retroarch = _retroarch(kv)
    drm_driver = next((v for k, v in kv.items() if re.match(r"drm\.card\d+\.driver$", k)), "")
    notes = []
    if debugfs == "unreadable":
        notes.append("debugfs is mounted but the ssh user cannot read it (not root): GPU "
                     "debugfs, clocks and the DRM summary are missing")
    if "drm_vblank_event" in drm_events and kv.get("trace_enabled.drm_vblank_event") != "1":
        notes.append("tracefs has drm_vblank_event, switched off: per-frame timestamps need "
                     "a kernel switch (not done by the collector; user decision)")
    if not kv.get("tmpfs"):
        notes.append("no tmpfs among /dev/shm, /run, /tmp: only the live transport is possible")
    raw, dropped = _safe_raw(kv)
    if dropped:
        notes.append(f"{dropped} answer lines left out of raw (they looked like a path)")
    inv = FactoryInventory(
        console=console,
        system={"kind": "factory", "os": factory_os, "version": version or factory_os,
                "kernel": kv.get("kernel_release", "unknown")},
        kernel_build=kv.get("kernel_build", ""),
        gpu_driver=_gpu_driver(kv),
        gpu_libs=libs,
        gpu_variant=variant,
        gpu_variants_seen=seen,
        libc=_libc(kv),
        clocks=used,
        declared_clocks=declared,
        clock_sources=sources,
        panel_hz=panel,
        panel_hz_source=panel_src,
        network=_network(kv),
        frame_time_methods=_frame_time_methods(kv, debugfs, tracefs, drm_events, retroarch),
        gpu_load_methods=_gpu_load_methods(kv, debugfs, devfreq, drm_driver),
        energy=_energy(kv),
        debugfs=debugfs,
        tracefs=tracefs,
        trace_drm_events=drm_events,
        tmpfs=kv.get("tmpfs", "").split(),
        retroarch=retroarch,
        processes=kv.get("processes", "").split(),
        notes=notes,
        raw=raw,
    )
    return parse_inventory(json.loads(json.dumps(inv.to_dict())))


# ---------------------------------------------------------------------------------------------
# Samples (sample / start + fetch)


@dataclass
class Sample:
    t: float
    cpu: dict = field(default_factory=dict)  # "cpu0" -> (busy, total) jiffies
    irq: dict = field(default_factory=dict)  # irq -> (count, desc)
    cpufreq_khz: int | None = None
    devfreq: dict = field(default_factory=dict)  # dev -> cur freq
    devload: dict = field(default_factory=dict)  # dev -> raw load text
    gpuutil: dict = field(default_factory=dict)  # source -> raw text
    disp: list = field(default_factory=list)
    battery: dict | None = None  # {"current", "voltage", "power", "status", "capacity"}
    temps: dict = field(default_factory=dict)


def _int_or_none(s: str):
    try:
        return int(s)
    except ValueError:
        return None


def parse_samples(text: str) -> list[Sample]:
    """The per-second blocks of `sample`/`fetch`; refuses a run that did not end."""
    samples: list[Sample] = []
    ended = False
    for line in text.splitlines():
        head, _, rest = line.partition(" ")
        if head == "s":
            samples.append(Sample(t=float(rest)))
            continue
        if head == "end":
            ended = True
            continue
        if head == "state" and rest == "running":
            raise FactoryError("the detached run has not ended yet; fetch again later")
        if not samples:
            continue
        s = samples[-1]
        parts = rest.split()
        if head == "stat" and parts and parts[0].startswith("cpu") and parts[0] != "cpu":
            vals = [int(x) for x in parts[1:] if x.isdigit()]
            idle = vals[3] + (vals[4] if len(vals) > 4 else 0)
            s.cpu[parts[0]] = (sum(vals) - idle, sum(vals))
        elif head == "irq" and len(parts) >= 2 and parts[1].isdigit():
            s.irq[parts[0]] = (int(parts[1]), " ".join(parts[2:]))
        elif head == "cpufreq" and parts:
            s.cpufreq_khz = _int_or_none(parts[0])
        elif head == "devfreq" and len(parts) == 2:
            s.devfreq[parts[0]] = _int_or_none(parts[1])
        elif head == "devload" and len(parts) >= 2:
            s.devload[parts[0]] = parts[1]
        elif head == "gpuutil" and len(parts) >= 2:
            s.gpuutil[parts[0]] = " ".join(parts[1:])
        elif head == "disp":
            s.disp.append(rest.strip())
        elif head == "bat" and len(parts) >= 5:
            s.battery = {"current": _int_or_none(parts[0]), "voltage": _int_or_none(parts[1]),
                         "power": _int_or_none(parts[2]), "status": parts[3],
                         "capacity": _int_or_none(parts[4])}
        elif head == "temp" and len(parts) == 2:
            s.temps[parts[0]] = _int_or_none(parts[1])
    if not ended:
        raise FactoryError("the sample stream is truncated (no end marker)")
    if len(samples) < 2:
        raise FactoryError("need at least two samples")
    return samples


def irq_rates(samples: list[Sample], irq: str) -> list[float]:
    """Per-interval rate (per second) of one interrupt line."""
    out = []
    for a, b in zip(samples, samples[1:]):
        dt = b.t - a.t
        if irq in a.irq and irq in b.irq and dt > 0:
            out.append(round((b.irq[irq][0] - a.irq[irq][0]) / dt, 3))
    return out


def cpu_load_pct(samples: list[Sample]) -> list[float]:
    """Mean load of each core over the whole run, in core order."""
    first, last = samples[0].cpu, samples[-1].cpu
    out = []
    for core in sorted(first, key=lambda c: int(c[3:])):
        if core not in last:
            continue
        busy = last[core][0] - first[core][0]
        total = last[core][1] - first[core][1]
        out.append(round(100.0 * busy / total, 2) if total > 0 else 0.0)
    return out


def mean_power_mw(samples: list[Sample]) -> float | None:
    """Mean battery power while discharging (power_now, else current x voltage), in mW."""
    vals = []
    for s in samples:
        b = s.battery
        if not b or b["status"] != "Discharging":
            continue
        if b["power"] is not None:
            vals.append(abs(b["power"]) / 1000.0)  # uW
        elif b["current"] is not None and b["voltage"] is not None:
            vals.append(abs(b["current"]) * b["voltage"] / 1e9)  # uA x uV
    return round(sum(vals) / len(vals), 1) if vals else None


def gpu_load_pct(samples: list[Sample]) -> float | None:
    """Mean GPU load: the devfreq `load` ("37@400000000Hz", percent) first, else a driver
    counter (the Utgard debugfs `utilization_*` counts out of 256, the others in percent)."""
    vals = []
    for s in samples:
        sources = [(k, v, 100.0) for k, v in sorted(s.devload.items())]
        sources += [(k, v, 256.0 if k.startswith("utilization") else 100.0)
                    for k, v in sorted(s.gpuutil.items())]
        for _, text, scale in sources:
            m = re.match(r"\s*(\d+(?:\.\d+)?)", text)
            if m:
                vals.append(100.0 * float(m.group(1)) / scale)
                break
    if not vals:
        return None
    return round(sum(vals) / len(vals), 2)


# ---------------------------------------------------------------------------------------------
# ssh


Runner = Callable[[list[str], bytes, float], tuple[int, bytes, bytes]]


def _subprocess_runner(argv: list[str], data: bytes, timeout: float) -> tuple[int, bytes, bytes]:
    try:
        r = subprocess.run(argv, input=data, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired as e:
        raise FactoryError(f"the factory console did not answer in {timeout:.0f} s") from e
    return r.returncode, r.stdout, r.stderr


def ssh_argv(target: str, remote: str) -> list[str]:
    """ssh to `[user@]host[:port]` with the options of `lume push`, minus BatchMode (the
    factory systems ask for a password, typed on the terminal) and minus the shared channel
    (that one identifies Lume consoles by boot id)."""
    from lume_tool.push import Remote

    user, _, hostport = target.rpartition("@")
    plain = Remote(hostport).plain_base
    opts: list[str] = []
    it = iter(plain[1:-1])
    for a in it:
        if a == "-o":
            o = next(it)
            if o != "BatchMode=yes":
                opts += ["-o", o]
        else:
            opts.append(a)
    host = plain[-1].split("@", 1)[1]
    return ["ssh", *opts, f"{user or 'root'}@{host}", remote]


def default_target(factory_os: str, host: str) -> str:
    return f"{FACTORY_USER.get(factory_os, 'root')}@{host}"


class FactoryConsole:
    """The factory console over ssh; every call sends the whole script on stdin."""

    def __init__(self, target: str, runner: Runner | None = None, script: Path = SCRIPT):
        self.target = target
        self.runner = runner or _subprocess_runner
        self.script = Path(script).read_bytes()

    def call(self, *args: str, timeout: float = 120) -> str:
        remote = "sh -s -- " + " ".join(args)
        rc, out, err = self.runner(ssh_argv(self.target, remote), self.script, timeout)
        text = out.decode(errors="replace")
        if rc == 255:
            raise FactoryError(f"ssh to {self.target} failed: "
                               f"{err.decode(errors='replace').strip() or 'no answer'}")
        if rc != 0:
            msg = err.decode(errors="replace").strip()
            raise FactoryError(f"the collector failed ({rc}): {msg or text.strip()}")
        return text

    def inventory(self, irq_window: int = DEFAULT_IRQ_WINDOW, console: str | None = None,
                  factory_os: str | None = None) -> FactoryInventory:
        text = self.call("inventory", str(int(irq_window)), timeout=irq_window + SSH_TIMEOUT_SLACK)
        return build_inventory(parse_kv(text), console=console, factory_os=factory_os)

    def sample(self, seconds: int) -> list[Sample]:
        return parse_samples(self.call("sample", str(int(seconds)),
                                       timeout=seconds + SSH_TIMEOUT_SLACK))

    def start(self, seconds: int, tag: str) -> None:
        _check_tag(tag)
        self.call("start", str(int(seconds)), tag)

    def fetch(self, tag: str) -> list[Sample]:
        _check_tag(tag)
        return parse_samples(self.call("fetch", tag))

    def clean(self, tag: str) -> None:
        _check_tag(tag)
        self.call("clean", tag)


def _check_tag(tag: str) -> None:
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,32}", tag or ""):
        raise FactoryError("the tag must be 1-32 letters, digits, - or _")


# ---------------------------------------------------------------------------------------------
# CLI (`lume factory ...`)


def summary_lines(inv: FactoryInventory) -> list[str]:
    c = inv.clocks
    d = inv.declared_clocks

    def mhz(v):
        return "-" if v is None else f"{v:g} MHz"

    lines = [
        f"{inv.console.upper()} {inv.system['version']} (kernel {inv.system['kernel']})",
        f"GPU: {inv.gpu_driver.get('gpu') or '?'}, module {inv.gpu_driver.get('module') or '?'}"
        f" ({inv.gpu_driver.get('loaded_as') or '?'}), version "
        f"{inv.gpu_driver.get('version') or '?'}; variant {inv.gpu_variant}",
        "GPU libs: " + (", ".join(f"{lib['soname']} {' '.join(lib['versions'])}".strip()
                                  for lib in inv.gpu_libs) or "none"),
        f"libc: {inv.libc['kind']} {inv.libc.get('version') or ''}".rstrip(),
        f"clocks in use: CPU {mhz(c['cpu_max_mhz'])}, GPU {mhz(c['gpu_max_mhz'])}, "
        f"DRAM {mhz(c['dram_max_mhz'])} (sources {inv.clock_sources['cpu']}/"
        f"{inv.clock_sources['gpu']}/{inv.clock_sources['dram']})",
        f"declared: CPU {mhz(d['cpu_max_mhz'])}, GPU {mhz(d['gpu_max_mhz'])}, "
        f"DRAM {mhz(d['dram_max_mhz'])}",
        f"panel: {inv.panel_hz if inv.panel_hz is not None else '?'} Hz ({inv.panel_hz_source})",
        "network: " + (", ".join(f"{i['if']}{' (wifi)' if i['wireless'] else ''}"
                                 f"{' up' if i['up'] else ' down'}"
                                 for i in inv.network["interfaces"]) or "none")
        + (", USB gadget" if inv.network["usb_gadget"] else ""),
        "frame time: " + ", ".join(f"{k} {v}" for k, v in inv.frame_time_methods.items()),
        "GPU load: " + ", ".join(f"{k} {v}" for k, v in inv.gpu_load_methods.items()),
        f"debugfs {inv.debugfs}, tracefs {inv.tracefs}, tmpfs: {' '.join(inv.tmpfs) or 'none'}",
    ]
    lines += [f"note: {n}" for n in inv.notes]
    return lines


def main_factory(args, console_factory=FactoryConsole, out_dir: Path | None = None) -> int:
    """`lume factory inventory|sample|start|fetch|clean`."""
    import sys
    import time

    from lume_tool.paths import REPO_ROOT

    try:
        fc = console_factory(args.target)
        if args.factory_command == "inventory":
            inv = fc.inventory(args.irq_window, console=args.console, factory_os=args.os)
            for line in summary_lines(inv):
                print(line)
            dest = args.out or (out_dir or REPO_ROOT / "var" / "lume-gpu" / "factory") / (
                f"{inv.console}-{inv.system['os']}-inventory-"
                f"{time.strftime('%Y%m%d-%H%M%S')}.json")
            dump_inventory(dest, inv)
            print(f"saved {dest}")
            return 0
        if args.factory_command == "sample":
            samples = fc.sample(args.seconds)
        elif args.factory_command == "start":
            fc.start(args.seconds, args.tag)
            print(f"started '{args.tag}' on the console ({args.seconds} s, tmpfs only); "
                  f"`lume factory fetch {args.target} {args.tag}` when it ends")
            return 0
        elif args.factory_command == "fetch":
            samples = fc.fetch(args.tag)
        else:
            fc.clean(args.tag)
            print(f"removed '{args.tag}' from the console's tmpfs")
            return 0
        print(f"{len(samples)} samples over {samples[-1].t - samples[0].t:.1f} s")
        print(f"CPU load per core: {cpu_load_pct(samples)}")
        print(f"GPU load: {gpu_load_pct(samples)}")
        print(f"mean power: {mean_power_mw(samples)} mW")
        for irq, (_, desc) in sorted(samples[0].irq.items()):
            rates = irq_rates(samples, irq)
            if rates:
                print(f"irq {irq} ({desc}): {sum(rates) / len(rates):.2f}/s")
        return 0
    except (FactoryError, FormatError, OSError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1


def add_parser(sub) -> None:
    """The `factory` subcommand (kept here so cli.py only gains two lines)."""
    from lume_tool.bench_formats import CONSOLES as _C, FACTORY_OS as _O

    f = sub.add_parser("factory", help="read-only inventory and counters of a factory system "
                                       "(EmuELEC/ArkOS) over ssh; nothing is written to its card")
    fs = f.add_subparsers(dest="factory_command", required=True, metavar="<action>")
    inv = fs.add_parser("inventory", help="kernel, GPU driver and libs, clocks, panel, "
                                          "network and measuring methods (JSON in var/)")
    inv.add_argument("--irq-window", type=int, default=DEFAULT_IRQ_WINDOW, metavar="S",
                     help="seconds between two reads of /proc/interrupts (0: one read)")
    inv.add_argument("--console", choices=_C, help="refuse if the answer is the other console")
    inv.add_argument("--os", choices=_O, help="the factory system, when it cannot be told")
    inv.add_argument("--out", type=Path, metavar="FILE", help="where to save the JSON")
    sp = fs.add_parser("sample", help="per-second counters for S seconds over the connection")
    st = fs.add_parser("start", help="the same counters, detached, into a tmpfs file")
    fe = fs.add_parser("fetch", help="read a detached run and remove its tmpfs file")
    cl = fs.add_parser("clean", help="stop a detached run and remove its tmpfs file")
    for p in (inv, sp, st, fe, cl):
        p.add_argument("target", help="[user@]host[:port] of the factory console "
                                      "(ArkOS: ark@<ip>, EmuELEC: root@<ip>)")
    for p in (sp, st):
        p.add_argument("seconds", type=int)
    for p in (st, fe, cl):
        p.add_argument("tag", help="letters, digits, - or _ (names the tmpfs file)")
