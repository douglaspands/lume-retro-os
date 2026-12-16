"""`lume discs chd` (psp-n64-portmaster 8.5): which files are discs, the plan and the container
shell per format. The conversion itself needs podman and chdman and runs by hand."""
import subprocess

import pytest

from lume_tool import discs


def _touch(p, data=b"x"):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(data)
    return p


def test_sources_take_discs_from_folders_and_skip_bins_and_converted_twins(tmp_path):
    _touch(tmp_path / "a.iso")
    _touch(tmp_path / "b.cue")
    _touch(tmp_path / "b.bin")
    _touch(tmp_path / "c.chd")
    _touch(tmp_path / "a.chd")  # the CHD the ISO already became: not a second source
    _touch(tmp_path / "notes.txt")
    names = [p.name for p in discs.sources([tmp_path])]
    assert names == ["a.iso", "b.cue", "c.chd"]


def test_sources_refuse_other_files_and_missing_paths(tmp_path):
    with pytest.raises(discs.DiscsError):
        discs.sources([_touch(tmp_path / "x.bin")])
    with pytest.raises(discs.DiscsError):
        discs.sources([tmp_path / "missing.iso"])


def test_plan_needs_out_or_in_place_and_never_writes_over_its_source(tmp_path):
    src = [_touch(tmp_path / "g.iso")]
    with pytest.raises(discs.DiscsError):
        discs.plan(src, None, False)
    with pytest.raises(discs.DiscsError):
        discs.plan(src, tmp_path / "o", True)
    (j,) = discs.plan(src, tmp_path / "o", False)
    assert j.out == tmp_path / "o" / "g.chd" and not j.replace
    (j,) = discs.plan(src, None, True)
    assert j.out == tmp_path / "g.chd" and j.replace
    chd = [_touch(tmp_path / "old.chd")]
    with pytest.raises(discs.DiscsError):
        discs.plan(chd, tmp_path, False)


def test_job_script_per_format_always_verifies():
    iso = discs.job_script("/in/g.iso", "/out/t.chd")
    assert "chdman createdvd -c zstd -i /in/g.iso -o /out/t.chd" in iso
    cso = discs.job_script("/in/g.cso", "/out/t.chd")
    assert "ciso 0 /in/g.cso /out/t.chd.iso" in cso and "createdvd -c zstd" in cso
    assert "rm -f /out/t.chd.iso" in cso
    cue = discs.job_script("/in/g.cue", "/out/t.chd")
    assert "chdman createcd -c cdzs,cdfl -i /in/g.cue" in cue
    chd = discs.job_script("/in/g.chd", "/out/t.chd")
    assert "extractcd" in chd and "extractdvd" in chd and "createcd -c cdzs,cdfl" in chd
    for s in (iso, cso, cue, chd):
        assert s.endswith("chdman verify -i /out/t.chd 2>&1 | grep -q 'verification successful'")
    with pytest.raises(discs.DiscsError):
        discs.job_script("/in/g.bin", "/out/t.chd")


def test_job_script_quotes_names_with_spaces_and_quotes():
    s = discs.job_script("/in/A Game's Name (USA).iso", "/out/.x.lume-tmp.chd")
    assert "'/in/A Game'\"'\"'s Name (USA).iso'" in s
    # valid shell syntax
    assert subprocess.run(["sh", "-n", "-c", s]).returncode == 0


def test_cue_bins_reads_the_file_lines(tmp_path):
    cue = _touch(tmp_path / "g.cue", b'FILE "g (Track 1).bin" BINARY\n  TRACK 01 MODE1/2352\n'
                                       b'FILE "g (Track 2).bin" BINARY\n  TRACK 02 AUDIO\n')
    assert discs._cue_bins(cue) == [tmp_path / "g (Track 1).bin", tmp_path / "g (Track 2).bin"]


def test_convert_keeps_the_source_on_failure_and_replaces_in_place_on_success(tmp_path, monkeypatch):
    iso = _touch(tmp_path / "g.iso", b"iso" * 10)
    cue = _touch(tmp_path / "h.cue", b'FILE "h.bin" BINARY\n')
    _touch(tmp_path / "h.bin", b"bin" * 10)
    monkeypatch.setattr(discs, "_ensure_image", lambda podman: None)

    def fake_run(argv, **kw):
        script = argv[-1]
        out_dir = next(a.split(":")[0] for a in argv if a.endswith(":/out:z"))
        tmp = script.split("verify -i ")[1].split()[0].replace("/out/", "")
        from pathlib import Path
        if "/in/g.iso" in script:  # the ISO fails
            return subprocess.CompletedProcess(argv, 1)
        Path(out_dir, tmp).write_bytes(b"chd")
        return subprocess.CompletedProcess(argv, 0)

    monkeypatch.setattr(discs.subprocess, "run", fake_run)
    lines = []
    fails = discs.convert(discs.plan([iso, cue], None, True), out=lines.append)
    assert fails == 1
    assert iso.exists() and not (tmp_path / "g.chd").exists()
    assert (tmp_path / "h.chd").read_bytes() == b"chd"
    assert not cue.exists() and not (tmp_path / "h.bin").exists()
    assert not list(tmp_path.glob(".*lume-tmp*"))
    assert any(line.startswith("FAIL g.iso") for line in lines)
    assert any(line.startswith("OK   h.cue -> h.chd") for line in lines)
