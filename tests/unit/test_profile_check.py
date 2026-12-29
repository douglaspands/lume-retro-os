"""`lume profile-check` (emulator-code-tuning): the GCC messages that mean a lost profile, the ones that do not, where the log of a
package is, and the exit codes."""
import pytest

from lume_tool import cli
from lume_tool import profile_check as pc

FLOW = ("/b/gpu/draw.cpp:12:6: warning: control flow of function 'virtual void Draw::Flush()' does not match its "
        "profile data (counter 'arcs') [-Wcoverage-mismatch]")
COUNTERS = ("/b/gpu/draw.cpp:12:6: warning: number of counters in profile data for function ‘virtual void Draw::Flush()’ "
            "does not match its profile data (counter ‘indirect_call’, expected 10 and have 15) [-Wcoverage-mismatch]")
MISSING = "/b/gpu/cull.c:3:6: warning: profile for function 'cull' not found in profile data [-Wmissing-profile]"
MOVED = ("/b/gpu/draw.cpp:90:6: warning: source locations for function 'void Draw::Begin()' have changed, the profile "
         "data may be out of date [-Wcoverage-mismatch]")


def test_the_two_messages_of_a_lost_profile_count_once():
    r = pc.parse("\n".join(["[1/2] Building", FLOW, COUNTERS, FLOW]))
    assert r.lost == {("/b/gpu/draw.cpp", "virtual void Draw::Flush()")}
    assert not r.without and not r.moved


def test_moved_lines_are_not_a_loss():
    r = pc.parse(MOVED)
    assert r.moved == {("/b/gpu/draw.cpp", "void Draw::Begin()")} and not r.lost and not r.without


def test_a_function_moved_and_lost_is_only_lost():
    r = pc.parse(FLOW + "\n" + FLOW.split("control")[0] + "source locations for function 'virtual void Draw::Flush()' "
                 "have changed, the profile data may be out of date [-Wcoverage-mismatch]")
    assert len(r.lost) == 1 and not r.moved


def test_a_function_without_a_profile_and_an_error_in_color():
    r = pc.parse(MISSING + "\n\x1b[01m\x1b[K" + FLOW.replace("warning:", "\x1b[01;31m\x1b[Kerror:\x1b[m\x1b[K") + "\x1b[m\x1b[K")
    assert r.without == {("/b/gpu/cull.c", "cull")} and len(r.lost) == 1


def test_other_text_is_not_a_message():
    assert pc.parse("echo control flow of function 'x' does not match its profile data\n/b/a.c:1:1: warning: unused 'x'") == pc.Result()


def test_package_log(tmp_path):
    folder = tmp_path / "core"
    (folder / "src").mkdir(parents=True)
    with pytest.raises(pc.ProfileCheckError, match="no package"):
        pc.package_log("core", tmp_path)
    (folder / "APKBUILD").write_text("build() { make; }\n")
    with pytest.raises(pc.ProfileCheckError, match="not built with a profile"):
        pc.package_log("core", tmp_path)
    (folder / "APKBUILD").write_text('CFLAGS="$CFLAGS -fprofile-use=$srcdir/p"\n')
    with pytest.raises(pc.ProfileCheckError, match="--log"):
        pc.package_log("core", tmp_path)
    (folder / "src" / pc.LOG_NAME).write_text(FLOW)
    assert pc.package_log("core", tmp_path) == folder / "src" / pc.LOG_NAME


@pytest.mark.parametrize("text, code", [(FLOW, 1), (COUNTERS, 1), (MOVED, 0), (MISSING, 0), ("", 0)])
def test_exit_code_of_a_log(tmp_path, capsys, text, code):
    log = tmp_path / "build.log"
    log.write_text(text, encoding="utf-8")
    assert cli.main(["profile-check", "--log", str(log)]) == code
    out = capsys.readouterr().out
    assert ("LOST /b/gpu/draw.cpp: virtual void Draw::Flush()" in out) == (code == 1)
    assert ("-Wmissing-profile" in out) == (text != MISSING)      # silence is not proof


def test_nothing_to_read_is_an_error(tmp_path, capsys):
    assert cli.main(["profile-check"]) == 2
    assert cli.main(["profile-check", "--log", str(tmp_path / "none.log")]) == 2
    assert "profile-check:" in capsys.readouterr().err
