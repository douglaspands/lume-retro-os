"""No test deletes a save: what a run finds or leaves in the save folders is kept.

The user may play and save while a test runs, and a test cannot tell that file from its own. Three rules:
- a test that sends its saves to RAM leaves every new file of the card where it is (report_new);
- any other test moves what appeared to KEPT, on the same card, and says so (keep_files, keep_folder);
- the saves written to RAM are copied to the PC before the folder goes away (fetch_ram).
"""
from __future__ import annotations

import shlex
import subprocess
import time
from collections.abc import Callable
from pathlib import Path

KEPT = "/storage/system/tests-kept"


def stamp() -> str:
    return time.strftime("%Y%m%d-%H%M%S")


def keep_folder(path: str, when: str) -> str:
    """The command that moves /storage/<kind>/<system> to KEPT, if it is there and has a file."""
    target = f"{KEPT}/{when}{path.removeprefix('/storage')}"
    return (f"if [ -d {path} ] ; then if [ -n \"$(find {path} -type f | head -n 1)\" ] ; then "
            f"mkdir -p {target.rsplit('/', 1)[0]} && mv {path} {target} ; else rmdir {path} ; fi ; fi")


def keep_files(files: list[str], when: str) -> str:
    """The command that moves these files of /storage to KEPT, each with its folders."""
    out = []
    for f in files:
        target = f"{KEPT}/{when}{f.removeprefix('/storage')}"
        out.append(f"mkdir -p {shlex.quote(target.rsplit('/', 1)[0])} && mv {shlex.quote(f)} {shlex.quote(target)}")
    return " ; ".join(out)


def report_new(new: set[str], kept: str = "") -> None:
    """How many files appeared during the run. No name: it would tell the game."""
    if new:
        where = f"moved to {kept} on the card" if kept else "left where they are"
        print(f"WARNING: {len(new)} save files appeared during the run, {where}: the user may have saved", flush=True)


def fetch_ram(ssh: Callable[[str], list[str]], folder: str, console: str, root: Path) -> Path | None:
    """Copy <folder>/saves and <folder>/states of the console to the PC; None when both are empty."""
    data = subprocess.run(ssh(f"cd {folder} 2>/dev/null && [ -n \"$(find saves states -type f 2>/dev/null | head -n 1)\" ] "
                              "&& tar -cf - saves states"), capture_output=True).stdout
    if not data:
        return None
    root.mkdir(parents=True, exist_ok=True)
    target = root / f"{console}-{stamp()}.tar"
    target.write_bytes(data)
    print(f"   saves written to RAM during the run: copied to {target}", flush=True)
    return target
