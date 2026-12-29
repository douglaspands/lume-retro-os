#!/usr/bin/env python3
"""A card 2 that is not a card: a loop device on a file in the RAM of the console, so the second card can
be tested before anyone puts one in (openspec second-card D22, tasks 2.11, 6.8 and 6.10). While it is
on, the console does not look at the real slot 2 at all (docs/SERVICOS.md 9.6).

    card2_fake.py --console r36s start            the saves of card 1 to the PC, then the switch on
    card2_fake.py --console r36s card exfat       a new card in the slot (exfat, fat32, lume, dirty,
                                                  other, unreadable, readonly), and what must come of it
    card2_fake.py --console r36s pull [--keep]    the card comes out, whatever is using it
    card2_fake.py --console r36s back             the card that came out goes in again
    card2_fake.py --console r36s fail             the card stays and every read and write fails
    card2_fake.py --console r36s nowrite          what is written is lost, until the system notes it
    card2_fake.py --console r36s arm [--keep]     pull it in the middle of the next suspension
    card2_fake.py --console r36s put SYSTEM FILE  a game of the PC to the card
    card2_fake.py --console r36s dup SYSTEM N     game N of card 1 to the card (SD1 and SD2)
    card2_fake.py --console r36s ask eject-card2  a request to lume-card, and its answer
    card2_fake.py --console r36s expect ready     waits for a value of slot2
    card2_fake.py --console r36s state | log | lease SECONDS
    card2_fake.py --console r36s end              all of it off; the saves of card 1 compared

Nothing runs without a copy of the saves and states of card 1 on the PC (kept_saves), and at the end
every one must have the same sha256. The tool only reads them: a difference is told, never put right.

After an error or a Ctrl+C the console is cleaned up and the saves are compared. A refusal (exit code 3)
did nothing and leaves the test open. When no command comes for --lease seconds the console cleans up by
itself, so a lost cable leaves nothing there; the next `start` ends a test that was cut. A restart of
the console ends it too: all of it is in RAM.

The tool opens no game and suspends nothing: `lume dev run` and the buttons do. No game is named.
"""
from __future__ import annotations

import argparse
import json
import secrets
import shlex
import subprocess
import sys
import time
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import kept_saves  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
SCRIPT = Path(__file__).with_name("card2_fake.sh")
UPLOAD = "/run/lume/card2-fake/upload"
BOOT_ID = "cat /proc/sys/kernel/random/boot_id"
# the copies of saves that a repair of card 2 left on card 1: no game name in these
COPIES = "ls /storage/recovery 2>/dev/null | grep ^card2- || true"
# the launcher keeps the pet of card 1 on time by itself, and says so in this log each time
PETS = "saves/tamagotchi/"
PET_TOLD = "grep -c '\\[pet-live\\] a pet is on time' /var/log/frontend.log 2>/dev/null || true"
KINDS = {  # what the system must make of each
    "exfat": "ready", "fat32": "ready", "lume": "ready", "dirty": "ready",
    "other": "refused badfs", "unreadable": "refused read", "readonly": "refused readonly",
}
REQUESTS = ("eject-card2", "mount-card2", "build-card2", "format-card2")
RESULT = {"build-card2": "card2"}      # the key of the answer, when it is not the request's own name
REFUSED = 3
LEASE = 1800


class Refused(Exception):
    """Nothing was done, and the test stays as it was."""


class Failed(Exception):
    """Something stopped in the middle: the console has to be cleaned up."""


class Console:
    """The script on the console, by ssh: `ssh` gives the argv that runs a command there."""

    def __init__(self, ssh: Callable[[str], list[str]]):
        self.ssh = ssh

    def script(self, *words: str) -> str:
        r = subprocess.run(self.ssh("sh -s -- " + shlex.join(words)), input=SCRIPT.read_bytes(), capture_output=True)
        said = r.stderr.decode(errors="replace").strip()
        if r.returncode == REFUSED:
            raise Refused(said.removeprefix("refused: "))
        if r.returncode:
            raise Failed(f"{words[0]}: {said or f'exit code {r.returncode}'}")
        return r.stdout.decode(errors="replace").strip()

    def text(self, command: str) -> str:
        r = subprocess.run(self.ssh(command), stdin=subprocess.DEVNULL, capture_output=True)
        if r.returncode:
            raise Failed(f"the console does not answer: {r.stderr.decode(errors='replace').strip()}")
        return r.stdout.decode(errors="replace").strip()

    def send(self, data: bytes) -> None:
        # only into a test that is open: the folder is never made here
        r = subprocess.run(self.ssh(f"umask 077; [ -f {UPLOAD.rsplit('/', 1)[0]}/session ] && cat > {UPLOAD}"),
                           input=data, capture_output=True)
        if r.returncode:
            raise Failed("the file was not sent to the console")

    def state(self) -> dict[str, str]:
        return dict(line.partition(" ")[::2] for line in self.script("state").splitlines())


