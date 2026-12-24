"""launcher-adjustments 5.2: the boot's progress comes only from the kernel log lines the
boot already writes (nothing new on the boot path, P-58).

The splash (task 11.2) reads /dev/kmsg and lume-core's progress.rs maps those lines to the four
boot steps (BOOT_MARKS, BOOT_FATAL). These tests keep the two sides together: every marker is
still written by the boot, in the order of the steps, and the boot path has no new process
for the progress (the initramfs and the boot services never call it)."""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROGRESS_RS = ROOT / "lume/lume-core/src/progress.rs"
INIT = ROOT / "initramfs/init"
SLOTS = ROOT / "initramfs/lib/slots.sh"
SESSION = ROOT / "aports/lume-core/files/usr/libexec/lume/session"
LIBEXEC = ROOT / "aports/lume-core/files/usr/libexec/lume"


def boot_marks():
    src = PROGRESS_RS.read_text()
    table = re.search(r"pub const BOOT_MARKS: \[\(&str, u32\); 4\] = \[(.*?)\];", src, re.S).group(1)
    return [(m, int(n)) for m, n in re.findall(r'\("([^"]*)", (\d)\)', table)]


def boot_fatal():
    src = PROGRESS_RS.read_text()
    table = re.search(r"pub const BOOT_FATAL: \[&str; 2\] = \[(.*?)\];", src, re.S).group(1)
    return re.findall(r'"([^"]*)"', table)


def test_the_four_steps_have_a_marker_each():
    marks = boot_marks()
    assert [n for _, n in marks] == [1, 2, 3, 4]


def test_every_marker_is_a_line_the_boot_already_writes():
    # where each one is written today: init (log), slots.sh (log), init (log), session (kmsg)
    writers = {1: (INIT, "log"), 2: (SLOTS, "log"), 3: (INIT, "log"), 4: (SESSION, "kmsg")}
    for mark, n in boot_marks():
        path, fn = writers[n]
        text = path.read_text()
        assert re.search(rf'^\s*{fn} "{re.escape(mark)}', text, re.M), f"{mark!r} not written by {path.name}"


def test_the_initramfs_markers_come_in_the_order_of_the_steps():
    init = INIT.read_text()
    console = init.index('log "console: ')
    disk = init.index('log "boot disk at ')
    root = init.index('mount_root "$BOARD"')
    roms = init.index('log "ROMS mounted at ')
    assert console < disk < root < roms
    # 16.5: each step is the phase its text names, and the card (the language of the splash
    # text) can be read from "boot disk at", which is no longer a step
    assert [m for m, _ in boot_marks()] == ["console: ", "root: ", "ROMS mounted at ", "frontend started: "]


def test_fatal_markers_are_written_by_the_boot():
    shell, given_up = boot_fatal()
    assert f'log "{shell}' in INIT.read_text()
    assert f'kmsg "{given_up}' in SESSION.read_text()


def test_initramfs_log_writes_the_kernel_log():
    # the splash reads /dev/kmsg: the initramfs log must keep writing there
    storage = (ROOT / "initramfs/lib/storage.sh").read_text()
    assert "KMSG=${KMSG:-/dev/kmsg}" in storage
    assert re.search(r'^klog\(\) \{.*\n.*echo "<\$1>lume: \$2" > "\$KMSG"', storage, re.M)
    assert re.search(r'^log\(\) \{\n\tcase "\$\*" in\n\tERROR:\*\) klog 3 "\$\*" ;;\n\t\*\) klog 5 "\$\*" ;;', storage, re.M)


def test_no_progress_call_on_the_boot_path():
    boot_path = [INIT, *sorted((ROOT / "initramfs/lib").glob("*.sh")),
                 LIBEXEC / "rc-tee", LIBEXEC / "bootlog", LIBEXEC / "logd"]
    for p in boot_path:
        assert "progress" not in p.read_text(), p


def test_the_session_start_has_no_new_command_for_the_progress_folder():
    s = SESSION.read_text()
    start = s[s.index('[ -n "${SESSION_LIB:-}" ] && return 0'):s.index("\nwhile :; do")]
    assert start.count("PROGRESS_DIR") == 2
    assert 'mkdir -p /run/user/1000 "$PROGRESS_DIR"' in start
    assert 'chown game:game /run/user/1000 "$PROGRESS_DIR"' in start
    assert "progress " not in start.replace("progress folder", "")


def test_lib_progress_skips_without_folder_before_any_process():
    lib = (LIBEXEC / "lib.sh").read_text()
    body = lib[lib.index("_progress_write() {"):]
    body = body[:body.index("\n}\n")]
    # the folder test and the builtin clock come before the first external command (mv)
    assert body.index('[ -d "$d" ] || return 0') < body.index("uptime_cs") < body.index("mv -f")
