"""power.conf per console (second-card D27): pw_own_conf of lume-power, cut after every step."""

import re
import shutil
import subprocess

import pytest

from lume_tool.paths import REPO_ROOT

TEXT = (REPO_ROOT / "aports/lume-power/files/usr/bin/lume-power").read_text()
CODE = "\n".join(re.search(rf"^{f}\(\) {{\n.*?^}}\n", TEXT, re.M | re.S).group(0)
                 for f in ("pw_own_conf", "pw_own_swap", "pw_own_write"))
# every command that changes the card is counted; the power goes after the CUT-th, or FAIL-th fails
STEPS = """
n=0
step() {
	n=$((n + 1))
	[ "$n" != "$FAIL" ] || return 1
	command "$@" || return
	[ "$n" != "$CUT" ] || exit 99
}
mv() { step mv "$@"; }
cp() { step cp "$@"; }
rm() { step rm "$@"; }
sync() { [ "$FAIL" != 0 ] || step true; }     # a cut point, never a failure
pw_event() { echo "$*"; }
"""
GA, R = "overclock on\n", "charge limit=90\n"


def start(d, console, cut=0, fail=0):
    """One start of the service on `console`; True when it got to the end."""
    r = subprocess.run(["sh", "-c", f"CUT={cut} FAIL={fail}\n{STEPS}{CODE}\npw_own_conf\n"],
                       env={"PATH": "/usr/bin:/bin", "PW_CARD": str(d / "power.conf"),
                            "PW_CONSOLE": console}, capture_output=True, text=True)
    assert r.returncode in (0, 99), r.stderr
    return r.returncode == 0, r.stdout


def conf(d):
    p = d / "power.conf"
    return p.read_text() if p.exists() else ""


def card(d, owner=None, **files):
    d.mkdir(exist_ok=True)
    for p in d.iterdir():
        p.unlink()
    if owner is not None:
        (d / "power.console").write_text(owner)
    for name, text in files.items():
        (d / {"conf": "power.conf", "ga36": "power-ga36.conf", "r36s": "power-r36s.conf"}[name]).write_text(text)


def names(d):
    return {p.name for p in d.iterdir()}


def test_an_old_card_belongs_to_the_first_console_that_starts(tmp_path):
    d = tmp_path / "c"
    card(d, conf=GA)
    start(d, "ga36")
    assert conf(d) == GA and (d / "power.console").read_text() == "ga36\n"
    before = {p.name: p.stat().st_mtime_ns for p in d.iterdir()}
    start(d, "ga36")
    assert {p.name: p.stat().st_mtime_ns for p in d.iterdir()} == before      # nothing written
    start(d, "r36s")
    assert conf(d) == "" and "power.conf" not in names(d)                      # as from the image
    (d / "power.conf").write_text(R)
    for console, want in (("ga36", GA), ("r36s", R), ("ga36", GA)):
        start(d, console)
        assert conf(d) == want
    assert names(d) == {"power.conf", "power.console", "power-r36s.conf"}


CASES = {"both": dict(owner="ga36\n", conf=GA, r36s=R), "no file here": dict(owner="ga36\n", conf=GA),
         "no file there": dict(owner="ga36\n", r36s=R), "none": dict(owner="ga36\n")}


@pytest.mark.parametrize("case", CASES)
def test_a_cut_at_any_step_ends_right_on_either_console(tmp_path, case):
    d, files = tmp_path / "c", CASES[case]
    want = {"ga36": files.get("conf", ""), "r36s": files.get("r36s", "")}
    cut, done = 0, False
    while not done:
        cut += 1
        card(d, **files)
        done, _ = start(d, "r36s", cut=cut)
        for back in ("r36s", "ga36"):
            # and a second cut, at each step of the start that repairs
            again, repaired = 0, False
            while not repaired:
                copy = tmp_path / "again"
                shutil.rmtree(copy, ignore_errors=True)
                shutil.copytree(d, copy)
                if again:
                    repaired, _ = start(copy, back, cut=again)
                again += 1
                for console in (back, "r36s", "ga36"):
                    start(copy, console)
                    assert conf(copy) == want[console], (cut, back, again, console)
    assert cut > (8 if case == "both" else 5)


@pytest.mark.parametrize("fail", range(1, 6))
def test_a_change_that_fails_keeps_the_current_one(tmp_path, fail):
    d = tmp_path / "c"
    card(d, **CASES["both"])
    _, said = start(d, "r36s", fail=fail)
    everything = {p.read_text() for p in d.iterdir()}
    assert {GA, R} <= everything
    if fail < 5:                  # mv, cp, mv, mv (the owner); the 5th is only the clean up
        assert conf(d) == GA and "stays in use" in said
    start(d, "r36s")
    assert conf(d) == R
    start(d, "ga36")
    assert conf(d) == GA


@pytest.mark.parametrize("owner", [None, "", "\n", "../x\n", "GA 36\n"])
def test_an_unknown_owner_keeps_the_current_one_and_loses_nothing(tmp_path, owner):
    d = tmp_path / "c"
    card(d, owner=owner, conf=GA, r36s=R)
    start(d, "r36s")
    assert conf(d) == GA and (d / "power-r36s.conf.old").read_text() == R
    start(d, "r36s")
    assert conf(d) == GA


def test_no_folder_or_no_console_changes_nothing(tmp_path):
    start(tmp_path / "none", "ga36")
    assert not (tmp_path / "none").exists()
    card(tmp_path / "c", owner="ga36\n", conf=GA)
    start(tmp_path / "c", "unknown")
    assert conf(tmp_path / "c") == GA and names(tmp_path / "c") == {"power.conf", "power.console"}


def test_it_runs_before_the_file_is_read():
    assert "\tpw_own_conf\n\tpw_load\n" in TEXT
