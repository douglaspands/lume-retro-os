"""lume-link 4.3: `lume push` and `lume dev` tell "SSH is off in the USB option" (the console
answers on the cable, port 22 refused) from "the console is not connected". All probes are
mocked: no network, no console."""

import pytest

from lume_tool import dev, push

REFUSED = "ssh: connect to host 10.55.8.213 port 22: Connection refused"
TIMEOUT = "ssh: connect to host 10.55.8.213 port 22: Connection timed out"
NO_ROUTE = "ssh: connect to host 10.55.8.213 port 22: No route to host"
UNREACHABLE = "ssh: connect to host 10.55.8.213 port 22: Network is unreachable"


class _Conn:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def _raising(exc):
    def connect(addr, timeout=None):
        raise exc
    return connect


def test_tcp_state_separates_open_refused_and_silent():
    assert push.tcp_state("h", connect=lambda a, timeout=None: _Conn()) == "open"
    assert push.tcp_state("h", connect=_raising(ConnectionRefusedError())) == "refused"
    assert push.tcp_state("h", connect=_raising(TimeoutError())) == "silent"
    assert push.tcp_state("h", connect=_raising(OSError("Network is unreachable"))) == "silent"


@pytest.mark.parametrize("err", [TIMEOUT, NO_ROUTE, UNREACHABLE])
def test_not_connected_is_not_ssh_off(err):
    msg = push.ssh_failure_message("10.55.8.213", err)
    assert "SSH is off" not in msg
    assert msg.startswith("ssh to the console failed")
    assert "cable on its OTG port" in msg


def test_refused_means_ssh_off_with_the_fix():
    msg = push.ssh_failure_message("10.55.8.213", REFUSED)
    assert msg == push.SSH_OFF_MESSAGE
    assert "Settings > USB" in msg and "SSH is off" in msg


def test_without_error_text_the_tcp_probe_decides():
    assert push.ssh_failure_message("10.55.8.213", "", probe=lambda a: "refused") \
        == push.SSH_OFF_MESSAGE
    for state in ("silent", "open"):
        msg = push.ssh_failure_message("10.55.8.213", "", probe=lambda a, s=state: s)
        assert msg.startswith("ssh to the console failed: no answer")
    # no error text and no probe: nothing is guessed, and no network is touched
    assert push.ssh_failure_message("10.55.8.213", "").startswith("ssh to the console failed")


def test_the_forwarded_vm_has_no_usb_option():
    # `lume vm --ssh` is HOST:PORT: a refusal there is the vm not running, not the USB option
    assert not push.ssh_is_off("127.0.0.1:2222", REFUSED)
    assert not push.ssh_is_off("127.0.0.1:2222", "", probe=lambda a: "refused")
    assert "SSH is off" not in push.ssh_failure_message("127.0.0.1:2222", REFUSED)


class _Done:
    def __init__(self, rc=0, out=b"", err=b""):
        self.returncode, self.stdout, self.stderr = rc, out, err


def _fake_ssh(monkeypatch, err):
    monkeypatch.setattr(push.subprocess, "run", lambda *a, **k: _Done(255, err=err.encode()))
    monkeypatch.setattr(push.sshmux, "options", lambda *a, **k: [])


def test_push_remote_says_ssh_is_off(monkeypatch):
    _fake_ssh(monkeypatch, REFUSED)
    with pytest.raises(push.PushError, match="SSH is off on the console") as e:
        push.Remote("10.55.8.213").run("true")
    assert "Settings > USB" in str(e.value)


def test_push_remote_says_not_connected(monkeypatch):
    _fake_ssh(monkeypatch, TIMEOUT)
    with pytest.raises(push.PushError, match="ssh to the console failed") as e:
        push.Remote("10.55.8.213").run("true")
    assert "SSH is off" not in str(e.value)


def test_main_push_prints_the_ssh_off_error(monkeypatch, capsys):
    _fake_ssh(monkeypatch, REFUSED)
    # the build check runs first: give the push a build so it reaches the console
    monkeypatch.setattr(push, "images_dir", lambda target: _NoBuild())
    monkeypatch.setattr(push.manifests, "read_boot_list", lambda p: [])
    assert push.main_push("latest", True, host="10.55.8.213") == 1
    assert "SSH is off" in capsys.readouterr().err


class _NoBuild:
    """images_dir(...) / build -> a folder whose boot list exists (push reaches the console)."""

    def __truediv__(self, build):
        return _Build()


class _Build:
    name = "latest"

    def resolve(self):
        return self

    def __truediv__(self, name):
        return _Exists()


class _Exists:
    def exists(self):
        return True


def test_dev_run_capture_says_ssh_is_off_or_not_connected(monkeypatch):
    monkeypatch.setattr(dev.subprocess, "run",
                        lambda *a, **k: _Done(255, err=REFUSED.encode()))
    with pytest.raises(dev.DevError, match="SSH is off on the console"):
        dev.run_capture("10.55.8.213", "true")
    monkeypatch.setattr(dev.subprocess, "run",
                        lambda *a, **k: _Done(255, err=NO_ROUTE.encode()))
    with pytest.raises(dev.DevError, match="ssh to the console failed: .*No route to host"):
        dev.run_capture("10.55.8.213", "true")


def test_dev_run_script_and_check_say_ssh_is_off():
    with pytest.raises(dev.DevError, match="SSH is off on the console"):
        dev.run_script("10.55.8.213", "true",
                       run=lambda *a, **k: _Done(255, err=REFUSED.encode()))


def test_dev_wait_tells_ssh_off_from_not_connected(monkeypatch, capsys):
    monkeypatch.setattr(dev, "wait_for_console", lambda *a, **k: False)
    monkeypatch.setattr(dev, "Remote", lambda host: type("R", (), {
        "drop_channel": lambda self: None})())
    assert dev.cmd_wait("10.55.8.213", 1, probe=lambda a: "refused") == 1
    assert "SSH is off" in capsys.readouterr().err
    assert dev.cmd_wait("10.55.8.213", 1, probe=lambda a: "silent") == 1
    err = capsys.readouterr().err
    assert "SSH is off" not in err and "no answer from 10.55.8.213" in err
