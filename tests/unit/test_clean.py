"""lume clean: what goes, what is only listed, and what is never touched."""

import os

import pytest

from lume_tool import clean

DIGEST = VERSION = "6.18.62"  # the second argument of plan() is the kernel version


def _mk(path, data=b"x" * 10):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


@pytest.fixture
def tree(tmp_path):
    repo, out, cache = tmp_path / "repo", tmp_path / "repo" / "out", tmp_path / "cache"
    # kernel: the current layout, plus old per-console build folders
    for name in ("armv7", "aarch64", "r36s-bbbbbbbbbbbbbbbb", "ga36-cccccccccccccccc"):
        _mk(cache / "kbuild" / name / ".config")
    for keep in ("ccache/kernel-r36s/x", "distfiles/linux.tar.xz", "abuild/key.rsa",
                 f"src/linux-{VERSION}/Makefile", f"src/linux-{VERSION}.git/HEAD"):
        _mk(cache / keep)
    # archived console images: six, latest is the newest, one old one cited in the docs
    stamps = [f"2026111{d}-120000" for d in range(6)]
    for s in stamps:
        _mk(out / "images" / "console" / s / f"console-{s}.img.zst")
    os.symlink(stamps[-1], out / "images" / "console" / "latest")
    _mk(repo / "docs" / "BRINGUP.md", f"tested on build {stamps[0]}\n".encode())
    # flash cache: the latest image and an old one
    _mk(cache / "flash" / f"console-{stamps[-1]}.img")
    _mk(cache / "flash" / f"console-{stamps[1]}.img")
    # work folders, evidence and the things never to touch
    _mk(repo / "aports" / "libretro-ppsspp" / "src" / "big.tar")
    _mk(repo / "aports" / "libretro-ppsspp" / "APKBUILD")
    _mk(repo / "src" / "lume_tool" / "__pycache__" / "x.pyc")
    _mk(repo / "var" / "sd_roms" / "game.zip")
    _mk(repo / "var" / "__pycache__" / "x.pyc")
    _mk(out / "repo" / "aarch64" / "pkg.apk")
    _mk(out / "r36s-factory" / "regdump" / "dsi.txt")
    _mk(out / "one-off-test" / "x")
    return repo, out, cache, stamps


def test_plan_removes_only_what_a_build_recreates(tree):
    repo, out, cache, stamps = tree
    remove, review = clean.plan(repo, out, cache, DIGEST, keep=3)
    paths = {i.path for i in remove}
    assert paths == {
        cache / "kbuild" / "r36s-bbbbbbbbbbbbbbbb",
        cache / "kbuild" / "ga36-cccccccccccccccc",
        out / "images" / "console" / stamps[0],
        out / "images" / "console" / stamps[2],
        cache / "flash" / f"console-{stamps[1]}.img",
        repo / "aports" / "libretro-ppsspp" / "src",
        repo / "src" / "lume_tool" / "__pycache__",
    }
    # stamps[0] is cited in the docs but that no longer protects it by default; stamps[1]
    # is on the card (its decompressed copy in flash/ goes, the archive stays), 3..5 are
    # the newest three (5 is latest)
    assert {i.path for i in review} == {out / "one-off-test"}


def test_keep_cited_protects_the_builds_cited_in_the_docs(tree):
    repo, out, cache, stamps = tree
    remove, _review = clean.plan(repo, out, cache, DIGEST, keep=3, keep_cited=True)
    images = {i.path.name for i in remove if "images" in i.path.parts}
    # stamps[0] is cited, stamps[1] is on the card, 3..5 are the newest three
    assert images == {stamps[2]}


def test_keep_zero_leaves_only_latest_and_the_card(tree):
    repo, out, cache, stamps = tree
    remove, _review = clean.plan(repo, out, cache, DIGEST, keep=0)
    images = {i.path.name for i in remove if "images" in i.path.parts}
    # latest (stamps[5]) and the build on the card (stamps[1], decompressed in flash/) stay
    assert images == {stamps[0], stamps[2], stamps[3], stamps[4]}


def test_python_caches_inside_the_repo_cache_are_not_walked(tmp_path):
    # the default cache is <repo>/.cache, with millions of kernel build files
    repo = tmp_path / "repo"
    cache = repo / ".cache"
    _mk(cache / "x" / "__pycache__" / "y.pyc")
    _mk(cache / "src" / "linux" / "scripts" / "__pycache__" / "z.pyc")
    _mk(repo / "src" / "lume_tool" / "__pycache__" / "x.pyc")
    remove, _review = clean.plan(repo, repo / "out", cache, DIGEST, cited=set())
    assert {i.path for i in remove} == {repo / "src" / "lume_tool" / "__pycache__"}


def _age(path, days, now):
    """Set the times of `path` and everything under it to `days` days before `now`."""
    t = now - days * 86400
    for root, dirs, files in os.walk(path):
        for name in dirs + files:
            os.utime(os.path.join(root, name), (t, t))
    os.utime(path, (t, t))


