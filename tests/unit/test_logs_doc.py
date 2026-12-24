"""docs/LOGS.md describes what lume-logd writes (task 5.8), and the logs are in English."""

import re

from lume_tool.paths import REPO_ROOT

LIBEXEC = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume"  # lume-core fragment
SAVES_LIBEXEC = REPO_ROOT / "aports/lume-saves/files/usr/libexec/lume"  # lume-saves fragment
DIAG_LIBEXEC = REPO_ROOT / "aports/lume-diag/files/usr/libexec/lume"  # lume-diag fragment
LOGD = (LIBEXEC / "logd").read_text()
LOGS_SH = (LIBEXEC / "logs.sh").read_text()
DOC = (REPO_ROOT / "docs/LOGS.md").read_text()
# Scripts that record events
EVENT_SOURCES = LOGD + LOGS_SH + (LIBEXEC / "bootlog").read_text() + (LIBEXEC / "session").read_text()


def _section(title: str) -> str:
    return DOC.split(f"## `{title}", 1)[1].split("\n## ", 1)[0]


def _header_columns() -> list[str]:
    """Columns of the header built in discover() (variables as patterns)."""
    body = re.search(r"discover\(\) \{(.*?)\n\}", LOGD, re.S).group(1)
    cols: list[str] = []
    for fmt in re.findall(r"printf '([^']*)'", body):
        for col in fmt.replace("\\n", "").split(","):
            col = col.replace("%s", "<x>")
            if col:
                cols.append(col)
    return cols


def test_header_matches_doc():
    cols = _header_columns()
    assert cols[:2] == ["time", "uptime_s"]
    doc_cols = re.findall(r"^\| `([^`]+)` \|", _section("metrics/"), re.M)
    # the doc (in Portuguese) names the placeholders
    patterns = {"temp_<x>_c": "temp_<zona>_c", "freq_<x>_mhz": "freq_<política>_mhz",
                "cpu<x>_pct": "cpu<N>_pct"}
    expected = [patterns.get(c, c) for c in cols]
    assert expected == doc_cols


def test_event_categories_documented():
    used = set(re.findall(r"\bevent ([a-z]+) [A-Z]+\b", EVENT_SOURCES))
    doc = set(re.findall(r"^\| `([a-z]+)` \|", _section("events.log"), re.M))
    assert used, "no events found"
    assert used <= doc, f"undocumented categories: {used - doc}"


def test_event_results_are_ok_or_fail():
    results = set(re.findall(r"\bevent [a-z]+ ([A-Z]+)\b", EVENT_SOURCES))
    assert results == {"OK", "FAIL"}


def test_frontend_states_documented():
    states = set(re.findall(r"FE_STATE=([a-z_]+)", LOGD))
    row = re.search(r"^\| `frontend` \|(.*)$", _section("metrics/"), re.M).group(1)
    assert states and states <= set(re.findall(r"`([a-z_]+)`", row)), states


def test_log_text_is_english():
    """No accents in event messages, in the CSV header or in the default logs.conf."""
    lines = [line for line in EVENT_SOURCES.splitlines() if re.search(r"\bevent [a-z]+ [A-Z]+ ", line)]
    lines += re.findall(r"printf '([^']*)'", LOGD)
    lines += re.search(r"LOGS_CONF_DEFAULT='(.*?)'", LOGS_SH, re.S).group(1).splitlines()
    accented = [line for line in lines if re.search(r"[À-ÿ]", line.replace("°C", ""))]
    assert not accented, accented


def test_trace_documented_and_bounded():
    body = re.search(r"trace_sample\(\) \{(.*?)\n\}", LOGD, re.S).group(1)
    section = _section("trace/")
    for field in ("fe", "pid", "st", "utime", "stime", "threads", "dri_fds", "gpu_mhz", "vblank", "pcm", "tasks"):
        assert f"{field}=" in body, field
        assert f"`{field}`" in section, field
    # on the card and in RAM the trace has a cap, it is rotated, and the total cap drops it
    assert "TRACE_MAX_BYTES=2097152" in LOGS_SH and "2 MiB" in DOC
    assert re.search(r'LOG_TYPES="[^"]*\btrace\b', LOGS_SH)
    assert '_drop_oldest "$LOGS_DIR/trace"' in LOGS_SH
    assert "trace/boot-<n>" in DOC
    # the RetroArch log in RAM (32 MiB overlay) is trimmed too
    assert "FRONTEND_RAM_MAX_BYTES=8388608" in LOGS_SH and "8 MiB" in DOC


