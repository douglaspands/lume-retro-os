"""A match of two RetroArch on this PC, without and with patches 0041 (fewer states when they are big)
and 0042 (a state taken during a stall). The versions of netplay_build.sh are `before` and `after`.

  netplay.py <folder of netplay_build.sh> [seconds of each match]

Each match has the states of a PlayStation (4.25 MB) or of a small system (256 KB), buttons that never
stop on both sides, and a cable in between that delays, or that stops for a while. What must hold: once
the match is going the states compared are always the same, it does not end, and with 0041 the big
states take less memory while the small ones are as before. A member without 0042 is often one frame off
right after it joins, until the state is sent again (or to the end); with it, never. Ends with 1 when something is not as expected.
"""
import os
import re
import signal
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

CONFIG = """\
video_driver = "null"
audio_driver = "null"
input_driver = "test"
input_joypad_driver = "null"
menu_driver = "null"
vrr_runloop_enable = "true"
pause_nonactive = "false"
config_save_on_exit = "false"
network_cmd_enable = "false"
netplay_public_announce = "false"
netplay_nat_traversal = "false"
netplay_use_mitm_server = "false"
netplay_allow_pausing = "false"
netplay_input_latency_frames_min = "2"
netplay_input_latency_frames_range = "2"
netplay_check_frames = "30"
log_verbosity = "true"
"""
INFO = 'corename = "state test"\nsavestate = "true"\nsavestate_features = "deterministic"\n'
BIG, SMALL = 4352, 256
# host, member, KB of the state, delay of the cable in ms, (every s, stops for ms)
MATCHES = [("before", "before", BIG, 1, None), ("after", "after", BIG, 1, None),
           ("after", "after", BIG, 40, None), ("before", "before", BIG, 1, (4, 700)), ("after", "after", BIG, 1, (4, 700)),
           ("after", "before", BIG, 1, (4, 700)), ("before", "after", BIG, 1, (4, 700)),
           ("before", "before", SMALL, 1, (4, 700)), ("after", "after", SMALL, 1, (4, 700))]
JOINED = 400    # the frame from which a state that differs is a fault
JOINS = 8       # short matches of each version, for how often the state is sent again


class Cable:
    """A relay between the member and the host, each byte `delay` ms late; stopped now and then."""

    def __init__(self, to, delay, stops):
        self.to, self.delay, self.stops = to, delay / 1000, stops
        self.start = time.monotonic()
        self.listener = socket.create_server(("127.0.0.1", 0))
        self.port = self.listener.getsockname()[1]
        threading.Thread(target=self.accept, daemon=True).start()

    def accept(self):
        near, _ = self.listener.accept()
        far = socket.create_connection(("127.0.0.1", self.to))
        for a, b in ((near, far), (far, near)):
            for s in (a, b):
                s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
            queue, ready = [], threading.Condition()
            threading.Thread(target=self.read, args=(a, queue, ready), daemon=True).start()
            threading.Thread(target=self.write, args=(b, queue, ready), daemon=True).start()

    def due(self):
        now = time.monotonic()
        at = now + self.delay
        if self.stops:
            every, stop = self.stops[0], self.stops[1] / 1000
            phase = (now - self.start) % every
            if phase > every - stop:
                at = max(at, now + every - phase)
        return at

    def read(self, sock, queue, ready):
        try:
            while data := sock.recv(65536):
                with ready:
                    queue.append((self.due(), data))
                    ready.notify()
        except OSError:
            pass
        with ready:
            queue.append((0, b""))
            ready.notify()

    def write(self, sock, queue, ready):
        while True:
            with ready:
                while not queue:
                    ready.wait()
                at, data = queue.pop(0)
            if not data:
                sock.close()
                return
            time.sleep(max(0, at - time.monotonic()))
            try:
                sock.sendall(data)
            except OSError:
                return


def free_port():
    with socket.create_server(("127.0.0.1", 0)) as s:
        return s.getsockname()[1]


def open_console(folder, name, version, kb, seed, args, more):
    env = dict(os.environ, **more, HOME=str(folder / "home"), RA_TEST_STATE_KB=str(kb), RA_TEST_SEED=str(seed))
    log = open(folder / name, "w")
    return subprocess.Popen([folder / "lib/ld-musl-x86_64.so.1", "--library-path", folder / "lib", folder / f"retroarch-{version}",
                             "-v", "-c", folder / "netplay.cfg", "-L", folder / "state_core_libretro.so", *args], env=env, stdout=log, stderr=subprocess.STDOUT)


def peak_mb(p):
    text = Path(f"/proc/{p.pid}/status").read_text()
    return int(re.search(r"VmHWM:\s+(\d+)", text)[1]) // 1024 if "VmHWM" in text else 0


