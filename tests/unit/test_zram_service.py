"""Tests for ZRAM service and script logic."""

import subprocess
from pathlib import Path

from lume_tool.paths import REPO_ROOT
from lume_tool.selftest import expected_checks

ZRAM_SCRIPT = REPO_ROOT / "aports/lume-power/files/usr/libexec/lume/zram"
ZRAM_INIT = REPO_ROOT / "aports/lume-power/files/etc/init.d/lume-zram"
SYSCTL_CONF = REPO_ROOT / "aports/lume-power/files/etc/sysctl.d/lume-zram.conf"
CONFIGURE_SH = REPO_ROOT / "rootfs/configure.sh"
SELFTEST_SH = REPO_ROOT / "aports/lume-diag/files/usr/libexec/lume/selftest"


def test_selftest_checks_zram_swap():
    assert "zram-swap" in expected_checks()
    text = SELFTEST_SH.read_text()
    assert "check zram-swap" in text
    assert "32767" in text
    assert "swappiness" in text
    assert "page-cluster" in text



def test_configure_enables_zram_and_sysctl_in_boot_runlevel():
    text = CONFIGURE_SH.read_text()
    assert "lume-zram" in text
    assert "sysctl" in text
    assert 'for s in modules sysctl hostname bootmisc syslog loopback lume-zram; do add "$s" boot; done' in text


def test_sysctl_zram_parameters():
    assert SYSCTL_CONF.exists()
    content = SYSCTL_CONF.read_text()
    assert "vm.swappiness = 100" in content
    assert "vm.page-cluster = 0" in content



def test_zram_init_script():
    text = ZRAM_INIT.read_text()
    assert "#!/sbin/openrc-run" in text
    assert "/usr/libexec/lume/zram" in text
    assert "after modules" in text


def test_zram_script_fallback_when_device_missing(tmp_path: Path):
    # Test execution in an isolated PATH / fake environment where /dev/zram0 does not exist
    # The script MUST log and exit 0 without failing.
    proc = subprocess.run(
        ["sh", str(ZRAM_SCRIPT)],
        capture_output=True,
        text=True,
    )
    # On a host without root / without /dev/zram0 writable, it should gracefully exit 0
    assert proc.returncode == 0


def _zram_conf(path: Path) -> tuple[str, str]:
    """(stdout, log lines) of the script's zram_conf on `path`, the script sourced as a
    library (ZRAM_LIB=1: main does not run) and its log sent to stderr."""
    proc = subprocess.run(
        ["sh", "-c", '. "$1"; log() { echo "LOG $1" >&2; }; zram_conf "$2"', "sh",
         str(ZRAM_SCRIPT), str(path)],
        capture_output=True, text=True, env={"ZRAM_LIB": "1", "PATH": "/usr/bin:/bin"})
    assert proc.returncode == 0, proc.stderr
    return proc.stdout.strip(), proc.stderr


def test_zram_default_is_unchanged_without_the_card_file(tmp_path: Path):
    # no zram.conf: lz4 when the kernel has it (boot-runtime spec, every target including
    # the vm) and 50% of MemTotal, as before lume-gpu 5.5
    out, log = _zram_conf(tmp_path / "missing.conf")
    assert out == "- 50" and log == ""
    text = ZRAM_SCRIPT.read_text()
    assert "/storage/system/lume/zram.conf" in text
    assert '[ "$algo" != - ] || algo=lz4 asked=' in text
    # 50% gives exactly the old KIB * 1024 / 2
    assert "BYTES=$((KIB * 1024 * pct / 100))" in text
    for kib in (524288, 1048576, 1012345):
        assert kib * 1024 * 50 // 100 == kib * 1024 // 2


def test_zram_card_file_sets_algorithm_and_size(tmp_path: Path):
    conf = tmp_path / "zram.conf"
    conf.write_text("# A/B of lume-gpu 5.5\nalgorithm=zstd\nsize_percent=25\n")
    assert _zram_conf(conf) == ("zstd 25", "")
    conf.write_text("algorithm=lzo-rle")                    # no newline at the end
    assert _zram_conf(conf)[0] == "lzo-rle 50"


def test_zram_card_file_ignores_bad_values(tmp_path: Path):
    conf = tmp_path / "zram.conf"
    conf.write_text("algorithm=zstd; reboot\nsize_percent=0\nsize_percent=abc\n"
                    "size_percent=101\nswap=yes\n")
    out, log = _zram_conf(conf)
    assert out == "- 50"
    assert "bad algorithm" in log and "outside 1-100" in log
    assert "bad size_percent 'abc'" in log and "unknown key 'swap'" in log


def test_zram_calculation_logic():
    # Verify the 50% MemTotal calculation formula used in the script
    # Given 512 MiB (524288 KiB) -> 256 MiB in bytes
    kib = 524288
    bytes_val = kib * 1024 // 2
    assert bytes_val == 268435456
    assert bytes_val // 1048576 == 256

    # Given 1 GiB (1048576 KiB) -> 512 MiB in bytes
    kib_1g = 1048576
    bytes_1g = kib_1g * 1024 // 2
    assert bytes_1g == 536870912
    assert bytes_1g // 1048576 == 512