def test_freeze_is_flushed_at_once():
    """A frozen console is switched off by hand: the evidence cannot wait for the 60 s flush."""
    body = re.search(r"trace_sample\(\) \{(.*?)\n\}", LOGD, re.S).group(1)
    assert re.search(r'NOANS" -gt 0 \]; then\s+logs_flush', body)
    assert "event frontend FAIL" in body and "event frontend OK" in body


def test_menu_language_choice_survives_builds():
    # the build language only seeds a new card; the user's menu choice is never rewritten
    persist = (SAVES_LIBEXEC / "persist").read_text()
    assert "lang_sync" not in persist and "user_language" not in persist
    doc = (REPO_ROOT / "docs/FRONTEND.md").read_text()
    assert "system/etc/language" not in doc
    assert "nem por um build com outro idioma" in doc


def test_single_card_logs_documented():
    # r36s-single-card (task 7.2): both consoles share ROMS/logs/ and each log names its console
    bootlog = (LIBEXEC / "bootlog").read_text()
    assert 'echo "== console: $(board)"' in bootlog and "`== console: r36s`" in DOC
    assert 'event boot OK "started: $(board) ' in LOGD and "boot OK started: <console>" in DOC
    assert "numeração dos boots é uma só" in DOC
    assert 'kv board "$(board)"' in (DIAG_LIBEXEC / "hwinfo").read_text() and "o campo `board`" in DOC


def test_boot_step_marks_are_written_and_documented():
    """fast-boot 1.1: each step of `== boot steps` has its line written by the boot and a row in
    the doc; tests/logs/test_bootlog.sh runs the script itself."""
    bootlog = (LIBEXEC / "bootlog").read_text()
    section = DOC.split("## Tempos do boot", 1)[1].split("\n## ", 1)[0]
    steps = re.search(r'split\("([a-z -]+)", step', bootlog).group(1).split()
    assert steps == ["initramfs", "root", "roms", "services", "frontend", "first-frame"]
    assert re.findall(r"^\| `([a-z-]+)` \|", section, re.M) == steps
    for text in ("== boot steps (seconds from the kernel start)", ", no first frame"):
        assert text in bootlog and text in section
    assert "s from kernel, first frame in " in section
    # the lines that mark a step, as their writers have them
    init = (REPO_ROOT / "initramfs/init").read_text()
    slots = (REPO_ROOT / "initramfs/lib/slots.sh").read_text()
    assert slots.count('log "root: ') == 2 and "] lume: root: /".replace("]", r"\]") in bootlog
    assert 'log "ROMS mounted at ' in init and r"\] lume: ROMS mounted at /" in bootlog
    assert "lume: services starting (OpenRC)" in (LIBEXEC / "rc-tee").read_text()
    assert r"\] lume: services starting/" in bootlog
    assert 'kmsg "frontend started: $FRONTEND"' in (LIBEXEC / "session").read_text()
    # the file the launcher leaves: the same name on both sides
    paths = (REPO_ROOT / "lume/lume-core/src/paths.rs").read_text()
    assert 'Channel::runtime("boot-first-frame")' in paths
    assert "/run/user/1000/lume/boot-first-frame" in bootlog and "/run/user/1000/lume/boot-first-frame" in section


def test_conf_defaults_documented():
    # lines of LOGS_CONF_DEFAULT (the last one closes the string with ')
    defaults = dict(re.findall(r"^([a-z_]+)=([0-9]+)'?$", LOGS_SH, re.M))
    assert defaults == {"enable": "1", "interval": "5", "flush": "60",
                        "keep_boots": "30", "max_mb": "64"}
    for k, v in defaults.items():
        assert f"| `{k}` | `{v}` |" in DOC, k
