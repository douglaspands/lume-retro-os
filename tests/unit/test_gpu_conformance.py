"""lume-gpu 4.5 (D8): `lume gpu conformance`, the conformance gate of each patch: the plan, the
deqp-runner suite and script, the comparison with the baseline of the same console (new
failure, failure that disappeared, crash/hang), the console side with a fake remote, and the
vendored crates of deqp-runner."""

import argparse
import hashlib
import gzip
import hashlib
import io
import json
import subprocess
import tarfile
import tomllib
from pathlib import Path

import pytest

from lume_tool import deqp_stage, gpu_conformance as gc, gpu_corpus

GLES2 = "dEQP-GLES2.functional"


# --- comparison -------------------------------------------------------------------------


def _cmp(base, run, ci=None):
    return gc.compare(base, run, ci)


def test_new_failure_fails_the_gate():
    c = _cmp({f"{GLES2}.a": "Pass", f"{GLES2}.b": "Pass"},
             {f"{GLES2}.a": "Fail", f"{GLES2}.b": "Pass"})
    assert not c.ok
    assert [(ch.test, ch.base, ch.run) for ch in c.regressions] == [(f"{GLES2}.a", "Pass", "Fail")]
    assert c.unchanged == 1
    assert "gate: FAIL" in gc.report(c) and "REGRESSION (passed, now fails): 1" in gc.report(c)


def test_failure_that_disappeared_is_reported_not_gating():
    c = _cmp({f"{GLES2}.a": "Fail", f"{GLES2}.b": "Crash", f"{GLES2}.c": "Timeout"},
             {f"{GLES2}.a": "Pass", f"{GLES2}.b": "Pass", f"{GLES2}.c": "Fail"})
    assert c.ok
    # fail -> pass, crash -> pass, and a hang that became a plain failure
    assert [ch.test for ch in c.fixed] == [f"{GLES2}.a", f"{GLES2}.b", f"{GLES2}.c"]
    assert "gate: PASS" in gc.report(c)


@pytest.mark.parametrize("base,run", [("Pass", "Crash"), ("Pass", "Timeout"), ("Fail", "Crash"),
                                      ("Skip", "Timeout"), ("Pass", "Missing")])
def test_new_crash_or_hang_fails_the_gate(base, run):
    c = _cmp({f"{GLES2}.a": base}, {f"{GLES2}.a": run})
    assert not c.ok and [ch.run for ch in c.hangs] == [run]
    assert "NEW CRASH OR TIMEOUT: 1" in gc.report(c)


def test_a_crash_on_both_sides_is_not_new():
    c = _cmp({f"{GLES2}.a": "Crash", f"{GLES2}.b": "Fail"},
             {f"{GLES2}.a": "Timeout", f"{GLES2}.b": "Fail"})
    assert c.ok and c.still_failing == 2


def test_other_gating_classes():
    base = {f"{GLES2}.skip": "Pass", f"{GLES2}.gone": "Pass", f"{GLES2}.ran": "Skip"}
    run = {f"{GLES2}.skip": "Skip", f"{GLES2}.ran": "Fail", f"{GLES2}.new": "Crash",
           f"{GLES2}.newpass": "Pass"}
    c = _cmp(base, run)
    assert [ch.test for ch in c.lost] == [f"{GLES2}.skip"]           # pass became skip
    assert [ch.test for ch in c.missing] == [f"{GLES2}.gone"]        # not run at all
    assert [ch.test for ch in c.regressions] == [f"{GLES2}.ran"]     # skipped, now fails
    assert [ch.test for ch in c.unbaselined] == [f"{GLES2}.new"]     # failing, no baseline
    assert c.new_passing == 1 and not c.ok


def test_flakes_are_not_gating():
    c = _cmp({f"{GLES2}.a": "Pass", f"{GLES2}.b": "Flake"},
             {f"{GLES2}.a": "KnownFlake", f"{GLES2}.b": "Fail"})
    assert c.ok and len(c.flaky) == 2


