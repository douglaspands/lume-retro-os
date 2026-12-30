"""build-speed task 10.1 (design D20, spec boot-runtime): OpenRC starts the services in
parallel, and the ones no game uses start after the frontend. The order is read from the
depend() of each init script of the repo (and the conf.d of the packaged ones), as OpenRC
does; the boot log order itself is proven on the consoles."""

import re
import subprocess

from lume_tool.paths import REPO_ROOT

ROOTFS = REPO_ROOT / "rootfs"
# the files of the image come from the overlay or from the noarch fragments (same paths)
TREES = (ROOTFS / "overlay", *sorted((REPO_ROOT / "aports").glob("lume-*/files")))
CONFIGURE = (ROOTFS / "configure.sh").read_text()

# depend() of the init scripts that come from Alpine 3.25 packages (not in the repo), only the
# edges inside the default runlevel (alsa also has need localmount and after bootmisc, modules,
# coldplug: all outside it; read from the 3.25 -openrc packages, 2026-12-18)
PACKAGED = {
    "dbus": {"need": ["localmount"], "after": ["bootmisc"]},
    "networkmanager": {"need": ["dbus"], "provide": ["net"]},
    "bluetooth": {"need": ["dbus", "localmount", "hostname"],
                  "after": ["coldplug", "udev-postmount"]},
    "seatd": {}, "alsa": {},
}

# What no game uses: started after the frontend
LATE = ("lume-playlists", "lume-index", "lume-card",
        "lume-sleep", "lume-netd", "lume-btd", "lume-hwsummary", "lume-coldplug-late")
# Started by lume-netd and lume-btd when a USB dongle is there, in no runlevel
# (emulator-code-tuning 7.14)
ON_DEMAND = ("dbus", "networkmanager", "bluetooth")
# The cable: no order with the frontend, neither waits for the other (fast-boot D5)
BESIDE = ("lume-usb",)
# What a game uses: started before the frontend
EARLY = ("seatd", "alsa", "lume-mixer", "lume-jack", "lume-persist", "lume-logd",
         "lume-savesync", "lume-input")
# Only the vm has them: both start before the frontend
VM_ONLY = ("lume-hostshare", "lume-selftest")


def default_runlevel():
    names = set()
    for body in re.findall(r'^for s in ([^;]*); do\n\tadd "\$s" default\n', CONFIGURE, re.M):
        names.update(body.replace("\\\n", " ").split())
    names.update(re.findall(r"\badd ([a-z][\w-]*) default\b", CONFIGURE))
    return names


def init_script(name):
    """The init script in the overlay, or in an aport of the repo (aports/<pkg>/<name>.initd)."""
    for tree in TREES:
        if (tree / "etc/init.d" / name).exists():
            return tree / "etc/init.d" / name
    return next((REPO_ROOT / "aports").glob(f"*/{name}.initd"), None)


def deps_of(name):
    path = init_script(name)
    if path:
        body = re.search(r"^depend\(\) \{\n(.*?)^\}", path.read_text(), re.S | re.M)
        deps = {}
        for line in (body.group(1) if body else "").splitlines():
            kind, *args = line.split()
            deps.setdefault(kind, []).extend(args)
    else:
        deps = {k: list(v) for k, v in PACKAGED[name].items()}
    for tree in TREES:
        confd = tree / "etc/conf.d" / name
        if confd.exists():
            for kind, value in re.findall(r'^rc_(need|use|after|before)="([^"]*)"$',
                                          confd.read_text(), re.M):
                deps.setdefault(kind, []).extend(value.split())
    return deps


def start_graph(names):
    """Edges a -> b: a starts before b (only between services of the runlevel)."""
    provides = {p: n for n in names for p in deps_of(n).get("provide", [])}
    edges = {n: set() for n in names}
    for n in names:
        for kind, args in deps_of(n).items():
            for a in (provides.get(a, a) for a in args):
                if a not in names or a == n:
                    continue
                if kind in ("need", "use", "want", "after"):
                    edges[a].add(n)
                elif kind == "before":
                    edges[n].add(a)
    return edges