class Session:
    """One test, from `start` to `end`: what the PC keeps of it, in `folder`."""

    def __init__(self, folder: Path, console: Console, say: Callable[[str], None] = print,
                 sleep: Callable[[float], None] = time.sleep):
        self.file, self.folder, self.console = folder / "session.json", folder, console
        self.say, self.sleep = say, sleep

    # --- the saves of card 1

    def kept(self) -> dict:
        """The record of the open test, with the copy of the saves in place; Refused without it."""
        try:
            record = json.loads(self.file.read_text())
            sums = kept_saves.tar_sums(Path(record["copy"]))
        except FileNotFoundError:
            raise Refused("no test is open: `start` first, it copies the saves of card 1 to the PC") from None
        except (OSError, ValueError, KeyError, kept_saves.NotKept) as e:
            raise Refused(f"the copy of the saves cannot be read ({e}): `end` and start again") from None
        if sums != record["sums"]:
            raise Refused("the copy of the saves on the PC is not whole: `end` and start again")
        return record

    def start(self, lease: int) -> None:
        if self.file.exists():
            self.say("a test was left open: it ends first")
            if not self.end():
                raise Refused("the saves of card 1 are not as the last test found them: look at them before another one")
        else:
            # one that this PC knows nothing of (its record was removed)
            self.say(self.console.script("clean"))
        copy = self.folder / f"saves-{kept_saves.stamp()}-{secrets.token_hex(2)}.tar"
        try:
            sums = kept_saves.copy_card(self.console.ssh, copy)
        except (kept_saves.NotKept, OSError) as e:
            raise Refused(f"no copy of the saves, so no test: {e}") from None
        self.say(f"{len(sums)} saves and states of card 1 copied to {copy}")
        record = {"copy": str(copy), "sums": sums, "boot": self.console.text(BOOT_ID), "lease": lease,
                  "copies": self.console.text(COPIES).split(), "pet": self.pet_told()}
        self.write(record)
        try:
            self.say(self.console.script("open", str(lease)))
        except Refused:
            self.file.unlink()
            raise

    def pet_told(self) -> int:
        return int(self.console.text(PET_TOLD) or 0)

    def only_the_pet(self, record: dict, after: dict[str, str]) -> bool:
        """The only difference is the pet's own file, changed by the launcher, which its log says."""
        before = record["sums"]
        differ = [k for k in before.keys() | after.keys() if before.get(k) != after.get(k)]
        if not all(k.startswith(PETS) and k in before and k in after for k in differ):
            return False
        # the log is in RAM: that of another boot has none of the lines of the start
        same_boot = self.console.text(BOOT_ID) == record.get("boot")
        return self.pet_told() > (record.get("pet", 0) if same_boot else 0)

    def write(self, record: dict) -> None:
        tmp = self.file.with_suffix(".new")
        tmp.write_text(json.dumps(record))
        tmp.replace(self.file)

    def lease(self, seconds: int) -> None:
        """How long the console waits for the next command, from now on."""
        self.write(self.kept() | {"lease": seconds})
        self.run("state")

    def end(self) -> bool:
        """Cleans up and compares; True when every save and state of card 1 is as it was."""
        self.say(self.console.script("clean"))
        try:
            record = json.loads(self.file.read_text())
            before = record["sums"]
        except FileNotFoundError:
            self.say("no record of a test here: the saves were not compared")
            return True
        except (ValueError, KeyError):
            raise Refused(f"{self.file} cannot be read: the saves were not compared") from None
        try:
            after = kept_saves.card_sums(self.console.ssh)
        except kept_saves.NotKept as e:
            raise Failed(str(e)) from None
        left = sorted(set(self.console.text(COPIES).split()) - set(record.get("copies", [])))
        if left:
            self.say(f"NOTE a repair of the fake card left on card 1, for the user to remove: {', '.join(f'recovery/{n}' for n in left)}")
        found = kept_saves.changes(before, after)
        self.file.replace(self.file.with_name("last.json"))
        if any(found.values()) and self.only_the_pet(record, after):
            self.say(f"PASS the saves and states of card 1 have the same sha256, but for {found['changed']} of the pet, "
                     "which the launcher keeps on time (its log says so)")
            return True
        if any(found.values()):
            self.say("FAIL the saves and states of card 1 changed: " +
                     ", ".join(f"{n} {k}" for k, n in found.items()) + f". The copy of before: {record['copy']}")
            return False
        self.say(f"PASS the {len(before)} saves and states of card 1 have the same sha256")
        return True

    def run(self, *words: str) -> str:
        """A command of an open test."""
        record = self.kept()
        if self.console.text(BOOT_ID) != record["boot"]:
            raise Refused("the console restarted, so the test is over: `end`")
        self.console.script("lease", str(record["lease"]))
        out = self.console.script(*words)
        self.say(out)
        return out

    # --- the commands

    def expect(self, want: str, seconds: float = 60) -> bool:
        got = self.wait(lambda s: s.get("slot2", ""), lambda v: v == want, seconds)
        self.say(f"{'PASS' if got == want else 'FAIL'} slot2 is {got or 'not there'}" + ("" if got == want else f", not {want}"))
        return got == want

    def wait(self, read, done, seconds: float) -> str:
        tries = int(seconds * 2)
        while True:
            value = read(self.console.state())
            if done(value) or tries <= 0:
                return value
            tries -= 1
            self.sleep(0.5)

    def card(self, kind: str, size: int, ram: int | None) -> bool:
        self.run("card", kind, str(size), str(ram or size), secrets.token_hex(8))
        return self.expect(KINDS[kind])

    def pull(self, keep: bool) -> bool:
        used = self.kept() and self.console.state().get("mounted", "none") != "none"
        self.run("pull", *(["keep"] if keep else []))
        return self.expect("gone" if used else "absent")

    def ask(self, request: str) -> bool:
        key = RESULT.get(request, request)
        self.run("ask", request)
        self.sleep(1)      # the answer of the one before goes first
        got = self.wait(lambda s: s.get(key, ""), lambda v: v not in ("", "running"), 900 if request == "build-card2" else 240)
        self.say(f"{request}: {got or 'no answer'}")
        return got.startswith("ok")

    def put(self, system: str, file: Path, name: str | None) -> None:
        self.kept()
        self.console.send(file.read_bytes())
        self.run("put", system, name or file.name)


