"""lume-launcher task 2.3: the package sources (lume_tool.launcher_stage) and the aport."""

import hashlib
import os
import re

from lume_tool import launcher_stage
from lume_tool.paths import REPO_ROOT

APKBUILD = (REPO_ROOT / "aports/lume-launcher/APKBUILD").read_text()
CARGO = (REPO_ROOT / "lume/Cargo.toml").read_text()


def test_vendor_tarball_is_reproducible(tmp_path):
    src = tmp_path / "vendor"
    (src / "a-1.0/src").mkdir(parents=True)
    (src / "a-1.0/src/lib.rs").write_text("pub fn x() {}\n")
    (src / "b-2.0").mkdir()
    (src / "b-2.0/Cargo.toml").write_text("[package]\n")
    first = launcher_stage._deterministic_tar(src, "vendor")
    (src / "b-2.0/Cargo.toml").touch()          # another mtime, same content
    assert launcher_stage._deterministic_tar(src, "vendor") == first
    assert hashlib.sha512(first).hexdigest()


def test_card_has_a_folder_for_the_users_themes():
    # lume-index makes ROMS/system/lume/themes/ once, with the guide, on new and old cards
    init = (REPO_ROOT / "aports/lume-games/files/etc/init.d/lume-index").read_text()
    assert "themes=/storage/system/lume/themes" in init
    assert 'if [ ! -d "$themes" ]' in init
    assert "cp /usr/share/lume/LEIA-ME-temas.txt" in init
    guide = (REPO_ROOT / "aports/lume-launcher-data/files/usr/share/lume/LEIA-ME-temas.txt").read_text()
    for needed in ("theme.toml", "icons/", "extends", 'id = "meu-tema"', "_lume-original", ".color.png"):
        assert needed in guide, needed
    # the model of the original theme goes next to it, refreshed only when it differs
    assert "model=/usr/share/lume/theme-template/_lume-original/theme.toml" in init
    assert 'if ! cmp -s "$model"' in init
    assert (REPO_ROOT / "aports/lume-launcher-data/files/usr/share/lume/theme-template/_lume-original/theme.toml").is_file()


def test_tarball_is_named_by_the_lock():
    assert re.fullmatch(r"lume-vendor-[0-9a-f]{16}\.tar\.gz", launcher_stage.vendor_tarball().name)


def test_aport_builds_offline_from_the_stage():
    assert 'builddir="$startdir/stage/lume"' in APKBUILD
    assert "cargo build --release --offline --frozen" in APKBUILD
    assert re.search(r'^arch="x86_64 armv7 aarch64"$', APKBUILD, re.M)
    for b in ("lume-run", "lume-ui", "lume-index", "lume-menu", "lume-link", "lume-ctl"):
        assert f"{b}" in APKBUILD
    # lume-hud-actions D14: the menu drawn by the system, built and packaged on every target;
    # lume-link D2: the session between consoles, started by lume-usb;
    # lume-integration D4: lume-ctl, the services' state and requests, run only by hand
    from lume_tool import lume_cross
    for b in ("lume-menu", "lume-link", "lume-ctl"):
        assert b in lume_cross.BINARIES, b
    # the prebuilt check and the install loop name the same binaries
    assert APKBUILD.count("lume-run lume-ui lume-index lume-menu lume-link lume-ctl") == 2
    assert re.search(r'^members = \[.*"lume-ctl".*\]$', CARGO, re.M)


def test_lume_ctl_is_never_started_by_the_system():
    # lume-integration: no resident process and nothing on the boot path (P-58): no init
    # script, session or service file of the image names lume-ctl
    found = [p for p in (REPO_ROOT / "aports").glob("*/files/**/*")
             if p.is_file() and b"lume-ctl" in p.read_bytes()]
    assert found == []
    # the prototype's font, in the three weights the launcher draws with
    for face in ("Roboto-Regular", "Roboto-Medium", "Roboto-Bold"):
        assert face in APKBUILD
    assert "font-roboto" in APKBUILD and "Apache-2.0" in APKBUILD
    assert "/aports/*/stage/" in (REPO_ROOT / ".gitignore").read_text()
    assert "lume-launcher" in (REPO_ROOT / "rootfs/packages.txt").read_text().split()


