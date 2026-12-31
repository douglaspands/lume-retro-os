"""What keeps a link match away from the user's games, saves and settings (link_match.py, link_suite.py).

- Only the opening asked from here, of the game named in the mark, takes the settings of the test, and once.
  Any other game opened meanwhile runs the frontend script of the image, with the user's settings, and leaves
  a note that stops the test.
- The match reads and writes a copy in RAM: RetroArch's configuration, the core options, the saves and the
  states. The files of the card are only read, so a console switched off in the middle loses nothing.
- A button pressed on a console while the test sends none stops the test too.
"""
from __future__ import annotations

import subprocess
import threading


class SomebodyPlays(RuntimeError):
    """A game that was not opened from here, or a button pressed on a console."""


HOME_CONFIG = "$HOME/.config/retroarch"
# RetroArch starts twice in the frontend script: with nothing to give back at the end, and with
STARTS = ("\texec retroarch \\\n", "\nretroarch \\\n")


def in_ram(text: str, work: str) -> str:
    """The frontend script on the copy of the configuration in `work`; the folders of `work/keys.cfg` go in
    last, over what the launcher gives (a game of card 2 comes with its own)."""
    if text.count(f"USER_CFG={HOME_CONFIG}/retroarch.cfg\n") != 1:
        raise SystemExit("the frontend script changed: where it keeps the configuration was not found")
    text = text.replace(HOME_CONFIG, f"{work}/home")
    for start in STARTS:
        if text.count(start) != 1:
            raise SystemExit("the frontend script changed: where it starts RetroArch was not found")
        lead = start[:-len(start.lstrip())]
        text = text.replace(start, f'{lead}merge_fixed "$USER_CFG" {work}/keys.cfg\n{start.lstrip(chr(10))}')
    return text


def folder_keys(work: str) -> str:
    """The folders of the match. No state goes to RAM: a match starts from the start of the game."""
    keys = {"savefile_directory": f"{work}/saves", "savestate_directory": f"{work}/states",
            "rgui_config_directory": f"{work}/home/config", "input_remapping_directory": f"{work}/home/config/remaps"}
    return "".join(f'{k} = "{v}"\n' for k, v in keys.items())


def dispatcher(work: str) -> str:
    """What stands over the frontend script: the match's copy for our opening, the image's for any other."""
    return ("#!/bin/sh\n"
            f"want= ; ours=\n[ -e {work}/mine ] && IFS= read -r want < {work}/mine\nrm -f {work}/mine\n"
            'for a in "$@" ; do case "$a" in */"$want") [ -n "$want" ] && ours=1 ;; esac ; done\n'
            f'if [ -z "$ours" ] ; then : > {work}/user ; exec {work}/frontend-image "$@" ; fi\n'
            f"export LUME_EXTRA_CFG={work}/extra LUME_RESTORE={work}/restore LUME_FACTORY_APPLIED={work}/applied\n"
            f'exec {work}/frontend-match "$@"\n')


class Touch(threading.Thread):
    """The buttons pressed on a console while this program sends none."""

    def __init__(self, argv: list[str], bits: int):
        from lume_tool import button_read

        super().__init__(daemon=True)
        self.seen, self.sending, self.pressed, self.ended = button_read.Presses(bits), 0, 0, False
        self.reader = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)

    def run(self) -> None:
        while data := self.reader.stdout.read1(4096):
            names = self.seen.feed(data)
            if not self.sending:
                self.pressed += len(names)
        self.ended = True

    def stop(self) -> None:
        self.reader.terminate()
        self.reader.wait()


def memory_loop(work: str, least: int) -> str:
    """The free memory (MB) of a console each second; under `least` it ends the game of the match there and
    then, without waiting for the PC. A game of the user is never ended."""
    return ("n=0 ; while [ $n -lt 7200 ] ; do n=$((n+1)) ; "
            "f=$(awk '/^MemAvailable/ {print int($2/1024)}' /proc/meminfo) ; echo $f ; "
            f"if [ $f -lt {least} ] ; then "
            f"[ ! -d {work} ] || [ -e {work}/user ] || [ -e {work}/mine ] || kill $(pidof retroarch) ; exit ; fi ; "
            "sleep 1 ; done")


class Memory(threading.Thread):
    """The least free memory (MB) of a console in the match (memory_loop); None before the first reading."""

    def __init__(self, argv: list[str]):
        super().__init__(daemon=True)
        self.lowest: int | None = None
        self.reader = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True)

    def run(self) -> None:
        for line in self.reader.stdout:
            if line.strip().isdigit():
                self.lowest = min(int(line), self.lowest if self.lowest is not None else int(line))

    def stop(self) -> None:
        self.reader.terminate()
        self.reader.wait()


# size and time of every save and state of both cards: enough to see that a run changed none, and light on a
# card with weak pages (their contents are not read)
CARD_FILES = ("for d in /storage /storage2 ; do for k in saves states ; do [ ! -d $d/$k ] || "
              "find $d/$k -type f -exec stat -c '%s %Y %n' {} + ; done ; done")


def card_files(text: str) -> dict[str, str]:
    """The output of CARD_FILES by path."""
    out = {}
    for line in text.splitlines():
        size, when, path = line.split(" ", 2)
        out[path] = f"{size} {when}"
    return out