def test_mesa_ci_expectations_annotate_the_changes():
    ci = gc.parse_expectations("# comment\n"
                               f"{GLES2}.a,Fail\n"
                               "spec@x@Texture type: GL_R8, extra,Crash\n")
    assert ci == {f"{GLES2}.a": "Fail", "spec@x@Texture type: GL_R8, extra": "Crash"}
    c = _cmp({f"group-{GLES2}.a": "Pass"}, {f"group-{GLES2}.a": "Fail"}, ci)
    # the group- prefix of the plan is not part of Mesa CI's names
    assert c.regressions[0].mesa_ci == "Fail"
    assert "[Mesa CI: Fail]" in gc.report(c)


def test_report_limits_each_class():
    base = {f"{GLES2}.t{i}": "Pass" for i in range(5)}
    c = _cmp(base, {t: "Fail" for t in base})
    text = gc.report(c, limit=2)
    assert "... 3 more" in text


def test_parse_results():
    text = (f"{GLES2}.a,Pass,0.5\n{GLES2}.b,ExpectedFail,1\n"
            f"{GLES2}.c,UnexpectedImprovement(Pass),0\n\n# c\n")
    assert gc.parse_results(text) == {f"{GLES2}.a": "Pass", f"{GLES2}.b": "Fail",
                                      f"{GLES2}.c": "Pass"}
    with pytest.raises(gc.ConformanceError, match="twice"):
        gc.parse_results(f"{GLES2}.a,Pass\n{GLES2}.a,Fail\n")
    with pytest.raises(gc.ConformanceError, match="unknown deqp-runner status"):
        gc.parse_results(f"{GLES2}.a,Great\n")
    with pytest.raises(gc.ConformanceError, match="not a test,status"):
        gc.parse_results("justaname\n")


# --- plan, suite and script ---------------------------------------------------------------


def test_plan_follows_the_boards_of_d8():
    assert gc.BOARDS["r36s"].suites == ("gles2", "gles3", "gles31", "vk")
    assert gc.BOARDS["ga36"].suites == ("gles2",)
    assert gc.BOARDS["ga36"].packages == ("deqp-runner", "deqp-gles")
    assert gc.BOARDS["r36s"].packages == ("deqp-runner", "deqp-gles", "deqp-vk")
    with pytest.raises(gc.ConformanceError, match="'vk' is not run on the ga36"):
        gc.Plan("ga36", ("vk",)).check()
    with pytest.raises(gc.ConformanceError, match="fraction"):
        gc.Plan("r36s", ("gles2",), 0).check()
    with pytest.raises(gc.ConformanceError, match="not a regex"):
        gc.Plan("r36s", ("gles2",), 10, ("dEQP-GLES2.(",)).check()
    p = gc.Plan("r36s", ("gles2", "vk"), 20, ("dEQP-GLES2.functional.shaders.*",))
    assert gc.Plan.from_dict(json.loads(json.dumps(p.as_dict()))) == p


def test_whole_suite_toml():
    text = gc.suite_toml(gc.Plan("ga36", ("gles2",)), "/c/root")
    doc = tomllib.loads(text)
    assert doc["deqp"] == [{
        "deqp": "/c/root/usr/lib/deqp-gles/modules/gles2/deqp-gles2",
        "caselists": ["/c/root/usr/lib/deqp-gles/mustpass/gles2-main.txt"],
        "deqp_args": list(gc.GLES_ARGS)}]


def test_per_patch_fraction_plus_the_groups():
    groups = (r"dEQP-GLES3\.functional\.shaders\..*", "dEQP-VK.glsl.*")
    doc = tomllib.loads(gc.suite_toml(gc.Plan("r36s", ("gles3", "vk"), 25, groups), "/c/root"))
    entries = doc["deqp"]
    assert len(entries) == 4
    gles_fraction, gles_groups, vk_fraction, vk_groups = entries
    assert gles_fraction["fraction"] == 25 and "include" not in gles_fraction
    assert "prefix" not in gles_fraction
    # the groups whole, under their own names, regexes intact through TOML
    assert gles_groups["include"] == list(groups) and gles_groups["prefix"] == "group-"
    assert "fraction" not in gles_groups
    assert vk_fraction["deqp"].endswith("/external/vulkancts/modules/vulkan/deqp-vk")
    assert vk_fraction["caselists"] == ["/c/root/usr/lib/deqp-vk/mustpass/vk-default.txt"]
    assert "deqp_args" not in vk_fraction
    assert vk_groups["prefix"] == "group-"


