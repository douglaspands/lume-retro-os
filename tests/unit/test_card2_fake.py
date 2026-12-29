"""The PC's side of the fake card 2 (tests/device/card2_fake.py): nothing without a copy of the saves, the
console cleaned up after every error, and the saves compared at the end. The console's side is in
tests/card/test_card2_fake.sh."""
import importlib
import json
import re
import subprocess
import sys
from pathlib import Path

import pytest

DEVICE = Path(__file__).resolve().parents[1] / "device"


@pytest.fixture
def fake(monkeypatch):
    monkeypatch.syspath_prepend(str(DEVICE))
    for name in ("card2_fake", "kept_saves"):
        monkeypatch.delitem(sys.modules, name, raising=False)
    return importlib.import_module("card2_fake")


class Console:
    """A console whose /storage is a folder; `script` notes the commands and may fail."""

    def __init__(self, fake, root: Path):
        self.fake, self.root, self.calls, self.fail, self.boot = fake, root, [], {}, "boot-1"
        self.states = {"slot2": "ready", "mounted": "none"}

    def ssh(self, command: str) -> list[str]:
        return ["sh", "-c", command.replace("/storage", str(self.root))]

    def script(self, *words: str) -> str:
        self.calls.append(words)
        if words[0] in self.fail:
            raise self.fail[words[0]]
        return ""

    def text(self, command: str) -> str:
        if command == self.fake.BOOT_ID:
            return self.boot
        return subprocess.run(self.ssh(command), capture_output=True, text=True, check=True).stdout.strip()

    def send(self, data: bytes) -> None:
        self.calls.append(("send", data))

    def state(self) -> dict[str, str]:
        return self.states

    def did(self, verb: str) -> int:
        return sum(c[0] == verb for c in self.calls)


@pytest.fixture
def test(fake, tmp_path):
    root = tmp_path / "storage"
    (root / "saves/nes").mkdir(parents=True)
    (root / "states/nes").mkdir(parents=True)
    (root / "saves/nes/A game's (1).srm").write_text("the player")
    (root / "states/nes/ç.state").write_text("a state")
    said = []
    console = Console(fake, root)
    s = fake.Session(tmp_path / "pc", console, said.append, lambda _: None)
    s.said = said
    return s


def do(fake, s, *argv: str) -> int:
    return fake.attempt(s, fake.parser().parse_args(["--console", "r36s", *argv]))


def test_a_whole_test(fake, test):
    assert do(fake, test, "start") == 0
    record = json.loads(test.file.read_text())
    assert len(record["sums"]) == 2 and Path(record["copy"]).is_file()
    assert do(fake, test, "card", "exfat") == 0
    test.console.states = {"slot2": "gone", "mounted": "/dev/loop0p1"}
    assert do(fake, test, "pull", "--keep") == 0
    assert ("pull", "keep") in test.console.calls
    assert do(fake, test, "end") == 0
    assert test.said[-1].startswith("PASS the 2 saves")
    assert not test.file.exists()


@pytest.mark.parametrize("argv", [("card", "exfat"), ("pull",), ("fail",), ("nowrite",), ("arm",), ("back",), ("dup", "nes", "1"),
                                  ("ask", "eject-card2"), ("expect", "ready"), ("lease", "60"), ("state",)])
def test_nothing_runs_without_the_copy_of_the_saves(fake, test, argv):
    assert do(fake, test, *argv) == fake.REFUSED
    assert not test.console.calls
    do(fake, test, "start")
    test.console.calls.clear()
    copy = Path(json.loads(test.file.read_text())["copy"])
    copy.write_bytes(copy.read_bytes().replace(b"the player", b"The player"))
    assert do(fake, test, *argv) == fake.REFUSED
    copy.unlink()
    assert do(fake, test, *argv) == fake.REFUSED
    assert not test.console.calls


def test_put_sends_nothing_without_the_copy(fake, test, tmp_path):
    game = tmp_path / "x.nes"
    game.write_bytes(b"x")
    assert do(fake, test, "put", "nes", str(game)) == fake.REFUSED
    assert not test.console.calls


@pytest.mark.parametrize("folder", ["saves", "states"])
def test_saves_that_cannot_be_read_stop_the_start(fake, test, folder):
    (test.console.root / folder).rename(test.console.root / "x")
    assert do(fake, test, "start") == fake.REFUSED
    assert not test.console.did("open") and not test.file.exists()


def test_a_save_that_changes_during_the_copy_stops_the_start(fake, test, monkeypatch):
    real = fake.kept_saves.tar_sums

    def tar_sums(path):
        (test.console.root / "saves/nes/new.srm").write_text("x")
        return real(path)

    monkeypatch.setattr(fake.kept_saves, "tar_sums", tar_sums)
    assert do(fake, test, "start") == fake.REFUSED
    assert not test.console.did("open")


def test_a_refused_start_leaves_no_test_open(fake, test):
    test.console.fail["open"] = fake.Refused("there is a card in slot 2")
    assert do(fake, test, "start") == fake.REFUSED
    assert not test.file.exists()


@pytest.mark.parametrize("error", ["failed", "ctrl-c", "bug"])
def test_the_console_is_cleaned_up_after_an_error(fake, test, error):
    do(fake, test, "start")
    test.console.calls.clear()
    test.console.fail["card"] = {"failed": fake.Failed("x"), "ctrl-c": KeyboardInterrupt(), "bug": ValueError("x")}[error]
    assert do(fake, test, "card", "exfat") == 1
    assert test.console.calls[-1] == ("clean",)
    assert test.said[-1].startswith("PASS the 2 saves") and not test.file.exists()