def test_old_scratch_goes_recent_and_kept_names_stay(tmp_path):
    repo = tmp_path / "repo"
    tmp = repo / "cache" / "tmp"
    now = 1_800_000_000.0
    _mk(tmp / "old-test" / "big.bin")
    _mk(tmp / "old-test" / "tools" / "__pycache__" / "x.pyc")   # listed once, with old-test
    _mk(tmp / "commit-msg.txt")
    _mk(tmp / "in-use" / "a.txt")
    _mk(tmp / "in-use" / "fresh.txt")
    _mk(tmp / "tempwatch.py")
    _mk(tmp / ".lume-keep", b"# helpers run again\ntempwatch.py\n")
    for p in ("old-test", "commit-msg.txt", "in-use", "tempwatch.py"):
        _age(tmp / p, 5, now)
    _age(tmp / "in-use" / "fresh.txt", 0.1, now)   # touched two hours ago: the folder stays
    remove, _review = clean.plan(repo, repo / "out", tmp_path / "cache", DIGEST, cited=set(),
                                 now=now)
    assert {i.path for i in remove} == {tmp / "old-test", tmp / "commit-msg.txt"}
    assert all("scratch" in i.reason for i in remove)
    # a longer limit keeps them (only the Python cache inside goes, as anywhere in the repo);
    # a zero limit takes everything but the kept names
    remove, _ = clean.plan(repo, repo / "out", tmp_path / "cache", DIGEST, cited=set(),
                           now=now, scratch_days=10)
    assert [i.path for i in remove] == [tmp / "old-test" / "tools" / "__pycache__"]
    remove, _ = clean.plan(repo, repo / "out", tmp_path / "cache", DIGEST, cited=set(),
                           now=now, scratch_days=0)
    assert {i.path for i in remove} == {tmp / "old-test", tmp / "commit-msg.txt", tmp / "in-use"}
    clean.remove(remove, repo, repo / "out", tmp_path / "cache")
    assert sorted(p.name for p in tmp.iterdir()) == [".lume-keep", "tempwatch.py"]


def test_cargo_targets_of_worktrees_that_are_gone_go(tmp_path):
    repo = tmp_path / "repo"
    targets = repo / "cache" / "cargo-target"
    now = 1_800_000_000.0
    _mk(targets / "la-5.3" / "debug" / "lume-ui")        # worktree gone, old: goes
    _mk(targets / "lume-link-x" / "debug" / "lume-run")  # worktree still there: stays
    _mk(repo / "out" / "worktrees" / "lume-link-x" / "README.md")
    _mk(targets / "main" / "debug" / "lume-ui")          # built an hour ago: stays
    for p in ("la-5.3", "lume-link-x"):
        _age(targets / p, 5, now)
    _age(targets / "main", 0.04, now)
    remove, _review = clean.plan(repo, repo / "out", tmp_path / "cache", DIGEST, cited=set(),
                                 now=now)
    gone = [i for i in remove if "cargo target" in i.reason]
    assert [i.path for i in gone] == [targets / "la-5.3"]
    clean.remove(gone, repo, repo / "out", tmp_path / "cache")
    assert sorted(p.name for p in targets.iterdir()) == ["lume-link-x", "main"]


def test_remove_frees_the_plan_and_keeps_the_rest(tree):
    repo, out, cache, stamps = tree
    to_remove, _ = clean.plan(repo, out, cache, DIGEST, keep=3, keep_cited=True)
    clean.remove(to_remove, repo, out, cache)
    for p in (cache / "kbuild" / "armv7", cache / "kbuild" / "aarch64", cache / "ccache", cache / "distfiles",
              cache / "abuild", repo / "var" / "sd_roms" / "game.zip",
              repo / "var" / "__pycache__", out / "repo", out / "r36s-factory",
              out / "one-off-test", repo / "aports" / "libretro-ppsspp" / "APKBUILD",
              out / "images" / "console" / stamps[0], out / "images" / "console" / "latest"):
        assert p.exists() or p.is_symlink(), p
    assert not (cache / "kbuild" / "r36s-bbbbbbbbbbbbbbbb").exists()


def test_the_flashed_build_stays_without_the_flash_cache(tree):
    repo, out, cache, stamps = tree
    for f in (cache / "flash").glob("*"):
        f.unlink()
    os.symlink(stamps[2], out / "images" / "console" / "flashed")
    remove, _ = clean.plan(repo, out, cache, DIGEST, keep=3)
    images = {i.path.name for i in remove if "images" in i.path.parts}
    # stamps[2] is pinned by `flashed`; stamps[1] lost its flash cache, so it may go now;
    # stamps[0] is only cited in the docs, which no longer protects it by default
    assert images == {stamps[0], stamps[1]}