def test_groups_filter_a_whole_run():
    doc = tomllib.loads(gc.suite_toml(gc.Plan("r36s", ("gles2",), 1, ("a.*",)), "/r"))
    assert len(doc["deqp"]) == 1 and doc["deqp"][0]["include"] == ["a.*"]


def test_run_script():
    s = gc.run_script(gc.Plan("r36s", ("gles2",)), "base", "/storage/.lume-gpu/conformance",
                      jobs=3, timeout=90)
    assert "export EGL_PLATFORM=surfaceless" in s
    assert "export MESA_SHADER_CACHE_DISABLE=true" in s
    line = next(ln for ln in s.splitlines() if "deqp-runner\" suite" in ln)
    assert '--suite "$B/runs/base.toml"' in line and '--output "$OUT/out"' in line
    assert "--jobs 3 --timeout 90" in line
    # every Mesa CI skip and flake file of the board, in order
    assert line.count("--skips") == 3 and line.count("--flakes") == 1
    assert '--skips "$B/lists/skips-0.txt"' in line
    assert s.splitlines()[-1] == 'mv -f "$OUT/exit.tmp" "$OUT/exit"'
    assert subprocess.run(["sh", "-n"], input=s, text=True).returncode == 0
    with pytest.raises(gc.ConformanceError, match="label"):
        gc.run_script(gc.Plan("r36s", ("gles2",)), "Base; rm -rf /")
    with pytest.raises(gc.ConformanceError, match="folder"):
        gc.check_dir("/storage/../etc")


def test_a_driver_to_try_comes_from_ram_and_has_to_be_the_one_that_opens():
    plan = gc.Plan("r36s", ("gles2",))
    s = gc.run_script(plan, "new", driver="libgallium-26.3.1.so", env=("mesa_glthread=true",))
    assert "export mesa_glthread=true" in s.splitlines()
    assert s.index("LD_LIBRARY_PATH=") < s.index("the driver to try is not") < s.index("deqp-runner\" suite")
    assert "mount" not in s and " /usr/lib/libgallium" not in s
    assert subprocess.run(["sh", "-n"], input=s, text=True).returncode == 0
    assert "/proc/$p/maps" in s and "gl-threads=" in s
    plain = gc.run_script(plan, "base")
    assert "the driver to try is not" not in plain and "glthread" not in plain
    # a copy left in RAM by an earlier run would be found first
    assert "rm -f \"$f\"" in plain
    for driver, env in (("../x.so", ()), ("libgallium-26.3.1.so", ("a=b;rm",)), ("", ("a",))):
        with pytest.raises(gc.ConformanceError):
            gc.run_script(plan, "new", driver=driver, env=env)


def test_the_run_ends_on_a_low_battery_or_heat():
    s = gc.run_script(gc.Plan("r36s", ("gles2",)), "base")
    assert f"-lt {gc.LOWEST_BATTERY}" in s and f"-gt {gc.HOTTEST * 1000}" in s
    assert s.index("/proc/self/oom_score_adj") < s.index("deqp-runner")
    # frozen while hot, the runner before the tests, and let go in the other order
    assert gc.RESUME_AT < gc.PAUSE_AT < gc.HOTTEST and f"-gt {gc.PAUSE_AT * 1000}" in s
    assert s.index("kill -STOP $P") < s.index("kill -STOP $(tests)") < s.index("kill -CONT $(tests)") < s.index("kill -CONT $P")
    assert "kill $P" in s and s.index("wait $P") < s.index("echo $? >")


def test_start_sends_the_driver_and_records_it(cache, tmp_path):
    lib = tmp_path / "libgallium-26.3.1.so"
    lib.write_bytes(b"driver")
    sha = hashlib.sha256(b"driver").hexdigest()
    plan = gc.Plan("r36s", ("gles2",))
    r = FakeRemote("r36s", {"&& echo ok": "ok\n", "sha256sum /run": f"{sha}  x\n"})
    rec = gc.start(plan, "new", r, results=cache / "var", driver=lib, env=("mesa_glthread=true",))
    assert rec.driver == sha and rec.env == ["mesa_glthread=true"]
    assert next(v for c, v in r.stdin.items() if f"cat > {gc.DEQP_LIB_DIR}/{lib.name}" in c) == b"driver"
    broken = FakeRemote("r36s", {"&& echo ok": "ok\n", "sha256sum /run": "0  x\n"})
    with pytest.raises(gc.ConformanceError, match="whole"):
        gc.start(plan, "other", broken, results=cache / "var", driver=lib)


