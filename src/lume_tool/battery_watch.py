"""Battery watch over the cable (battery-tracking D3): a discharge seen from the PC.

The console's own metrics reach the card every `flush` seconds (60 by default), so the last
minute of a discharge that ends in a power cut is lost there. This watch reads the battery over
the cable every `interval` seconds and appends each reading to a CSV on the PC, so the end of
the curve (the voltage at the cut, the last charge the gauge counted) is kept. When the console
stops answering it keeps asking for `after` seconds: a console that comes back by itself is
the power-on loop of P-122, and the summary says so.

The R36S does not charge from the data cable (rk817-charger online=0), so it discharges with
the cable on; the GA36 must be checked first (P-129, battery-tracking 1.4).

    .venv/bin/python -m lume_tool.battery_watch --out var/battery/r36s-discharge.csv

The CSV has: time (UTC ISO), uptime_s, status, capacity, voltage_mv, current_ma,
charge_mah, charge_full_mah, boot (the console's boot counter), answered (1/0).
Privacy: no game name is read or written.
"""
from __future__ import annotations

import argparse
import csv
import datetime as dt
import json
import subprocess
import sys
import time
from pathlib import Path

from lume_tool.push import PushError, cable_host

FIELDS = ("time", "uptime_s", "status", "capacity", "voltage_mv", "current_ma", "charge_mah",
          "charge_full_mah", "boot", "answered")

# one remote shell line: the battery of the console (voltage/current _now, else _avg as the
# RK817), the uptime and the boot counter; key=value pairs, nothing else
REMOTE = (
    "b=$(for d in /sys/class/power_supply/*; do [ \"$(cat $d/type 2>/dev/null)\" = Battery ] && "
    "echo $d && break; done); r() { cat \"$b/$1\" 2>/dev/null; }; "
    "v=$(r voltage_now); [ -n \"$v\" ] || v=$(r voltage_avg); "
    "i=$(r current_now); [ -n \"$i\" ] || i=$(r current_avg); "
    "echo uptime=$(cut -d' ' -f1 /proc/uptime) status=$(r status) capacity=$(r capacity) "
    "voltage=$v current=$i charge=$(r charge_now) full=$(r charge_full) "
    "boot=$(cat /run/lume/logs/boot-n 2>/dev/null)"
)


def parse(text: str) -> dict:
    """The remote line as a reading (mV, mA, mAh; empty strings for missing values)."""
    kv = dict(p.split("=", 1) for p in text.split() if "=" in p)

    def div(k: str) -> str:
        v = kv.get(k, "")
        try:
            return str(int(int(v) / 1000))  # toward zero, as the logd's C division
        except ValueError:
            return ""

    return {"uptime_s": kv.get("uptime", ""), "status": kv.get("status", ""),
            "capacity": kv.get("capacity", ""), "voltage_mv": div("voltage"),
            "current_ma": div("current"), "charge_mah": div("charge"),
            "charge_full_mah": div("full"), "boot": kv.get("boot", ""), "answered": "1"}


def read_console(host: str) -> dict | None:
    cmd = ["ssh", "-o", "UserKnownHostsFile=/dev/null", "-o", "StrictHostKeyChecking=no",
           "-o", "LogLevel=ERROR", "-o", "BatchMode=yes", "-o", "ConnectTimeout=5",
           "-o", "ServerAliveInterval=3", "-o", "ServerAliveCountMax=2", f"root@{host}", REMOTE]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired:
        return None
    if r.returncode != 0 or "uptime=" not in r.stdout:
        return None
    return parse(r.stdout.strip().splitlines()[-1])


def summarize(rows: list[dict], gone_at: str, back_at: str) -> dict:
    """The discharge as numbers: first and last reading, the charge the gauge counted between
    them, the last voltage before the console went away, and whether it came back."""
    answered = [r for r in rows if r["answered"] == "1"]
    out: dict = {"readings": len(answered), "gone_at": gone_at, "came_back_at": back_at}
    if answered:
        first, last = answered[0], answered[-1]
        out.update(first_time=first["time"], last_time=last["time"],
                   first_capacity=first["capacity"], last_capacity=last["capacity"],
                   first_mv=first["voltage_mv"], last_mv=last["voltage_mv"],
                   last_ma=last["current_ma"], charge_full_mah=last["charge_full_mah"])
        try:
            out["counted_mah"] = int(first["charge_mah"]) - int(last["charge_mah"])
        except ValueError:
            out["counted_mah"] = None
        out["min_mv"] = min((int(r["voltage_mv"]) for r in answered if r["voltage_mv"]), default=None)
    return out


def watch(out: Path, host: str, interval: float, after: float, misses: int) -> dict:
    out.parent.mkdir(parents=True, exist_ok=True)
    new = not out.exists()
    rows: list[dict] = []
    gone_at = back_at = ""
    missed = 0
    with out.open("a", newline="") as f:
        w = csv.DictWriter(f, fieldnames=FIELDS)
        if new:
            w.writeheader()
        while True:
            now = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
            r = read_console(host)
            row = r if r else {k: "" for k in FIELDS} | {"answered": "0"}
            row["time"] = now
            w.writerow(row)
            f.flush()
            rows.append(row)
            if r:
                missed = 0
                if gone_at and not back_at:
                    back_at = now
                    print(f"{now} came back (boot {r['boot']})", flush=True)
                    break
                print(f"{now} {r['capacity']}% {r['voltage_mv']} mV {r['current_ma']} mA "
                      f"{r['charge_mah']} mAh {r['status']}", flush=True)
            else:
                missed += 1
                if missed == misses and not gone_at:
                    gone_at = now
                    print(f"{now} the console stopped answering", flush=True)
                if gone_at:
                    t_gone = dt.datetime.strptime(gone_at, "%Y-%m-%dT%H:%M:%SZ").replace(
                        tzinfo=dt.timezone.utc)
                    if (dt.datetime.now(dt.timezone.utc) - t_gone).total_seconds() >= after:
                        break
            time.sleep(interval)
    summary = summarize(rows, gone_at, back_at)
    out.with_suffix(".summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    return summary


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--host", default=None, help="default: the console on the USB cables")
    ap.add_argument("--console", choices=("ga36", "r36s"),
                    help="with several consoles on the cables, the one to watch")
    ap.add_argument("--interval", type=float, default=30.0)
    ap.add_argument("--after", type=float, default=900.0,
                    help="seconds to keep asking after the console went away (P-122)")
    ap.add_argument("--misses", type=int, default=3,
                    help="readings without answer before the console counts as gone")
    a = ap.parse_args(argv)
    try:
        host = a.host or cable_host(a.console)
    except PushError as e:
        ap.error(str(e))
    s = watch(a.out, host, a.interval, a.after, a.misses)
    print(json.dumps(s, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
