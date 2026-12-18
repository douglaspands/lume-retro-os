"""Experiment builds (distro-upgrade 1.2, design D1): `lume build --experiment` archives an
image, fragment or kernel build without moving `latest`, so a plain `lume push` and
`lume flash` keep sending the latest build and only `--build <id>` sends the experiment."""

import json
from pathlib import Path

import pytest

from lume_tool import archive, build, cli, flash, version
from lume_tool import fragment_build as fb
from lume_tool.targets import IMAGES, get_image

BASE = version.BuildVersion("20261218-010000", "2026-12-18T01:00:00", "abc", False)
EXPERIMENT = version.BuildVersion("20261218-020000", "2026-12-18T02:00:00", "abc", False)


def _file(path: Path, data: bytes = b"x") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return path


def _archive_vm(tmp_path, v, latest=True):
    work = tmp_path / "work" / v.build_id
    img = _file(work / "vm.img", v.build_id.encode() * 100)
    _file(work / "manifest.txt", b"# arch: x86_64\n")
    return archive.archive_image(get_image("vm"), img, v, {}, latest=latest)


@pytest.fixture
def out(tmp_path, monkeypatch):
    monkeypatch.setenv("LUME_OUT", str(tmp_path / "out"))
    return tmp_path / "out"


def test_archive_image_experiment_keeps_latest(tmp_path, out):
    base = _archive_vm(tmp_path, BASE)
    exp = _archive_vm(tmp_path, EXPERIMENT, latest=False)
    assert exp.is_dir() and (exp / "SHA256SUMS").is_file()
    assert (archive.images_dir(get_image("vm")) / "latest").resolve() == base
    # flash without --build takes latest; with --build the experiment
    assert flash.find_build(get_image("vm"))[0] == base
    assert flash.find_build(get_image("vm"), EXPERIMENT.build_id)[0] == exp


def test_archive_image_experiment_without_any_latest(tmp_path, out):
    _archive_vm(tmp_path, EXPERIMENT, latest=False)
    assert not (archive.images_dir(get_image("vm")) / "latest").exists()


def _fake_vm_build(tmp_path, monkeypatch, v):
    monkeypatch.setattr(build.version, "current", lambda: v)
    monkeypatch.setattr(build, "build_noarch_fragments", lambda rebuild, timer: None)
    monkeypatch.setattr(build, "build_layer", lambda *a, **k: None)
    monkeypatch.setattr(build, "_layer_info", lambda target: {})
    monkeypatch.setattr(build, "_alpine", lambda: "3.25")

    def fake_image(target, v, language="en"):
        img = _file(tmp_path / "work" / v.build_id / "vm.img", v.build_id.encode())
        _file(img.parent / "manifest.txt", b"# arch: x86_64\n")
        return img

    monkeypatch.setattr(build.image, "build_image", fake_image)


@pytest.mark.parametrize("experiment", [False, True])
def test_build_image_target_experiment(tmp_path, out, monkeypatch, capsys, experiment):
    base = _archive_vm(tmp_path, BASE)
    _fake_vm_build(tmp_path, monkeypatch, EXPERIMENT)
    build.build_image_target(get_image("vm"), experiment=experiment)
    dest = archive.images_dir(get_image("vm")) / EXPERIMENT.build_id
    info = json.loads((dest / "build.json").read_text())
    latest = (archive.images_dir(get_image("vm")) / "latest").resolve()
    if experiment:
        assert info["experiment"] is True
        assert latest == base
        assert f"latest stays {BASE.build_id}" in capsys.readouterr().out
    else:
        assert "experiment" not in info
        assert latest == dest


def _console_base(tmp_path):
    d = archive.images_dir(IMAGES["console"]) / BASE.build_id
    _file(d / "build.json", b'{"language": "pt"}\n')
    (d.parent / "latest").symlink_to(d.name)
    return d


