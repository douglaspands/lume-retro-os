"""`lume dev ctl` (lume-integration 2.2, D4): the PC runs the console's own `lume-ctl` over the
cable with a fake ssh; nothing of lume-ctl's logic lives on the PC."""

import argparse
import subprocess

import pytest

from lume_tool import dev, push
from lume_tool.cli import _parser


def test_the_words_are_quoted_for_the_console_shell():
    assert dev.ctl_command(["status"]) == "lume-ctl status"
    assert dev.ctl_command([]) == "lume-ctl"
    assert dev.ctl_command(["net", "forget", "My Home; reboot"]) == "lume-ctl net forget 'My Home; reboot'"


@pytest.fixture
def fake_ssh(monkeypatch):
    """ssh as dev builds it, recorded; the remote exit code is the one given."""
    calls = []

    def argv(host, cmd, tty=False):
        return ["ssh", *(["-tt"] if tty else []), host, cmd]

    def call(argv, **kw):
        calls.append((argv, kw))
        return calls_rc[0]
    calls_rc = [0]
    monkeypatch.setattr(dev, "ssh_argv", argv)
    monkeypatch.setattr(dev.subprocess, "call", call)
    return calls, calls_rc


def test_ctl_runs_lume_ctl_and_passes_its_exit_code(fake_ssh):
    calls, rc = fake_ssh
    assert dev.cmd_ctl("10.55.8.213", ["status"]) == 0
    rc[0] = 3                                   # lume-ctl: service not running
    assert dev.cmd_ctl("10.55.8.213", ["power", "reload"]) == 3
    assert calls == [
        (["ssh", "10.55.8.213", "lume-ctl status"], {"stdin": subprocess.DEVNULL}),
        (["ssh", "10.55.8.213", "lume-ctl power reload"], {"stdin": subprocess.DEVNULL}),
    ]


def test_watch_runs_on_a_terminal_so_ctrl_c_ends_it_on_the_console(fake_ssh):
    calls, _ = fake_ssh
    assert dev.cmd_ctl("10.55.8.213", ["watch", "power"]) == 0
    assert calls == [(["ssh", "-tt", "10.55.8.213", "lume-ctl watch power"], {"stdin": None})]


@pytest.fixture
def ga36_on_cable(monkeypatch, fake_ssh):
    """The GA36 answers the identification; nothing else runs through run_capture."""
    def run_capture(host, cmd):
        if cmd == push.IDENTIFY:
            return "ga36\narmv7l\n"
        raise AssertionError(f"ran on the console: {cmd}")
    monkeypatch.setattr(dev, "run_capture", run_capture)
    return fake_ssh[0]


def _args(console=None, *words):
    return argparse.Namespace(dev_command="ctl", host=None, console=console, args=list(words))


def test_dev_ctl_says_the_console_and_refuses_the_other_one(ga36_on_cable, capsys):
    assert dev.main_dev(_args("ga36", "status")) == 0
    assert ga36_on_cable[-1][0][-1] == "lume-ctl status"
    assert "console: GA36" in capsys.readouterr().err
    n = len(ga36_on_cable)
    assert dev.main_dev(_args("r36s", "status")) == 1
    assert "error: the console on the cable is the GA36, not the R36S" in capsys.readouterr().err
    assert len(ga36_on_cable) == n, "nothing ran on the wrong console"


def test_cli_parses_dev_ctl():
    p = _parser()
    a = p.parse_args(["dev", "ctl", "status", "power"])
    assert a.dev_command == "ctl" and a.args == ["status", "power"]
    a = p.parse_args(["dev", "ctl", "--console", "r36s", "link", "cancel", "invite=7"])
    assert a.console == "r36s" and a.args == ["link", "cancel", "invite=7"]
    a = p.parse_args(["dev", "ctl", "--host", "127.0.0.1:2222", "watch"])
    assert a.host == "127.0.0.1:2222" and a.args == ["watch"]