def reaches(edges, a, b):
    seen, todo = set(), [a]
    while todo:
        n = todo.pop()
        for m in edges[n]:
            if m == b:
                return True
            if m not in seen:
                seen.add(m)
                todo.append(m)
    return False


NAMES = default_runlevel()
EDGES = start_graph(NAMES)


def test_openrc_runs_the_services_in_parallel():
    assert "sed -i -e 's/^#*rc_parallel=.*/rc_parallel=\"YES\"/' /etc/rc.conf" in CONFIGURE
    assert "grep -qx 'rc_parallel=\"YES\"' /etc/rc.conf || echo 'rc_parallel=\"YES\"' >> /etc/rc.conf" \
        in CONFIGURE


def test_every_service_of_the_default_runlevel_is_known():
    for name in NAMES:
        assert init_script(name) or name in PACKAGED, name
    for name in LATE + EARLY + BESIDE + ("frontend", "lume-ssh-wifi") + VM_ONLY:
        assert name in NAMES, name
    assert not set(ON_DEMAND) & NAMES


def test_no_dependency_cycle():
    for name in NAMES:
        assert not reaches(EDGES, name, name), name


def test_services_no_game_uses_start_after_the_frontend():
    for name in LATE:
        assert reaches(EDGES, "frontend", name), name
        assert not reaches(EDGES, name, "frontend"), name


def test_they_wait_for_the_first_frame_and_the_cable_and_the_clock_do_not():
    # fast-boot 4.2: next to the launcher they took the processor from it
    for name in LATE:
        assert reaches(EDGES, "lume-first-frame", name), name
    for name in ("frontend", "lume-usb", "lume-clock"):
        assert not reaches(EDGES, "lume-first-frame", name), name


def test_the_wait_for_the_first_frame_is_bounded():
    gate = init_script("lume-first-frame").read_text()
    assert "WAIT=${WAIT:-15}" in gate and '"$i" -lt $((WAIT * 5))' in gate
    assert '[ "$FRONTEND" = lume ] || return 0' in gate


def test_the_cable_and_the_frontend_do_not_wait_for_each_other():
    for name in BESIDE:
        assert not reaches(EDGES, name, "frontend"), name
        assert not reaches(EDGES, "frontend", name), name


def test_the_vm_services_are_in_no_console_runlevel():
    vm = re.search(r"^vm\)\n(.*?);;", CONFIGURE, re.S | re.M).group(1)
    for name in VM_ONLY:
        assert f"add {name} default" in vm and CONFIGURE.count(f"add {name} ") == 1, name
    for names in re.findall(r'^for s in ([^;]*); do', CONFIGURE, re.M):
        assert not set(names.replace("\\\n", " ").split()) & set(VM_ONLY)


def test_the_devices_of_the_launcher_are_told_before_the_settle():
    # fast-boot D7: in place of udev-trigger, which would wait for every device and driver
    sysinit = re.search(r'^for s in ([^;]*); do add "\$s" sysinit; done$', CONFIGURE, re.M).group(1).split()
    assert "udev-trigger" not in sysinit
    assert {"udev", "lume-coldplug", "udev-settle"} <= set(sysinit)
    deps = deps_of("lume-coldplug")
    assert "udev" in deps["need"] and "dev" in deps["provide"] and "udev-settle" in deps["before"]


