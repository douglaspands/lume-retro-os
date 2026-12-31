"""What keeps a link match away from the user's games, saves and settings (link_match.py, link_suite.py).

- Only the opening asked from here, of the game named in the mark, takes the settings of the test, and once.
  Any other game opened meanwhile runs the frontend script of the image, with the user's settings, and leaves
  a note that stops the test.
- The match reads and writes a copy in RAM: RetroArch's configuration, the core options, the saves and the
  states. The files of the card are only read, so a console switched off in the middle loses nothing.
- A button pressed on a console while the test sends none stops the test too.
- Heat or a card error stops the test, and the console itself ends the game of the match (health_loop).
"""
from __future__ import annotations

import subprocess
import threading


class SomebodyPlays(RuntimeError):
    """A game that was not opened from here, or a button pressed on a console."""


class WrongGame(SomebodyPlays):
    """Our opening reached another game: the place in the grid is not the one this program counted."""


class Unwell(SomebodyPlays):
    """A console too hot, with a card error, or that cannot be watched: nothing more is played either."""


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
    """What stands over the frontend script: the match's copy for our opening, the image's for any other.
    A game that is not the one our opening asked for does not start: it would run with the user's
    settings and folders (2026-12-31, the neighbour in the grid)."""
    return ("#!/bin/sh\n"
            f"want= ; ours=\n[ -e {work}/mine ] && IFS= read -r want < {work}/mine\nrm -f {work}/mine\n"
            'for a in "$@" ; do case "$a" in */"$want") [ -n "$want" ] && ours=1 ;; esac ; done\n'
            f'if [ -n "$want" ] && [ -z "$ours" ] ; then : > {work}/wrong ; exit 1 ; fi\n'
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


HOTTEST = 80        # C: the tests end here, before the console slows itself down
CARD_ERRORS = "mmcblk.*error|I/O error|mmc[0-9]+: .*(error|timeout|timed out)|(EXT4-fs|FAT-fs|SQUASHFS).* error"


def health_loop(work: str, least: int, hottest: int = HOTTEST) -> str:
    """`<free memory in MB> <hottest sensor in C>` of a console each second. Too hot, a card error that was not
    in the kernel log at the start (looked for each 5 s) or less free memory than `least` ends the game of the
    match there and then, without waiting for the PC, with a last line `STOP <heat|card|memory>`. A game of the
    user is never ended."""
    errors = f"$(dmesg | grep -cE '{CARD_ERRORS}')"
    return (f"n=0 ; base={errors} ; while [ $n -lt 7200 ] ; do n=$((n+1)) ; why= ; "
            "f=$(awk '/^MemAvailable/ {print int($2/1024)}' /proc/meminfo) ; "
            "t=$(cat /sys/class/thermal/thermal_zone*/temp | sort -n | tail -n 1) ; echo $f $((t/1000)) ; "
            f"[ $f -ge {least} ] || why=memory ; [ $t -lt {hottest}000 ] || why=heat ; "
            f"if [ $((n%5)) = 1 ] ; then e={errors} ; [ $e -le $base ] || why=card ; base=$e ; fi ; "
            f"if [ -n \"$why\" ] ; then "
            f"[ ! -d {work} ] || [ -e {work}/user ] || [ -e {work}/mine ] || kill $(pidof retroarch) ; "
            "echo STOP $why ; exit ; fi ; sleep 1 ; done")


class Health(threading.Thread):
    """What health_loop says of a console: the least free memory, the highest temperature and why it stopped."""
    REASONS = {"heat": f"{HOTTEST} C or more", "card": "a card error in the kernel log", "memory": "too little free memory"}

    def __init__(self, argv: list[str]):
        super().__init__(daemon=True)
        self.lowest: int | None = None
        self.hottest: int | None = None
        self.why = ""
        self.ended = False
        self.reader = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True)

    def run(self) -> None:
        for line in self.reader.stdout:
            first, _, second = line.strip().partition(" ")
            if first == "STOP":
                self.why = second
            elif first.isdigit() and second.isdigit():
                self.lowest = min(int(first), self.lowest if self.lowest is not None else int(first))
                self.hottest = max(int(second), self.hottest or 0)
        self.ended = True

    def trouble(self) -> str:
        """Why nothing more is to be played on this console. Little memory ends one match only (a check of it)."""
        if self.why in ("heat", "card"):
            return self.REASONS[self.why]
        return "its health cannot be read any more" if self.ended and not self.why else ""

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