def match(folder, number, host, member, kb, delay, stops, seconds, more=({}, {}), hiccup=0):
    port = free_port()
    cable = Cable(port, delay, stops)
    names = [f"match{number}-host.txt", f"match{number}-member.txt"]
    a = open_console(folder, names[0], host, kb, 11, ["--host", "--port", str(port)], more[0])
    time.sleep(1.5)
    b = open_console(folder, names[1], member, kb, 29, ["--connect", "127.0.0.1", "--port", str(cable.port)], more[1])
    if hiccup:      # the host stands still for this many seconds, once
        time.sleep(seconds / 3)
        a.send_signal(signal.SIGSTOP)
        time.sleep(hiccup)
        a.send_signal(signal.SIGCONT)
        time.sleep(seconds * 2 / 3)
    else:
        time.sleep(seconds)
    alive = a.poll() is None and b.poll() is None
    memory = [peak_mb(p) if p.poll() is None else 0 for p in (a, b)]
    for p in (b, a):
        p.kill()
        p.wait()
    out = []
    for name, mb in zip(names, memory):
        text = (folder / name).read_text(errors="replace")
        # (a state taken ahead of the running frame counts as -1 of them, in 32 bits)
        rows = [[int(x) if int(x) < 1 << 31 else 0 for x in r] for r in re.findall(
            r"Lume stats: (\d+) frames, (\d+) rollbacks replaying (\d+) frames in \d+ ms, stalled \d+ \(latency \d+, server \d+, fast (\d+)\)", text)]
        other = [int(f) for f in re.findall(r"Lume check: desync at frame (\d+)", text)]
        out.append({"mb": mb, "same": text.count("Lume check: same state"), "joining": sum(f < JOINED for f in other),
                    "desync": sum(f >= JOINED for f in other),
                    "frames": sum(r[0] for r in rows), "rollbacks": sum(r[1] for r in rows), "replayed": sum(r[2] for r in rows),
                    "stalled": sum(r[3] for r in rows), "seconds": 5 * len(rows)})
    return alive, out


def main(folder, seconds):
    (folder / "netplay.cfg").write_text(CONFIG + f'libretro_info_path = "{folder}"\n')
    (folder / "state_core_libretro.info").write_text(INFO)
    (folder / "home").mkdir(exist_ok=True)
    bad, seen = [], {}

    def expect(ok, text):
        print("ok  " if ok else "FAIL", text, flush=True)
        if not ok:
            bad.append(text)

    for i, (host, member, kb, delay, stops) in enumerate(MATCHES):
        alive, (a, b) = match(folder, i, host, member, kb, delay, stops, seconds)
        seen[host, member, kb, delay, stops] = a, b
        label = f"{host} x {member}, {kb} KB, {delay} ms" + (f", stops {stops[1]} ms every {stops[0]} s" if stops else "")
        print(label, "\n   host  ", a, "\n   member", b)
        expect(alive, f"{label}: the match goes on")
        # only the member compares: the host sends its sums. One every 30 frames
        text = f"{label}: {b['same']} states compared and the same, {b['desync']} not ({b['joining']} while joining)"
        if member == "before" and kb == BIG:    # the fault of 0042: shown, not judged
            print("note", text)
        else:
            expect(b["same"] >= seconds and not b["desync"] + b["joining"], text)
        if stops or delay > 1:
            expect(a["replayed"] + b["replayed"] > 100, f"{label}: {a['replayed'] + b['replayed']} frames done again")
        if stops and kb == BIG and "after" in (host, member):
            expect(a["stalled"] + b["stalled"] > 0, f"{label}: a console waited for the other")
    good, stop = (1, None), (1, (4, 700))
    old, new = (seen[v, v, BIG, *good] for v in ("before", "after"))
    expect(new[0]["mb"] < old[0]["mb"] - 350 and new[1]["mb"] < old[1]["mb"] - 170,
           f"memory of the big states: host {old[0]['mb']} to {new[0]['mb']} MB, member {old[1]['mb']} to {new[1]['mb']} MB")
    old, new = (seen[v, v, SMALL, *stop] for v in ("before", "after"))
    expect(all(abs(x["mb"] - y["mb"]) < 10 for x, y in zip(old, new)), "memory of the small states: as before")
    joins = {v: [match(folder, f"join-{v}-{i}", v, v, BIG, 1, None, 9)[1][1] for i in range(JOINS)] for v in ("before", "after")}
    again = {v: sum(m["joining"] > 0 for m in rows) for v, rows in joins.items()}
    print(f"joins: the state sent again in {again['before']} of {JOINS} before, {again['after']} of {JOINS} after")
    expect(not again["after"] and not any(m["desync"] for m in joins["after"]) and again["before"] > 0,
           "joins: always the same with 0042, and not without it")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]).resolve(), int(sys.argv[2]) if len(sys.argv) > 2 else 25))
