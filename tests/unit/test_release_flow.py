"""`lume release`: call sequence, argument pass-through and refusals (no build, no device)."""

from __future__ import annotations

import pytest

from lume_tool import cli, lang
from lume_tool.release_flow import main_release


class Rec:
    def __init__(self, doctor_rc=0, flash_rc=0):
        self.calls = []
        self.doctor_rc, self.flash_rc = doctor_rc, flash_rc

    def doctor(self):
        self.calls.append(("doctor",))
        return self.doctor_rc

    def build(self, language, clean, jobs):
        self.calls.append(("build", language, clean, jobs))
        return "20261123-101010"

    def flash(self, device, yes, roms):
        self.calls.append(("flash", device, yes, roms))
        return self.flash_rc

    def run(self, **kw):
        return main_release(doctor=self.doctor, build=self.build, flash_card=self.flash,
                            clock=iter(range(0, 10000, 70)).__next__, **kw)


def test_build_only_passes_arguments_through(capsys):
    r = Rec()
    assert r.run(language="pt_BR", clean=True, jobs=3) == 0
    assert r.calls == [("doctor",), ("build", "pt_BR", True, 3)]
    out = capsys.readouterr().out
    assert "20261123-101010" in out and "not written" in out


def test_default_language_is_en():
    r = Rec()
    r.run()
    assert r.calls[1] == ("build", "en", False, None)


def test_flash_and_roms_after_the_build(tmp_path, capsys):
    r = Rec()
    assert r.run(flash="/dev/sdz", yes=True, roms=tmp_path) == 0
    assert [c[0] for c in r.calls] == ["doctor", "build", "flash"]
    assert r.calls[2] == ("flash", "/dev/sdz", True, tmp_path)
    assert "written to /dev/sdz" in capsys.readouterr().out


def test_roms_without_flash_refused_before_anything(tmp_path, capsys):
    r = Rec()
    assert r.run(roms=tmp_path) == 2
    assert r.calls == []
    assert "--flash" in capsys.readouterr().err


def test_missing_roms_folder_and_bad_language_refused(tmp_path):
    r = Rec()
    assert r.run(flash="/dev/sdz", roms=tmp_path / "nope") == 2
    with pytest.raises(lang.InvalidLanguageError):
        r.run(language="xx")
    assert r.calls == []


def test_copy_roms_merges_without_overwriting(tmp_path):
    from lume_tool.flash import copy_roms

    src, dst = tmp_path / "src", tmp_path / "dst"
    (src / "roms/nes").mkdir(parents=True)
    (src / "roms/nes/a.nes").write_text("new")
    (src / "roms/nes/b.nes").write_text("b")
    (src / "bios").mkdir()
    (dst / "roms/nes").mkdir(parents=True)
    (dst / "roms/nes/a.nes").write_text("old")
    assert copy_roms(src, dst) == 1
    assert (dst / "roms/nes/a.nes").read_text() == "old"
    assert (dst / "roms/nes/b.nes").read_text() == "b" and (dst / "bios").is_dir()


def test_doctor_fail_stops_before_the_build(capsys):
    r = Rec(doctor_rc=1)
    assert r.run(flash="/dev/sdz") == 1
    assert r.calls == [("doctor",)]
    assert "nothing was built" in capsys.readouterr().err


def test_flash_failure_is_reported(capsys):
    r = Rec(flash_rc=1)
    assert r.run(flash="/dev/sdz") == 1
    assert "NOT written" in capsys.readouterr().err


def test_cli_wiring(monkeypatch):
    seen = {}
    monkeypatch.setattr("lume_tool.release_flow.main_release",
                        lambda *a, **k: seen.setdefault("a", a) and 0)
    assert cli.main(["release", "--lang", "es", "--clean", "--jobs", "2",
                     "--flash", "/dev/sdz", "--yes", "--roms", "var/x"]) == 0
    from pathlib import Path
    assert seen["a"] == ("es", True, 2, "/dev/sdz", True, Path("var/x"))
    monkeypatch.setattr("lume_tool.doctor.main_doctor", lambda: 7)
    assert cli.main(["doctor"]) == 7