def test_vk_runs_in_small_groups_to_bound_the_memory():
    """dEQP-VK in groups of 5000 grew one process to 378 MB and the R36S killed the runner."""
    doc = tomllib.loads(gc.suite_toml(gc.Plan("r36s", ("vk", "gles2"), 10), "/r"))
    vk, gles = doc["deqp"]
    assert vk["tests_per_group"] == 250 and vk["fraction"] == 10
    assert "tests_per_group" not in gles


def test_run_script_asks_panvk_for_the_mali_g31_only_with_vk():
    """dEQP-VK stopped at enumeratePhysicalDevices on the R36S (2026-12-12): PanVK refuses the
    Mali-G31 without PAN_I_WANT_A_BROKEN_VULKAN_DRIVER, which ppsspp-run sets too."""
    flag = "export PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1"
    vk = gc.run_script(gc.Plan("r36s", ("vk",), 10), "base-vk")
    assert flag in vk.splitlines()
    assert vk.index(flag) < vk.index("deqp-runner\" suite")
    assert flag not in gc.run_script(gc.Plan("r36s", ("gles2",)), "base")
    assert flag not in gc.run_script(gc.Plan("ga36", ("gles2",)), "base")


def test_run_script_links_the_unversioned_gl_names_in_tmpfs():
    """dEQP dlopens libEGL.so; the image has only libEGL.so.1 (no mesa-dev), the card is exFAT."""
    s = gc.run_script(gc.Plan("ga36", ("gles2",)), "base")
    lines = s.splitlines()
    start = next(i for i, ln in enumerate(lines) if ln.startswith("L="))
    end = next(i for i, ln in enumerate(lines) if ln.startswith("export LD_LIBRARY_PATH="))
    assert lines[start] == f"L={gc.DEQP_LIB_DIR}" and gc.DEQP_LIB_DIR.startswith("/run/")
    assert end < next(i for i, ln in enumerate(lines) if "deqp-runner\" suite" in ln)
    block = "\n".join(lines[start:end + 1])
    assert '"/usr/lib/$n"' in block and "libEGL.so.1 libGLESv2.so.2" in block
    # the loop itself: links only what exists, named without the last version number
    fake = "\n".join(["set -u", "for n in libEGL.so.1 libGLESv2.so.2 libvulkan.so.1; do",
                      "  [ \"$n\" != libvulkan.so.1 ] && echo \"${n%.*}\"", "done", "true"])
    out = subprocess.run(["sh", "-c", fake], capture_output=True, text=True)
    assert out.returncode == 0 and out.stdout.split() == ["libEGL.so", "libGLESv2.so"]


# --- runs on the PC ---------------------------------------------------------------------


def _write_run(path, results, plan=None, mesa="26.1.6-r100"):
    path.mkdir(parents=True)
    (path / "results.csv").write_text("".join(f"{t},{s},0.1\n" for t, s in results.items()))
    if plan is not None:
        rec = gc.RunRecord(plan=plan.as_dict(), label=path.name, mesa=mesa)
        (path / "meta.json").write_text(json.dumps(rec.__dict__))


def test_compare_runs_needs_the_same_plan(tmp_path):
    p = gc.Plan("r36s", ("gles2",), 10)
    _write_run(tmp_path / "base", {f"{GLES2}.a": "Pass"}, p)
    _write_run(tmp_path / "other", {f"{GLES2}.a": "Pass"}, gc.Plan("r36s", ("gles2",), 20))
    with pytest.raises(gc.ConformanceError, match="different plans"):
        gc.compare_runs(tmp_path / "base", tmp_path / "other")
    _write_run(tmp_path / "patch", {f"{GLES2}.a": "Fail"}, p, mesa="26.2.0-r100")
    seen = []
    c = gc.compare_runs(tmp_path / "base", tmp_path / "patch", out=seen.append)
    assert not c.ok and "D8 compares the same Mesa version" in seen[0]
    with pytest.raises(gc.ConformanceError, match="no results.csv"):
        gc.compare_runs(tmp_path / "base", tmp_path / "none")


