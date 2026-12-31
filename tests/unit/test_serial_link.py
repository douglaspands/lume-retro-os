"""The shared serial cable of the cores (neogeo-pocket-core 4.1, D4): the module compiles with
warnings as errors, its bench passes (tools/serial-link-harness), and every core that carries the
module in a patch carries it byte for byte."""

import re
import shutil
import subprocess
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT

SHARED = REPO_ROOT / "aports/_lume_shared/serial-link"
BENCH = REPO_ROOT / "tools/serial-link-harness/seriallink.c"
NAMES = ("lume_serial_link.h", "lume_serial_link.c")
CC = shutil.which("cc") or shutil.which("gcc")
WARN = ["-Wall", "-Wextra", "-Wshadow", "-Werror"]


def carried(patch: str) -> dict[str, str]:
    """The files of the module a git patch creates: name -> contents."""
    found = {}
    for part in re.split(r"^diff --git ", patch, flags=re.M)[1:]:
        name = part.split("\n", 1)[0].rsplit("/", 1)[-1]
        if name not in NAMES:
            continue
        assert "\nnew file mode " in part, f"{name}: a patch adds the module whole"
        head = re.search(r"^@@ -0,0 \+1(?:,(\d+))? @@.*\n", part, re.M)
        assert head, name
        lines = part[head.end():].split("\n")[: int(head.group(1) or 1)]
        assert all(line.startswith("+") for line in lines), name
        found[name] = "".join(line[1:] + "\n" for line in lines)
    return found


def new_file_patch(name: str, text: str) -> str:
    lines = text.splitlines()
    return (f"From 0\n---\ndiff --git a/mednafen/{name} b/mednafen/{name}\nnew file mode 100644\n"
            f"index 0000000..1111111\n--- /dev/null\n+++ b/mednafen/{name}\n@@ -0,0 +1,{len(lines)} @@\n"
            + "".join(f"+{line}\n" for line in lines) + "-- \n2.56.1\n")


def test_the_copy_check_reads_a_patch():
    for name in NAMES:
        text = (SHARED / name).read_text()
        assert carried(new_file_patch(name, text)) == {name: text}
        assert carried(new_file_patch(name, text.replace("LSL_QUEUE", "LSL_QUEUES", 1))) != {name: text}


def test_every_copy_in_a_patch_is_the_source():
    source = {name: (SHARED / name).read_text() for name in NAMES}
    for patch in sorted((REPO_ROOT / "aports").rglob("*.patch")):
        if patch.relative_to(REPO_ROOT / "aports").parts[1] == "src":  # a build in progress makes and removes it
            continue
        text = patch.read_text(encoding="utf-8", errors="replace")
        if "lume_serial_link" not in text:
            continue
        for name, body in carried(text).items():
            assert body == source[name], f"{patch.relative_to(REPO_ROOT)}: {name} is not the source"


@pytest.mark.skipif(CC is None, reason="no C compiler")
def test_the_module_is_plain_c99(tmp_path):
    r = subprocess.run([CC, "-std=c99", "-pedantic", "-O2", *WARN, "-c", "-o", str(tmp_path / "m.o"),
                        str(SHARED / "lume_serial_link.c")], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr


@pytest.mark.skipif(CC is None, reason="no C compiler")
def test_the_bench_passes(tmp_path):
    bench: Path = tmp_path / "seriallink"
    r = subprocess.run([CC, "-std=gnu11", "-O2", *WARN, f"-I{SHARED}", "-o", str(bench), str(BENCH),
                        str(SHARED / "lume_serial_link.c")], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr
    r = subprocess.run([str(bench), str(tmp_path / "run")], capture_output=True, text=True, timeout=150)
    assert r.returncode == 0, "\n".join(line for line in r.stderr.splitlines() if "FAILED" in line)
    assert "seriallink: all checks passed" in r.stderr
