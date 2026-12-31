"""What keeps a link match away from the user's games, saves and settings (link_match.py, link_suite.py).

- Only the opening asked from here, of the game named in the mark, takes the settings of the test, and once.
  Any other game opened meanwhile runs the frontend script of the image, with the user's settings, and leaves
  a note that stops the test.
- The match reads and writes a copy in RAM: RetroArch's configuration, the core options, the saves and the
  states. The files of the card are only read, so a console switched off in the middle loses nothing.
- A button pressed on a console while the test sends none stops the test too.
- Heat or a card error stops the test, and the console itself ends the game of the match (health_loop).
- What watches a console ends with the match and with the connection, and no test starts beside another.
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


MARK = "lume-link-watch"      # in the command line of every watcher
BEAT_LOST = 15                # s without a word of the PC: the watcher ends
# the watchers alive on a console, the ones of before 2026-12-31 too ([]: not this command itself)
WATCHERS = f"pgrep -f '{MARK[:-1]}[{MARK[-1]}]' || true ; pgrep -f 'n -lt 720[0]' || true"


class Watched(SomebodyPlays):
    """Another watcher is alive on the console: another test runs there, or one left it behind."""


def nobody_watches(name: str, sh) -> None:
    """Watched when a watcher is alive on the console: two would measure each other (2026-12-31, 29 of them)."""
    if pids := sorted(set(sh(WATCHERS).split()), key=int):      # health_loop answers to both searches
        raise Watched(f"{name}: {len(pids)} watchers of another test are alive (pid {' '.join(pids[:5])})")


class Watcher(threading.Thread):
    """A command on a console that lives only while this program says so: a line each second on its standard
    input, `end` at the end. Ending the ssh client is not enough: its connection is shared and stays, and the
    command would go on for hours."""

    def __init__(self, argv: list[str]):
        super().__init__(daemon=True)
        self.ended, self.over = False, threading.Event()
        self.reader = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.beater = threading.Thread(target=self._beat, daemon=True)
        self.beater.start()

    def _beat(self) -> None:
        try:
            while True:
                self.reader.stdin.write(b"beat\n")
                self.reader.stdin.flush()
                if self.over.wait(1):
                    break
            self.reader.stdin.write(b"end\n")
            self.reader.stdin.close()
        except OSError:      # it ended by itself: `run` tells it
            pass

    def stop(self) -> None:
        """Ends it on the console and waits for that; one that does not answer ends BEAT_LOST s from here."""
        self.over.set()
        self.beater.join(5)
        try:
            self.reader.wait(5)
        except subprocess.TimeoutExpired:
            self.reader.terminate()
            self.reader.wait()


def touch_loop(event: str, work: str) -> str:
    """The raw events of a gamepad, until the match or the PC is gone."""
    return (f": {MARK} ; cat /dev/input/{event} & r=$! ; exec >&- 2>&- ; trap 'kill $r' EXIT ; trap 'exit 0' HUP INT TERM ; "
            f"while [ -d {work} ] && read -r -t {BEAT_LOST} beat && [ \"$beat\" != end ] ; do : ; done")


class Touch(Watcher):
    """The buttons pressed on a console while this program sends none."""

    def __init__(self, argv: list[str], bits: int):
        from lume_tool import button_read

        self.seen, self.sending, self.pressed = button_read.Presses(bits), 0, 0
        super().__init__(argv)

    def run(self) -> None:
        while data := self.reader.stdout.read1(4096):
            names = self.seen.feed(data)
            if not self.sending:
                self.pressed += len(names)
        self.ended = True


HOTTEST = 80        # C: the tests end here, before the console slows itself down
CARD_ERRORS = "mmcblk.*error|I/O error|mmc[0-9]+: .*(error|timeout|timed out)|(EXT4-fs|FAT-fs|SQUASHFS).* error"


def health_loop(work: str, least: int, hottest: int = HOTTEST) -> str:
    """`<free memory in MB> <hottest sensor in C>` of a console for each line of the PC (one a second). Too hot,
    a card error that was not in the kernel log at the start (looked for each 5 s), less free memory than `least`
    or no line of the PC for BEAT_LOST s ends the game of the match there and then, with a last line
    `STOP <heat|card|memory|gone>`. A game of the user is never ended. It ends with the folder of the match, and
    there is one per console: a second one says `BUSY <pid>` and ends."""
    errors = f"$(dmesg | grep -cE '{CARD_ERRORS}')"
    return (f": {MARK} ; w={work}.watch ; o=$(cat $w 2>/dev/null) ; "
            f"if [ -n \"$o\" ] && grep -q {MARK} /proc/$o/cmdline 2>/dev/null ; then echo BUSY $o ; exit 0 ; fi ; "
            "echo $$ > $w ; trap 'rm -f $w' EXIT ; trap 'exit 0' HUP INT TERM ; trap '' PIPE ; "
            f"n=0 ; base={errors} ; while [ $n -lt 7200 ] ; do n=$((n+1)) ; why= ; "
            f"read -r -t {BEAT_LOST} beat || why=gone ; [ \"$beat\" != end ] || exit 0 ; [ -d {work} ] || exit 0 ; "
            "f=$(awk '/^MemAvailable/ {print int($2/1024)}' /proc/meminfo) ; "
            "t=$(cat /sys/class/thermal/thermal_zone*/temp | sort -n | tail -n 1) ; echo $f $((t/1000)) ; "
            f"[ $f -ge {least} ] || why=memory ; [ $t -lt {hottest}000 ] || why=heat ; "
            f"if [ $((n%5)) = 1 ] ; then e={errors} ; [ $e -le $base ] || why=card ; base=$e ; fi ; "
            f"if [ -n \"$why\" ] ; then "
            f"[ -e {work}/user ] || [ -e {work}/mine ] || kill $(pidof retroarch) ; "
            "echo STOP $why ; exit 0 ; fi ; done")


class Health(Watcher):
    """What health_loop says of a console: the least free memory, the highest temperature and why it stopped."""
    REASONS = {"heat": f"{HOTTEST} C or more", "card": "a card error in the kernel log", "memory": "too little free memory",
               "busy": "another test watches it"}

    def __init__(self, argv: list[str]):
        self.lowest: int | None = None
        self.hottest: int | None = None
        self.why = ""
        super().__init__(argv)

    def run(self) -> None:
        for line in self.reader.stdout:
            first, _, second = line.decode(errors="replace").strip().partition(" ")
            if first == "STOP":
                self.why = second
            elif first == "BUSY":
                self.why = "busy"
            elif first.isdigit() and second.isdigit():
                self.lowest = min(int(first), self.lowest if self.lowest is not None else int(first))
                self.hottest = max(int(second), self.hottest or 0)
        self.ended = True

    def trouble(self) -> str:
        """Why nothing more is to be played on this console. Little memory ends one match only (a check of it)."""
        if self.why in ("heat", "card", "busy"):
            return self.REASONS[self.why]
        return "its health cannot be read any more" if self.ended and self.why != "memory" else ""


# size and time of every save and state of both cards: enough to see that a run changed none, and light on a
# card with weak pages (their contents are not read)
CARD_FILES = ("for d in /storage /storage2 ; do for k in saves states ; do [ ! -d $d/$k ] || "
              "find $d/$k -type f -exec stat -c '%s %Y %n' {} + ; done ; done")


def card_files(text: str) -> dict[str, str]:
    """The output of CARD_FILES by path. The pets live on while other games run (the Tamagotchi
    service writes them): of their files only the name counts, so one that goes is still seen."""
    out = {}
    for line in text.splitlines():
        size, when, path = line.split(" ", 2)
        out[path] = "lives" if "/saves/tamagotchi/" in path else f"{size} {when}"
    return out
