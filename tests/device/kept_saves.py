"""No test deletes a save: what a run finds or leaves in the save folders is kept.

The user may play and save while a test runs, and a test cannot tell that file from its own. Three rules:
- a test that sends its saves to RAM leaves every new file of the card where it is (report_new);
- any other test moves what appeared to KEPT, on the same card, and says so (keep_files, keep_folder);
- the saves written to RAM are copied to the PC before the folder goes away (fetch_ram).

A test that must not change them at all copies every save and state to the PC first (copy_card) and
compares what is on the card at the end (card_sums, changes).
"""
from __future__ import annotations

import hashlib
import shlex
import subprocess
import tarfile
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


class NotKept(RuntimeError):
    """There is no good copy of the saves: the test must not start."""


SUMS = "cd /storage && [ -d saves ] && [ -d states ] && find saves states -type f -exec sha256sum {} +"


def card_sums(ssh: Callable[[str], list[str]]) -> dict[str, str]:
    """The sha256 of every file of saves/ and states/ of card 1, by path. Only read."""
    r = subprocess.run(ssh(SUMS), stdin=subprocess.DEVNULL, capture_output=True)
    if r.returncode:
        raise NotKept(f"the saves of the card cannot be read: {r.stderr.decode(errors='replace').strip()}")
    return parse_sums(r.stdout)


def parse_sums(data: bytes) -> dict[str, str]:
    out = {}
    for line in data.decode(errors="surrogateescape").splitlines():
        if len(line) < 67 or line[64:66] != "  ":
            raise NotKept("the list of the saves is not whole")
        out[line[66:]] = line[:64]
    return out


def copy_card(ssh: Callable[[str], list[str]], target: Path) -> dict[str, str]:
    """Copies saves/ and states/ of card 1 to the new file `target` (a tar) and gives their sums. Every
    file of the copy has the sum it has on the card, before and after, or NotKept."""
    before = card_sums(ssh)
    target.parent.mkdir(parents=True, exist_ok=True)
    with target.open("xb") as f:
        r = subprocess.run(ssh("cd /storage && tar -cf - saves states"), stdin=subprocess.DEVNULL,
                           stdout=f, stderr=subprocess.PIPE)
    if r.returncode:
        raise NotKept(f"the saves were not copied: {r.stderr.decode(errors='replace').strip()}")
    if tar_sums(target) != before or card_sums(ssh) != before:
        raise NotKept("the copy differs from the card (was something being saved?)")
    return before


def tar_sums(path: Path) -> dict[str, str]:
    out = {}
    try:
        with tarfile.open(path, errors="surrogateescape") as tar:
            for m in tar:
                if m.isfile():
                    h, f = hashlib.sha256(), tar.extractfile(m)
                    while block := f.read(1 << 20):
                        h.update(block)
                    out[m.name] = h.hexdigest()
    except (tarfile.TarError, OSError) as e:
        raise NotKept(f"the copy cannot be read: {e}") from None
    return out


def changes(before: dict[str, str], after: dict[str, str]) -> dict[str, int]:
    """How many files are gone, changed and new. No name: it would tell the game."""
    return {"gone": len(before.keys() - after.keys()), "new": len(after.keys() - before.keys()),
            "changed": sum(after[k] != v for k, v in before.items() if k in after)}