@pytest.mark.parametrize("experiment", [False, True])
def test_fragment_build_experiment(tmp_path, out, monkeypatch, capsys, experiment):
    from lume_tool import image, slots

    base = _console_base(tmp_path)
    monkeypatch.setattr(version, "current", lambda: EXPERIMENT)
    monkeypatch.setattr(build, "build_fragment_layer", lambda *a, **k: None)
    monkeypatch.setattr(build, "_layer_info", lambda target: {})
    monkeypatch.setattr(build, "_alpine", lambda: "3.25")
    monkeypatch.setattr(build, "console_bootloaders", lambda: {})
    monkeypatch.setattr(slots, "rebuilt_slots", lambda d: [])
    monkeypatch.setattr(image, "ga36_android_boot_images", lambda out: {})
    work = tmp_path / "work"

    def fake_set(v, language="en"):
        _file(work / image.IMAGE_PARTS, b"parts\n")
        return _file(work / image.BOOT_LIST, b"ab  VERSION\n")

    monkeypatch.setattr(image, "write_console_set", fake_set)
    plan = fb.FragmentPlan(fragments=("lume-core",), consoles=("ga36",), noarch=(),
                           packages={"ga36": ("lume-core",)}, slots={"ga36": ("lume",)},
                           stage1=())
    timer = build.StageTimer()
    dest = fb._run(plan, "pt", timer, [], experiment)
    info = json.loads((dest / "build.json").read_text())
    latest = (archive.images_dir(IMAGES["console"]) / "latest").resolve()
    printed = capsys.readouterr().out
    if experiment:
        assert info["experiment"] is True and latest == base
        assert f"lume push --build {EXPERIMENT.build_id}" in printed
    else:
        assert "experiment" not in info and latest == dest.resolve()
        assert "send it with: lume push\n" in printed


@pytest.mark.parametrize("argv, experiment", [
    (["build", "console"], False),
    (["build", "console", "--experiment"], True),
])
def test_cli_passes_experiment_to_the_image_build(monkeypatch, argv, experiment):
    seen = {}
    monkeypatch.setattr(build, "build_image_target",
                        lambda image, language="en", experiment=False:
                        seen.update(image=image.name, experiment=experiment))
    monkeypatch.setattr(cli, "_heat_guarded", lambda fn: fn())
    assert cli.main(argv) == 0
    assert seen == {"image": "console", "experiment": experiment}


def test_cli_passes_experiment_to_a_fragment_or_kernel_build(monkeypatch):
    seen = {}
    monkeypatch.setattr(fb, "build_fragments",
                        lambda names, console=None, language=None, experiment=False:
                        seen.update(names=names, console=console, experiment=experiment))
    monkeypatch.setattr(cli, "_heat_guarded", lambda fn: fn())
    assert cli.main(["build", "kernel", "--console", "ga36", "--experiment"]) == 0
    assert seen == {"names": ["kernel"], "console": "ga36", "experiment": True}


def test_cli_passes_experiment_to_build_all(monkeypatch):
    from lume_tool import release

    seen = {}
    monkeypatch.setattr(release, "build_all",
                        lambda language="en", experiment=False:
                        seen.update(experiment=experiment) or 0)
    monkeypatch.setattr(cli, "_heat_guarded", lambda fn: fn())
    assert cli.main(["build", "--all", "--experiment"]) == 0
    assert seen == {"experiment": True}


def test_release_build_all_passes_experiment(monkeypatch, tmp_path):
    from lume_tool import release

    monkeypatch.setenv("LUME_OUT", str(tmp_path / "out"))
    calls = []
    monkeypatch.setattr(release, "_build",
                        lambda name, language="en", experiment=False:
                        calls.append((name, experiment)))
    release.build_all(test=lambda: 0, experiment=True)
    assert calls == [("vm", True), ("console", True)]


def test_help_mentions_experiment(capsys):
    with pytest.raises(SystemExit):
        cli.main(["build", "--help"])
    assert "--experiment" in capsys.readouterr().out