def test_flash_marks_the_build_written(tmp_path):
    from lume_tool.flash import mark_flashed

    b = tmp_path / "console" / "20261112-170732"
    b.mkdir(parents=True)
    mark_flashed(b)
    assert os.readlink(tmp_path / "console" / "flashed") == "20261112-170732"


def test_remove_falls_back_to_podman_unshare_and_goes_on(tree, monkeypatch):
    repo, out, cache, _ = tree
    src = repo / "aports" / "libretro-ppsspp" / "src"
    other = cache / "kbuild" / "r36s-bbbbbbbbbbbbbbbb"
    calls = []

    def denied(path, *a, **k):
        raise PermissionError(13, "Permission denied", str(path))

    real_rmtree = clean.shutil.rmtree
    monkeypatch.setattr(clean.shutil, "rmtree",
                        lambda p, *a, **k: denied(p) if p == src else real_rmtree(p))
    monkeypatch.setattr(clean, "_remove_as_container_user", lambda p: calls.append(p))
    items = [clean.Item(src, 10, "abuild"), clean.Item(other, 10, "kbuild")]
    failed = []
    assert clean.remove(items, repo, out, cache, failed) == 20
    assert calls == [src] and failed == [] and not other.exists()


@pytest.fixture
def generations(tmp_path):
    cache = tmp_path / "cache"
    old = [f"src/linux-{VERSION}-0123456789abcdef", "src/linux-6.12.1", "src/linux-6.12.1.git",
           "kbuild/r36s-0123456789abcdef", "kbuild/ga36-fedcba9876543210"]
    kept = [f"src/linux-{VERSION}", f"src/linux-{VERSION}.git", "kbuild/armv7",
            "kbuild/aarch64", "ccache/x", "cargo/x", "distfiles/linux.tar.xz", "upstream/x",
            "abuild/key.rsa", "src/linux-6.6.1.antes-1.2", "kbuild/ga36-0000.antes-1.2"]
    for rel in old + kept:
        _mk(cache / rel / "f", b"x" * 100)
    return tmp_path / "repo", tmp_path / "repo" / "out", cache, old, kept


def test_prune_removes_only_the_old_generations_and_says_how_much(generations, capsys):
    repo, out, cache, old, kept = generations
    line = clean.prune_old_generations(cache, VERSION, repo, out)
    assert line == "cache: removed 5 old kernel generations, freed 500 B"
    for rel in old:
        assert not (cache / rel).exists(), rel
    for rel in kept:
        assert (cache / rel).exists(), rel
    # the user's renamed baselines are reported, not removed
    said = capsys.readouterr().out
    assert "linux-6.6.1.antes-1.2" in said and "ga36-0000.antes-1.2" in said


def test_prune_is_silent_when_there_is_nothing_old(generations):
    repo, out, cache, old, _kept = generations
    assert clean.prune_old_generations(cache, VERSION, repo, out)
    assert clean.prune_old_generations(cache, VERSION, repo, out) is None


def test_prune_works_on_a_cache_without_kernel_folders(tmp_path):
    assert clean.prune_old_generations(tmp_path / "cache", VERSION, tmp_path / "r",
                                       tmp_path / "r" / "out") is None


def test_plan_lists_the_same_generations_as_the_automatic_prune(generations):
    repo, out, cache, old, _kept = generations
    remove, review = clean.plan(repo, out, cache, VERSION, cited=set())
    assert {str(i.path.relative_to(cache)) for i in remove} == set(old)
    assert {i.path.name for i in review} == {"linux-6.6.1.antes-1.2", "ga36-0000.antes-1.2"}


def test_plan_reports_the_caches_set_aside_and_keeps_the_cross_caches(generations):
    repo, out, cache, old, _kept = generations
    for rel in ("src.antes-11.1/linux-x/f", "kbuild.antes-11.1/armv7/f",
                "lume-cross/armv7/sysroot/f", "cargo/armv7-cross/f"):
        _mk(cache / rel, b"x" * 10)
    remove, review = clean.plan(repo, out, cache, VERSION, cited=set())
    names = {i.path.name for i in review}
    assert {"src.antes-11.1", "kbuild.antes-11.1"} <= names
    removed = {str(i.path.relative_to(cache)) for i in remove}
    assert removed == set(old)


def test_build_speed_entries_of_out_are_known(tmp_path):
    repo, out, cache = tmp_path / "repo", tmp_path / "repo" / "out", tmp_path / "cache"
    for name in ("noarch", "pkg-staging", "dev-watch", "one-off"):
        (out / name).mkdir(parents=True)
    _remove, review = clean.plan(repo, out, cache, VERSION, cited=set())
    assert [i.path.name for i in review if "unknown entry" in i.reason] == ["one-off"]


def test_remove_refuses_var_and_the_evidence(tree):
    repo, out, cache, _ = tree
    for p in (repo / "var" / "sd_roms", out / "repo", out / "r36s-factory"):
        with pytest.raises(RuntimeError):
            clean.remove([clean.Item(p, 0, "test")], repo, out, cache)
        assert p.exists()