def test_stage_sync_touches_only_changed_files(tmp_path):
    # build-speed D7: cargo judges the workspace crates by mtime against the cached target/,
    # so only files whose content changed may get a new mtime in the stage
    src, dest = tmp_path / "lume", tmp_path / "stage"
    (src / "lume-ui/src").mkdir(parents=True)
    (src / "lume-ui/src/main.rs").write_text("fn main() {}\n")
    (src / "lume-ui/src/old.rs").write_text("// gone later\n")
    (src / "Cargo.toml").write_text("[workspace]\n")
    (src / "target").mkdir()
    (src / "target/junk").write_text("x")
    launcher_stage._sync_tree(src, dest, launcher_stage.STAGE_SKIP)
    assert not (dest / "target").exists()
    (dest / "target").mkdir()
    (dest / "target/cached").write_text("kept")
    for f in dest.rglob("*.rs"):
        os.utime(f, (1000, 1000))
    os.utime(dest / "Cargo.toml", (1000, 1000))
    # the host file gets an old mtime: content, not mtime, decides
    (src / "lume-ui/src/main.rs").write_text("fn main() { let _ = 1; }\n")
    os.utime(src / "lume-ui/src/main.rs", (10, 10))
    (src / "lume-ui/src/old.rs").unlink()
    (src / "Cargo.toml").touch()                 # newer mtime, same content
    launcher_stage._sync_tree(src, dest, launcher_stage.STAGE_SKIP)
    assert (dest / "lume-ui/src/main.rs").read_text() == "fn main() { let _ = 1; }\n"
    assert (dest / "lume-ui/src/main.rs").stat().st_mtime > 1000
    assert (dest / "Cargo.toml").stat().st_mtime == 1000
    assert not (dest / "lume-ui/src/old.rs").exists()
    assert (dest / "target/cached").read_text() == "kept"


def test_cargo_target_is_a_cache_volume_per_arch(tmp_path, monkeypatch):
    from lume_tool import packages
    from lume_tool.targets import TARGETS

    monkeypatch.setenv("LUME_CACHE", str(tmp_path / "cache"))
    monkeypatch.setattr(packages, "ensure_builder", lambda t: "b")
    guest = "/aports/lume/lume-launcher/stage/lume/target"
    seen = set()
    for t in TARGETS.values():
        vols = packages._container(t, REPO_ROOT / "aports", cargo_target=True).volumes
        host = [h for h, g in vols.items() if g == guest]
        assert host == [tmp_path / "cache/cargo" / t.alpine_arch], t.name
        assert host[0].is_dir()
        seen.add(host[0])
        plain = packages._container(t, REPO_ROOT / "aports").volumes
        assert guest not in plain.values()
    assert len(seen) == len(TARGETS)            # no artifact shared between arches
    # same path as a build without the cache: nothing new can leak into the binaries
    assert "target/release/$b" in APKBUILD
    assert "CARGO_TARGET_DIR" not in APKBUILD


def test_workspace_profile_and_msrv():
    # D2: small binaries, musl, the rustc of Alpine 3.25 (1.100.1)
    for line in ('opt-level = "s"', "lto = true", 'panic = "abort"', "strip = true",
                 'rust-version = "1.100"', 'resolver = "3"'):
        assert line in CARGO, line
    assert (REPO_ROOT / "lume/Cargo.lock").exists()


def test_no_logo_files_in_the_package():
    # frontend-session: no console maker logo is shipped by the launcher package. No image
    # file (by name or by content), the aport installs none, and no image theme points to
    # one. The guide of the card's themes folder (a .txt) may tell the user how to add theirs.
    files = [p for frag in ("lume-launcher-data", "lume-games")
             for p in (REPO_ROOT / "aports" / frag / "files/usr/share/lume").rglob("*")
             if p.is_file() and p.parent.name != "borders"]   # own drawings, with no logo (launcher-adjustments 25)
    for p in files:
        assert p.suffix.lower() not in (".png", ".svg", ".jpg", ".jpeg", ".webp"), p
        head = p.read_bytes()[:8]
        assert not head.startswith(b"\x89PNG") and not head.startswith(b"\xff\xd8") and b"<svg" not in p.read_bytes()[:256], p
    assert not re.search(r"logo|\.png|\.svg", APKBUILD, re.I)
    themes = "".join(p.read_text() for p in files if p.suffix == ".toml" and "themes" in p.parts)
    assert not re.search(r"\.png|\.svg", themes, re.I)
    # launcher-adjustments D7: colored logos (icons/<system>.color.png) come only from a card
    # theme. The image's themes/ (and the card model) hold no PNG of any kind, not even an
    # icons/ folder waiting for one.
    share = REPO_ROOT / "aports/lume-launcher-data/files/usr/share/lume"
    for top in ("themes", "theme-template"):
        for p in (share / top).rglob("*"):
            assert p.name != "icons", p
            assert not p.name.lower().endswith(".png"), p
            if p.is_file():
                assert not p.read_bytes().startswith(b"\x89PNG"), p