def _parser():
    p = argparse.ArgumentParser()
    gpu_corpus.add_parser(p.add_subparsers(dest="command"))
    return p


def test_cli_compare_exit_codes(tmp_path, monkeypatch, capsys):
    p = gc.Plan("ga36", ("gles2",))
    _write_run(tmp_path / "base", {f"{GLES2}.a": "Pass", f"{GLES2}.b": "Fail"}, p)
    _write_run(tmp_path / "good", {f"{GLES2}.a": "Pass", f"{GLES2}.b": "Pass"}, p)
    _write_run(tmp_path / "bad", {f"{GLES2}.a": "Crash", f"{GLES2}.b": "Fail"}, p)
    monkeypatch.setattr(gc, "mesa_ci_fails", lambda board, tarball=None: ({}, "Mesa CI: test"))
    args = _parser().parse_args(["gpu", "conformance", "compare", "--board", "ga36",
                                 str(tmp_path / "base"), str(tmp_path / "good")])
    assert gpu_corpus.main_gpu(args) == 0
    assert "fixed: 1" in capsys.readouterr().out
    args = _parser().parse_args(["gpu", "conformance", "compare", "--board", "ga36",
                                 str(tmp_path / "base"), str(tmp_path / "bad")])
    assert gpu_corpus.main_gpu(args) == 1
    assert "NEW CRASH OR TIMEOUT: 1" in capsys.readouterr().out


def test_mesa_ci_fails_from_the_mesa_tarball(tmp_path):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w:xz") as tar:
        data = f"{GLES2}.x,Fail\n".encode()
        info = tarfile.TarInfo("mesa-9.9.9/src/panfrost/ci/panfrost-g52-fails.txt")
        info.size = len(data)
        tar.addfile(info, io.BytesIO(data))
    tarball = tmp_path / "mesa-9.9.9.tar.xz"
    tarball.write_bytes(raw.getvalue())
    fails, note = gc.mesa_ci_fails("r36s", tarball, "9.9.9")
    assert fails == {f"{GLES2}.x": "Fail"} and "Mali-G52" in note
    assert gc.mesa_ci_fails("r36s", tmp_path / "none.tar.xz", "9.9.9")[0] is None


# --- the console (fake remote) ----------------------------------------------------------


class FakeRemote:
    def __init__(self, board="r36s", answers=None):
        self.board = board
        self.cmds = []
        self.stdin = {}
        self.answers = answers or {}
        self.base = ["ssh", "root@console"]

    def run(self, cmd, stdin=None):
        self.cmds.append(cmd)
        if stdin is not None:
            self.stdin[cmd] = stdin.read_bytes()
        if cmd.startswith("cat /etc/lume/board"):
            return self.board + "\n"
        for key, value in self.answers.items():
            if key in cmd:
                return value
        return ""


@pytest.fixture
def cache(tmp_path, monkeypatch):
    monkeypatch.setenv("LUME_CACHE", str(tmp_path / "cache"))
    return tmp_path


def test_the_console_on_the_cable_must_be_the_board():
    with pytest.raises(gc.ConformanceError, match="is 'ga36', not r36s"):
        gc.check_console(FakeRemote("ga36"), "r36s")


