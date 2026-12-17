import pytest


@pytest.fixture(autouse=True)
def _no_ssh_mux_by_default(monkeypatch, tmp_path):
    """The ssh channel (lume_tool.sshmux) is off in the unit tests unless a test turns it on, and
    never touches the repository's cache/ssh."""
    monkeypatch.setenv("LUME_SSH_MUX", "0")
    monkeypatch.setenv("LUME_SSH_DIR", str(tmp_path / "ssh"))


@pytest.fixture(autouse=True)
def _own_jobs_learning(monkeypatch, tmp_path):
    """The learned build parallelism (lume_tool.jobs, <cache>/build-jobs.json) of the PC is
    never read nor written by a test: a fake heat abort once taught the real file 4 jobs."""
    from lume_tool import jobs
    path = tmp_path / "jobs-learning" / jobs.LEARN_FILE_NAME
    monkeypatch.setattr(jobs, "learn_file", lambda: path)


@pytest.fixture(autouse=True)
def _no_cable_networks_by_default(monkeypatch):
    """The PC's USB cable networks (push.cable_addresses, `ip addr`) are never read by a
    test: none are up, so the tools fall back to CONSOLE_ADDR, as the tests expect. The
    tests of the discovery pass the `ip` output themselves."""
    from lume_tool import push
    real = push.cable_addresses
    monkeypatch.setattr(push, "cable_addresses",
                        lambda ip_output=None: [] if ip_output is None else real(ip_output))


@pytest.fixture(autouse=True)
def _no_repo_resign_by_default(monkeypatch):
    """The one-time signing again of out/repo (packages.resign_published, a container) is
    off in the unit tests; test_resign_published.py turns it on with fakes."""
    from lume_tool import packages
    monkeypatch.setattr(packages, "_resign_done", True)
