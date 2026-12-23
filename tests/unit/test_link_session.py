"""The pure parts of tests/device/link_session.py (lume-link 2.5 and 3.3)."""
from __future__ import annotations

import json
import socket
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "device"))

import link_session  # noqa: E402


def test_the_hello_of_another_version_is_one_line_with_the_frozen_fields():
    line = link_session.hello_line(2)
    assert line.endswith(b"\n") and line.count(b"\n") == 1
    hello = json.loads(line)
    assert (hello["v"], hello["type"], hello["from"]) == (2, "hello", 0)
    assert {"name", "model", "build"} <= set(hello)


def test_missing_reads_only_the_link_lines():
    events = ["10 link OK match 7 started: pads", "11 game OK invite 7: refused here"]
    assert link_session.missing(events, [r"match \d+ started"]) == []
    assert link_session.missing(events, [r"refused here"]) == [r"refused here"]
    assert link_session.missing([], ["x"]) == ["x"]


def test_the_pc_meets_a_member_and_a_center(monkeypatch):
    with socket.create_server(("127.0.0.1", 0)) as free:
        port = free.getsockname()[1]
    monkeypatch.setattr(link_session, "SESSION_PORT", port)
    got = {}
    t = threading.Thread(target=lambda: got.update(member=link_session.meet_member("127.0.0.1", 0)))
    t.start()
    for _ in range(50):     # until the fake centre listens
        try:
            got["center"] = link_session.meet_center("127.0.0.1", 2)
            break
        except ConnectionRefusedError:
            time.sleep(0.05)
    t.join(10)
    assert json.loads(got["member"])["v"] == 2     # what the member said
    assert json.loads(got["center"])["v"] == 0     # what the centre answered
