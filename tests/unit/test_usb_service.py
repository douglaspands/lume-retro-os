"""usb-device-access task 3.4: the lume-usb service. The gadget script itself is tested in
busybox (tests/usb/test_usb_gadget.sh)."""

import re

from lume_tool.paths import REPO_ROOT

INIT = (REPO_ROOT / "aports/lume-usb/files/etc/init.d/lume-usb").read_text()
CONFIGURE = (REPO_ROOT / "rootfs/configure.sh").read_text()
GADGET = REPO_ROOT / "aports/lume-usb/files/usr/libexec/lume/usb-gadget"


def test_service_runs_the_gadget_under_supervision():
    assert INIT.startswith("#!/sbin/openrc-run\n")
    assert 'supervisor="supervise-daemon"' in INIT
    assert 'command="/usr/libexec/lume/usb-gadget"' in INIT
    assert 'command_args="run"' in INIT


def test_service_order_after_mounts_and_logd_beside_the_frontend():
    deps = re.search(r"depend\(\) \{(.*?)\n\}", INIT, re.S).group(1)
    assert "need localmount" in deps
    assert "after lume-logd" in deps
    assert "frontend" not in deps            # fast-boot D5: neither waits for the other


def test_without_a_udc_the_service_starts_nothing():
    # the vm: no /sys/class/udc entry, so no supervised process and no boot delay
    start = re.search(r"^start\(\) \{(.*?)^\}", INIT, re.S | re.M).group(1)
    assert "has_udc" in start and "return 0" in start
    assert start.index("has_udc") < start.index("default_start")


def test_service_is_enabled_on_every_system():
    line = re.search(r'^for s in seatd .*?; do', CONFIGURE, re.S | re.M).group(0)
    assert "lume-usb" in line
    assert line.index("lume-logd") < line.index("lume-usb") < line.index("frontend")


def test_the_usb_network_has_its_dhcp_server():
    # Alpine's busybox has no udhcpd applet: it comes with busybox-extras (GA36 proof with
    # build 20261113-192923, the PC got no address)
    packages = (REPO_ROOT / "rootfs/packages.txt").read_text().split()
    for name in ("umtprd", "dropbear", "busybox-extras"):
        assert name in packages, name
    assert "dropbear-convert" not in packages      # no host key on the card any more (D4)


def test_file_transfer_tools_are_in_the_common_list_and_have_no_service():
    # game-experience-tuning D9: packages.txt is the userland of all three targets (r36s, ga36,
    # vm); the hardware lists must not drop them, and nothing starts them at boot
    common = [line.split("#", 1)[0].strip()
              for line in (REPO_ROOT / "rootfs/packages.txt").read_text().splitlines()]
    for name in ("openssh-sftp-server", "rsync"):
        assert name in common, name
        assert f"{name}-openrc" not in common
        for target in ("r36s", "ga36", "vm"):
            hw = (REPO_ROOT / f"board/{target}/hw-packages.txt")
            if hw.exists():
                assert name not in hw.read_text().split(), (target, name)
        assert name not in CONFIGURE
    assert "rsync" not in INIT and "sftp" not in INIT


def test_root_logs_in_without_a_password_on_the_cable_only():
    # D4 (decided 2026-11-13): open root over ssh, on the USB network address only
    gadget = GADGET.read_text()
    assert '"$DROPBEAR" -F -E -R -B -j -k -p "$CONSOLE_ADDR:22"' in gadget
    # one /30 per console, from its serial number (2026-12-17), set before the network
    assert 'net_addrs "$serial"' in gadget
    # the rule is shared with the host role of lume-link (addr_pair): .1 the console, .2 the PC
    assert "ADDR_ONE=10.55.$((n >> 6)).$(((n & 63) * 4 + 1))" in gadget
    assert "ADDR_TWO=10.55.$((n >> 6)).$(((n & 63) * 4 + 2))" in gadget
    assert "CONSOLE_ADDR=$ADDR_ONE" in gadget and "PC_ADDR=$ADDR_TWO" in gadget
    assert "passwd -d root" in CONFIGURE


def test_another_console_on_the_port_reaches_the_run_loop_through_udev():
    # lume-link 3.1 (D2, D3): the host-role interface of the cdc_ncm driver, on cable events
    # only (nothing at boot); the remove event matches by the property kept in the udev db
    rules = (REPO_ROOT / "aports/lume-usb/files/etc/udev/rules.d/90-lume-usb-link.rules").read_text()
    lines = [line for line in rules.splitlines() if line and not line.startswith("#")]
    add, remove = lines
    assert 'ACTION=="add"' in add and 'SUBSYSTEM=="net"' in add and 'DRIVERS=="cdc_ncm"' in add
    assert 'ENV{LUME_LINK}="1"' in add
    assert 'RUN+="/usr/libexec/lume/usb-gadget host-add %k"' in add
    assert 'ACTION=="remove"' in remove and 'ENV{LUME_LINK}=="1"' in remove
    assert 'RUN+="/usr/libexec/lume/usb-gadget host-remove %k"' in remove
    # NetworkManager manages neither cable interface (D11)
    assert 'ENV{NM_UNMANAGED}="1"' in add
    nm = (REPO_ROOT / "aports/lume-net/files/etc/NetworkManager/conf.d/lume.conf").read_text()
    assert "unmanaged-devices=*,except:type:wifi" in nm
    # lume-link is never a boot service: only usb-gadget starts it
    assert "lume-link" not in INIT and "lume-link" not in CONFIGURE
    gadget = GADGET.read_text()
    assert "LUME_LINK=${LUME_LINK:-/usr/bin/lume-link}" in gadget
    assert "host-add | host-remove) cmd_host_request" in gadget


def test_overlay_scripts_are_executable():
    assert GADGET.stat().st_mode & 0o111
    assert (REPO_ROOT / "aports/lume-usb/files/etc/init.d/lume-usb").stat().st_mode & 0o111