def test_install_sends_the_packages_and_mesa_ci_lists(cache):
    class Pkg:
        def __init__(self, name):
            self.name, self.version = name, "1-r0"
            info = tarfile.TarInfo(f"usr/lib/{name}/f")
            info.size = 10
            self.members = [(info, b"x" * 10)]
            self.files = [info.name]

    tars = {}

    def tar_of(p):
        t = cache / f"{p.name}.tar"
        t.write_bytes(p.name.encode())
        tars[p.name] = t
        return t

    r = FakeRemote("ga36", {"df -Pk": "999999\n"})
    texts = {".gitlab-ci/all-skips.txt": "skip-all\n",
             "src/gallium/drivers/lima/ci/lima-skips.txt": "skip-lima\n",
             "src/gallium/drivers/lima/ci/lima-flakes.txt": "flake-lima\n"}
    versions = gc.install("ga36", r, "/storage/.lume-gpu/conformance", out=lambda s: None,
                          find=lambda n, arch: Pkg(n), tar_of=tar_of, ci_texts=texts)
    assert versions == {"deqp-runner": "1-r0", "deqp-gles": "1-r0"}
    extracts = [c for c in r.cmds if c.startswith("tar -xof - -C")]
    assert len(extracts) == 2
    sent = {c.split("cat > ")[1].split(".tmp")[0]: r.stdin[c] for c in r.stdin if "cat > " in c}
    base = "/storage/.lume-gpu/conformance"
    assert sent[f"{base}/lists/skips-0.txt"] == b"skip-all\n"
    assert sent[f"{base}/lists/skips-1.txt"] == b"skip-lima\n"
    assert sent[f"{base}/lists/flakes-0.txt"] == b"flake-lima\n"
    assert sent[f"{base}/root/VERSIONS"] == b"deqp-runner 1-r0\ndeqp-gles 1-r0\n"
    # written before the command ends: a restart right after must not find half of it
    assert r.cmds[-1] == "sync"

    r = FakeRemote("r36s", {"df -Pk": "999999\n"})
    got = gc.install("r36s", r, "/storage/.lume-test/conformance", out=lambda s: None,
                     find=lambda n, arch: Pkg(n), tar_of=tar_of, ci_texts={}, suites=("gles2", "gles3"))
    assert got == {"deqp-runner": "1-r0", "deqp-gles": "1-r0"}      # not the Vulkan one
    order = [c for c in r.cmds if c.startswith(("mkdir -p /storage/.lume-test", "df -Pk"))]
    assert order[0] == "mkdir -p /storage/.lume-test"
    with pytest.raises(gc.ConformanceError, match="is not run on"):
        gc.install("ga36", FakeRemote("ga36"), find=lambda n, a: Pkg(n), tar_of=tar_of, ci_texts={}, suites=("vk",))


def test_install_refuses_a_full_card(cache):
    class Pkg:
        name, version, files = "deqp-runner", "1", []

        def __init__(self):
            info = tarfile.TarInfo("f")
            info.size = 200 << 20
            self.members = [(info, b"")]

    r = FakeRemote("r36s", {"df -Pk": "1024\n"})
    with pytest.raises(gc.ConformanceError, match="free on the card"):
        gc.install("r36s", r, find=lambda n, a: Pkg(), tar_of=lambda p: None, ci_texts={})


def _caselist_pkg(name: str, files: dict[str, bytes | str], version: str = "0.23.2-r0"):
    """A package of push_hot.find_package's shape with these files."""
    class Pkg:
        pass

    p = Pkg()
    p.name, p.version, p.members = name, version, []
    for path, data in files.items():
        info = tarfile.TarInfo(path)
        b = data.encode() if isinstance(data, str) else data
        info.size = len(b)
        p.members.append((info, b))
    return p


def test_thinned_caselist_reads_an_index_of_zstd_lists():
    """dEQP-VK's vk-default.txt names one list per group, shipped as .txt.zst; every Nth test,
    in the package's order."""
    from compression import zstd

    m = "usr/lib/deqp-vk/mustpass"
    pkg = _caselist_pkg("deqp-vk", {
        f"{m}/vk-default.txt": "vk-default/api.txt\nvk-default/compute.txt\n",
        f"{m}/vk-default/api.txt.zst": zstd.compress(b"dEQP-VK.api.a\ndEQP-VK.api.b\ndEQP-VK.api.c\n"),
        f"{m}/vk-default/compute.txt": "dEQP-VK.compute.a\ndEQP-VK.compute.b\n"})
    assert gc.thinned_caselist(gc.SUITES["vk"], 2, pkg.members) == (
        "dEQP-VK.api.a\ndEQP-VK.api.c\ndEQP-VK.compute.b\n")
    assert gc.thinned_caselist(gc.SUITES["vk"], 1, pkg.members).count("\n") == 5
    missing = _caselist_pkg("deqp-vk", {f"{m}/vk-default.txt": "vk-default/x.txt\n"})
    with pytest.raises(gc.ConformanceError, match="x.txt: not in the package"):
        gc.thinned_caselist(gc.SUITES["vk"], 2, missing.members)