def test_the_launcher_libraries_are_read_ahead_and_nothing_waits_for_it(tmp_path):
    # fast-boot D11: 0.43 s less to the first frame on the R36S
    start = init_script("lume-coldplug").read_text().split("start()")[1]
    line = next(ln for ln in start.splitlines() if "readahead" in ln)
    assert line.strip() == "nice -n 19 /usr/libexec/lume/readahead </dev/null >/dev/null 2>&1 &"
    assert start.index("readahead") < start.index("coldplug early")
    script = REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/readahead"
    (tmp_path / "libgallium-1.so").write_text("SECRET")
    r = subprocess.run(["sh", str(script)], capture_output=True, text=True, timeout=20,
                       env={"PATH": "/usr/bin:/bin", "LIB": str(tmp_path), "BIN": str(tmp_path / "missing")})
    assert (r.returncode, r.stdout, r.stderr) == (0, "", ""), "missing files are skipped, nothing is said"


def test_the_audio_rate_test_is_in_no_runlevel():
    assert "lume-audiotest" not in NAMES
    assert not re.search(r"\badd lume-audiotest\b", CONFIGURE)


def test_the_dependency_map_is_made_last_in_the_image():
    # fast-boot 4.2: a change of a runlevel, an init script or a conf.d after the map would
    # leave a stale one, which OpenRC trusts (every time in the slots is 0)
    made = CONFIGURE.index("rc-depend -u")
    assert "cp /run/openrc/deptree /run/openrc/depconfig /var/cache/rc/" in CONFIGURE[made:]
    for word in ("add ", "rc-update", "/etc/init.d", "/etc/conf.d", "/etc/rc.conf"):
        assert word not in re.sub(r"^#.*$", "", CONFIGURE[made:], flags=re.M), word


def test_what_a_game_uses_starts_before_the_frontend():
    for name in EARLY:
        assert reaches(EDGES, name, "frontend"), name
        assert not reaches(EDGES, "frontend", name), name


def test_the_frontend_waits_for_none_of_the_late_ones():
    frontend = deps_of("frontend")
    for kind in ("need", "use", "want", "after"):
        assert not set(frontend.get(kind, [])) & set(LATE + ON_DEMAND + ("net",)), kind


def test_nothing_before_the_frontend_drags_networkmanager_or_bluetooth_in():
    # "need"/"use" start the dependency first whatever its "after" says: none of the services
    # before the frontend may need or use them (or "net", which NetworkManager provides)
    for name in NAMES:
        if reaches(EDGES, name, "frontend"):
            deps = deps_of(name)
            used = set(deps.get("need", []) + deps.get("use", []) + deps.get("want", []))
            assert not used & {"networkmanager", "bluetooth", "net", "dbus"}, name


def test_packaged_services_get_the_order_from_conf_d():
    # the init scripts of networkmanager-openrc and bluez-openrc stay untouched
    for name in ("networkmanager", "bluetooth"):
        assert not init_script(name), name
        assert re.search(r'^rc_after="frontend lume-first-frame"$', (REPO_ROOT / "aports/lume-net/files/etc/conf.d" / name).read_text(), re.M), name


def test_bluetooth_pairings_are_restored_before_bluetoothd():
    # launcher-adjustments 7.4: lume-btd puts the pairings of the card back in its start_pre,
    # so bluetoothd must start after it (and both after the frontend)
    edges = start_graph(NAMES | set(ON_DEMAND))
    assert reaches(edges, "lume-btd", "bluetooth")
    assert not reaches(edges, "bluetooth", "lume-btd")
    # and the saved networks before NetworkManager
    assert reaches(edges, "lume-netd", "networkmanager")
    assert not reaches(edges, "networkmanager", "lume-netd")
    assert re.search(r"^ga36\|r36s\) add lume-btd default ;;$", CONFIGURE, re.M)


def test_hardware_snapshot_is_taken_after_the_frontend():
    logd = (REPO_ROOT / "aports/lume-core/files/usr/libexec/lume/logd").read_text()
    run = re.search(r"^cmd_run\(\) \{(.*?)^\}", logd, re.S | re.M).group(1)
    assert run.index("wait_frontend") < run.index("hw_snapshot")
    assert "/usr/libexec/lume/hwinfo" in re.search(r"^hw_snapshot\(\) \{(.*?)^\}", logd,
                                                    re.S | re.M).group(1)