def test_a_console_that_does_not_answer_keeps_the_record(fake, test):
    do(fake, test, "start")
    test.console.fail = {"card": fake.Failed("no route"), "clean": fake.Failed("no route")}
    assert do(fake, test, "card", "exfat") == 1
    assert "NOT cleaned up" in test.said[-1] and test.file.exists()
    test.console.fail = {}
    test.console.calls.clear()
    assert do(fake, test, "start") == 0      # the next start ends that one first
    assert [c[0] for c in test.console.calls] == ["clean", "open"]


def test_a_refusal_leaves_the_test_open(fake, test):
    do(fake, test, "start")
    test.console.fail["back"] = fake.Refused("no card was made")
    assert do(fake, test, "back") == fake.REFUSED
    assert not test.console.did("clean") > 1 and test.file.exists()


def test_a_console_that_restarted_ends_the_test(fake, test):
    do(fake, test, "start")
    test.console.boot = "boot-2"
    assert do(fake, test, "card", "exfat") == fake.REFUSED
    assert not test.console.did("card")


@pytest.mark.parametrize("what,said", [("changed", "1 changed"), ("gone", "1 gone"), ("new", "1 new")])
def test_a_save_that_changed_is_told_without_its_name_and_not_put_right(fake, test, what, said):
    do(fake, test, "start")
    save = test.console.root / "saves/nes/A game's (1).srm"
    {"changed": lambda: save.write_text("other"), "gone": save.unlink,
     "new": lambda: save.with_name("new.srm").write_text("x")}[what]()
    assert do(fake, test, "end") == 1
    line = next(x for x in test.said if x.startswith("FAIL"))
    assert said in line and "game's" not in line and "new.srm" not in line
    assert not save.exists() if what == "gone" else save.exists()


@pytest.mark.parametrize("what,logged,boot,code", [
    ("changed", True, "boot-1", 0),
    ("changed", False, "boot-1", 1),      # nothing says that the launcher did it
    ("changed", True, "boot-2", 0),
    ("gone", True, "boot-1", 1),
    ("new", True, "boot-1", 1),
    ("other", True, "boot-1", 1),         # the pet, and a save besides
])
def test_only_the_pet_kept_on_time_may_change(fake, test, tmp_path, monkeypatch, what, logged, boot, code):
    log = tmp_path / "frontend.log"
    line = "[pet-live] a pet is on time in 12 ms, 300 s left\n"
    log.write_text(line)
    monkeypatch.setattr(fake, "PET_TOLD", fake.PET_TOLD.replace("/var/log/frontend.log", str(log)))
    pet = test.console.root / "saves/tamagotchi/pet.sav"
    pet.parent.mkdir()
    pet.write_text("before")
    do(fake, test, "start")
    if logged:
        log.write_text(line if boot == "boot-2" else line * 2)
    test.console.boot = boot
    if what == "gone":
        pet.unlink()
    else:
        pet.write_text("after")
    if what == "new":
        pet.with_name("b.sav").write_text("x")
    if what == "other":
        (test.console.root / "saves/nes/A game's (1).srm").write_text("other")
    assert do(fake, test, "end") == code
    assert test.said[-1].startswith("PASS" if code == 0 else "FAIL") and "pet.sav" not in " ".join(test.said)


def test_a_copy_that_a_repair_left_on_card_1_is_told(fake, test):
    recovery = test.console.root / "recovery"
    (recovery / "card2-old").mkdir(parents=True)
    do(fake, test, "start")
    (recovery / "card2-new-1").mkdir()
    assert do(fake, test, "end") == 0
    note = next(x for x in test.said if x.startswith("NOTE"))
    assert note.endswith(": recovery/card2-new-1") and (recovery / "card2-new-1").is_dir()


def test_the_wrong_result_is_a_failure_and_the_test_goes_on(fake, test):
    do(fake, test, "start")
    test.console.states = {"slot2": "refused badfs"}
    assert do(fake, test, "card", "exfat") == 1
    assert do(fake, test, "card", "other") == 0
    assert test.file.exists()


def test_the_script_says_refused_and_failed_apart(fake, tmp_path, monkeypatch):
    script = tmp_path / "s.sh"
    monkeypatch.setattr(fake, "SCRIPT", script)
    console = fake.Console(lambda c: ["sh", "-c", c])
    script.write_text('echo "[$2]"')
    assert console.script("put", "a 'b' $c") == "[a 'b' $c]"
    script.write_text("echo 'refused: no' >&2; exit 3")
    with pytest.raises(fake.Refused, match="^no$"):
        console.script("card")
    script.write_text("exit 255")
    with pytest.raises(fake.Failed, match="255"):
        console.script("card")


def test_every_kind_is_one_the_console_makes(fake):
    kinds = re.search(r"case \$kind in ([a-z0-9 |]+)\) ;;", (DEVICE / "card2_fake.sh").read_text())[1]
    assert set(kinds.split(" | ")) == set(fake.KINDS)


def test_the_tool_never_writes_to_card_1():
    """Every line of the console's side that names card 1 only reads it."""
    lines = [x.strip() for x in (DEVICE / "card2_fake.sh").read_text().splitlines()
             if re.search(r"\$STORAGE\b|/storage\b", x) and not x.startswith("#")]
    reads = (r"STORAGE=\$\{STORAGE:-/storage\}$", r'\[ "\$\(df -Pk "\$STORAGE"', r'f=\$\(find "\$STORAGE/roms/\$1" -maxdepth 1 -type f',
             r"cat /storage/logs/events\.log ")
    assert len(lines) == len(reads)
    for line in lines:
        assert any(re.match(r, line) for r in reads), line
    assert "-delete" not in (DEVICE / "card2_fake.sh").read_text()


def test_the_script_is_valid_shell():
    subprocess.run(["sh", "-n", str(DEVICE / "card2_fake.sh")], check=True)