def test_start_refuses_packages_other_than_the_cards(cache):
    r = FakeRemote("r36s", {"&& echo ok": "ok\n", "/root/VERSIONS": "deqp-vk 1.4.4.2-r0\n"})
    old = lambda n, a: _caselist_pkg(n, {}, "1.4.4.1-r0")  # noqa: E731
    with pytest.raises(gc.ConformanceError, match="install again"):
        gc.start(gc.Plan("r36s", ("vk",), 10), "base-vk", r, results=cache / "var", find=old)


def test_start_writes_the_suite_and_the_record(cache):
    base = "/storage/.lume-gpu/conformance"
    r = FakeRemote("r36s", {"&& echo ok": "ok\n", "/root/VERSIONS": "deqp-runner 0.23.2-r0\n",
                            "/lib/apk/db/installed": "26.1.6-r100\n"})
    plan = gc.Plan("r36s", ("gles2",), 10, ("dEQP-GLES2.functional.shaders.*",))
    find = lambda n, arch: _caselist_pkg(n, {  # noqa: E731
        "usr/lib/deqp-gles/mustpass/gles2-main.txt": "".join(f"t{i}\n" for i in range(25))})
    rec = gc.start(plan, "patch-1", r, base, results=cache / "var", find=find)
    assert rec.packages == {"deqp-runner": "0.23.2-r0"} and rec.mesa == "26.1.6-r100"
    meta = json.loads((cache / "var/r36s/patch-1/meta.json").read_text())
    assert meta["plan"] == plan.as_dict()
    # the fraction is a thinned caselist sent with the run, not the runner's fraction; the
    # groups of the patch still run whole from the package's list
    thin = f"{base}/runs/patch-1.gles2.txt"
    assert next(v for c, v in r.stdin.items() if f"cat > {thin}.tmp" in c) == b"t0\nt10\nt20\n"
    toml = tomllib.loads(next(v for c, v in r.stdin.items() if "patch-1.toml" in c).decode())
    assert toml["deqp"][0]["caselists"] == [thin] and "fraction" not in toml["deqp"][0]
    assert toml["deqp"][1]["caselists"] == [f"{base}/root/usr/lib/deqp-gles/mustpass/gles2-main.txt"]
    assert r.cmds[-1].startswith(f"nohup sh {base}/runs/patch-1.sh")
    # a label with results is kept unless --force; a busy console is refused
    (cache / "var/r36s/patch-1/results.csv").write_text("")
    with pytest.raises(gc.ConformanceError, match="already has results"):
        gc.start(plan, "patch-1", r, base, results=cache / "var", find=find)
    busy = FakeRemote("r36s", {"&& echo ok": "ok\n", "pidof deqp-runner": "123\n"})
    with pytest.raises(gc.ConformanceError, match="already running"):
        gc.start(plan, "other", busy, base, results=cache / "var")
    missing = FakeRemote("r36s")
    with pytest.raises(gc.ConformanceError, match="deqp-gles is not on the card"):
        gc.start(plan, "x", missing, base, results=cache / "var")


def test_status_and_fetch(cache):
    r = FakeRemote("r36s", {"/exit": "running\n[100/2000] Pass: 99\n"})
    assert gc.status("base", r) == (None, "[100/2000] Pass: 99")
    r = FakeRemote("r36s", {"/exit": "1\nlast\n"})
    assert gc.status("base", r) == (1, "last")
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w:gz") as tar:
        for name, data in (("runner.log", b"log"), ("out/results.csv", b"a,Pass,1\n"),
                           ("out/failures.csv", b"")):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))

    def run(argv, **kw):
        assert argv[:2] == ["ssh", "root@console"] and "tar -czf -" in argv[-1]
        return subprocess.CompletedProcess(argv, 0, raw.getvalue(), b"")

    dest = gc.fetch("r36s", "base", r, results=cache / "var", run=run)
    assert (dest / "results.csv").read_text() == "a,Pass,1\n"
    assert (dest / "runner.log").read_text() == "log"

    def not_done(argv, **kw):
        return subprocess.CompletedProcess(argv, 1, b"", b"")

    with pytest.raises(gc.ConformanceError, match="no finished run"):
        gc.fetch("r36s", "base", r, results=cache / "var", run=not_done)


# --- deqp-runner's vendored crates ------------------------------------------------------