def act(s: Session, args: argparse.Namespace) -> bool:
    match args.verb:
        case "start":
            s.start(args.lease)
        case "end":
            return s.end()
        case "card":
            return s.card(args.kind, args.size, args.ram)
        case "pull":
            return s.pull(args.keep)
        case "arm":
            s.run("arm", *(["keep"] if args.keep else []))
        case "back":
            s.run("back")
            return s.expect("ready")
        case "put":
            s.put(args.system, args.file, args.name)
        case "dup":
            s.run("dup", args.system, str(args.n))
        case "ask":
            return s.ask(args.request)
        case "expect":
            s.kept()
            return s.expect(" ".join(args.value), args.timeout)
        case "lease":
            s.lease(args.seconds)
        case _:
            s.run(args.verb)
    return True


def attempt(s: Session, args: argparse.Namespace) -> int:
    """One command. 0: as expected. 1: not as expected, or it failed and the console was cleaned up.
    3: refused, nothing done."""
    try:
        return 0 if act(s, args) else 1
    except Refused as e:
        s.say(f"refused: {e}")
        return REFUSED
    except BaseException as e:      # Ctrl+C too: nothing may stay on the console
        s.say(f"{type(e).__name__}: {e}" if str(e) else "interrupted")
        s.say("cleaning up")
        try:
            s.end()
        except (Exception, KeyboardInterrupt) as again:
            s.say(f"NOT cleaned up ({again or type(again).__name__}): the console does it when the lease "
                  "ends, or at its next start; run `end` when it answers")
        if not isinstance(e, Exception) and not isinstance(e, KeyboardInterrupt):
            raise
        return 1


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--console", choices=("ga36", "r36s"), required=True)
    ap.add_argument("--host", default=None, help="its address (default: the one on the cable)")
    sub = ap.add_subparsers(dest="verb", required=True)
    p = sub.add_parser("start")
    p.add_argument("--lease", type=int, default=LEASE, help="seconds without a command before the console cleans up by itself")
    p = sub.add_parser("card")
    p.add_argument("kind", choices=KINDS)
    p.add_argument("--size", type=int, default=128, help="MiB the card says it has")
    p.add_argument("--ram", type=int, help="MiB of it that can be written (default: all); past that, a write fails")
    for name in ("pull", "arm"):
        sub.add_parser(name).add_argument("--keep", action="store_true", help="keep what is on the card, for `back`")
    for name in ("back", "fail", "nowrite", "state", "log", "end"):
        sub.add_parser(name)
    p = sub.add_parser("put")
    p.add_argument("system")
    p.add_argument("file", type=Path)
    p.add_argument("--name", help="its name on the card")
    p = sub.add_parser("dup")
    p.add_argument("system")
    p.add_argument("n", type=int)
    sub.add_parser("ask").add_argument("request", choices=REQUESTS)
    p = sub.add_parser("expect")
    p.add_argument("value", nargs="+", help="ready, gone, safe, refused read...")
    p.add_argument("--timeout", type=float, default=60)
    sub.add_parser("lease").add_argument("seconds", type=int)
    return ap


def main(argv: list[str] | None = None) -> int:
    from lume_tool import dev, push
    from lume_tool.paths import _main_repo_root

    args = parser().parse_args(argv)
    try:
        host = args.host or push.cable_host(args.console)
        dev.which_console(host, args.console)
    except (dev.DevError, push.PushError) as e:
        print(f"refused: {e}", file=sys.stderr)
        return REFUSED
    # private and out of git: the names of the saves are those of games
    folder = _main_repo_root(REPO) / "out" / "card2-fake" / args.console
    return attempt(Session(folder, Console(lambda cmd: dev.ssh_argv(host, cmd))), args)


if __name__ == "__main__":
    sys.exit(main())