def _crate(lock=b"# lock v1\n"):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w:gz") as tar:
        for name, data in (("deqp-runner-0.23.2/Cargo.toml", b"[package]\n"),
                           ("deqp-runner-0.23.2/Cargo.lock", lock)):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    return raw.getvalue()


def _aport(tmp_path, crate: bytes):
    aport = tmp_path / "aports/deqp-runner"
    aport.mkdir(parents=True)
    text = (deqp_stage.APORT / "APKBUILD").read_text()
    old = deqp_stage.crate_source(text)[2]
    (aport / "APKBUILD").write_text(text.replace(old, hashlib.sha512(crate).hexdigest()))
    return aport


def test_crate_source_of_the_real_aport():
    name, url, sha = deqp_stage.crate_source((deqp_stage.APORT / "APKBUILD").read_text())
    assert name == "deqp-runner-0.23.2.tar.gz"
    assert url == "https://static.crates.io/crates/deqp-runner/deqp-runner-0.23.2.crate"
    assert sha.startswith("4be11bb55630ce9b")


def test_stage_vendors_the_crates_of_the_cargo_lock(tmp_path):
    crate = _crate()
    aport = _aport(tmp_path, crate)
    distfiles = tmp_path / "distfiles"
    fetched, cargo = [], []

    def fetch(url, dest):
        fetched.append(url)
        dest.write_bytes(crate)

    def run(argv, **kw):
        cargo.append(argv)
        vendor = Path(argv[-1])              # cargo vendor ... <out>
        (vendor / "anyhow-1.0.0").mkdir(parents=True)
        (vendor / "anyhow-1.0.0/.cargo-checksum.json").write_text("{}")

    dest = deqp_stage.stage(aport, distfiles, run=run, fetch=fetch)
    lock = hashlib.sha256(b"# lock v1\n").hexdigest()
    assert (dest / "vendor/anyhow-1.0.0/.cargo-checksum.json").is_file()
    assert (dest / "vendor.lock").read_text().strip() == lock
    assert cargo[0][:4] == ["cargo", "vendor", "--locked", "--versioned-dirs"]
    assert (distfiles / f"deqp-runner-vendor-{lock[:16]}.tar.gz").is_file()
    # again: no download, no cargo, the stage kept
    deqp_stage.stage(aport, distfiles, run=run, fetch=fetch)
    assert len(fetched) == 1 and len(cargo) == 1


def test_stage_refuses_a_crate_that_is_not_the_pinned_one(tmp_path):
    aport = _aport(tmp_path, _crate())
    distfiles = tmp_path / "distfiles"
    distfiles.mkdir()
    (distfiles / "deqp-runner-0.23.2.tar.gz").write_bytes(gzip.compress(b"other"))
    with pytest.raises(deqp_stage.StageError, match="sha512 does not match"):
        deqp_stage.stage(aport, distfiles, run=None, fetch=None)


def test_apkbuild_checks_the_stage_against_its_cargo_lock(tmp_path):
    # prepare() of the aport with the stage of another Cargo.lock: refused
    startdir = tmp_path / "aport"
    (startdir / "stage/vendor").mkdir(parents=True)
    (startdir / "stage/vendor.lock").write_text("0" * 64 + "\n")
    work = tmp_path / "work"
    work.mkdir()
    (work / "Cargo.lock").write_text("lock\n")
    script = (f'startdir="{startdir}"\n. "$1"\n'
              'default_prepare() { :; }\ndie() { echo "die: $*"; exit 1; }\n'
              f'cd "{work}"\nprepare\n')
    apkbuild = str(deqp_stage.APORT / "APKBUILD")
    r = subprocess.run(["sh", "-c", script, "sh", apkbuild], capture_output=True, text=True,
                       env={"PATH": "/usr/bin:/bin"})
    assert r.returncode == 1 and "not the one of this Cargo.lock" in r.stdout
    good = hashlib.sha256(b"lock\n").hexdigest()
    (startdir / "stage/vendor.lock").write_text(good + "\n")
    r = subprocess.run(["sh", "-c", script, "sh", apkbuild], capture_output=True, text=True,
                       env={"PATH": "/usr/bin:/bin"})
    assert r.returncode == 0, r.stdout + r.stderr
    config = (work / ".cargo/config.toml").read_text()
    assert f'directory = "{startdir}/stage/vendor"' in config
