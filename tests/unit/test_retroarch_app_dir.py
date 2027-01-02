"""No path of the config is saved from the root as ":/..." (aports/retroarch patch 0046): the two files of
the patch compiled alone, with a /proc/<pid>/exe of the test. The whole RetroArch, with a binary unmounted
while it runs: tests/retroarch/app_dir.py."""

import os
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

from lume_tool.paths import REPO_ROOT, cache_dir

PATCH = REPO_ROOT / "aports/retroarch/0046-lume-a-path-is-not-saved-from-the-root.patch"
SRC = cache_dir() / "distfiles/retroarch-1.22.2.tar.gz"
C = "RetroArch-1.22.2/libretro-common/"
DRIVER = r"""
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <file/config_file.h>

/* in place of the one of the system: what /proc says the program is */
ssize_t readlink(const char *path, char *s, size_t len)
{
   const char *exe = getenv("FAKE_EXE");
   (void)path;
   if (!*exe)
      return -1;
   strncpy(s, exe, len);
   return (ssize_t)strlen(exe);
}

/* save <file> <path> | load <file> */
int main(int argc, char **argv)
{
   char s[4096] = "(none)";
   config_file_t *conf = strcmp(argv[1], "save") ? config_file_new(argv[2]) : config_file_new_alloc();
   if (argc > 3)
   {
      config_set_path(conf, "x", argv[3]);
      config_file_write(conf, argv[2], false);
      config_get_array(conf, "x", s, sizeof(s));
   }
   else
      config_get_path(conf, "x", s, sizeof(s));
   puts(s);
   config_file_free(conf);
   return 0;
}
"""


@pytest.fixture(scope="module")
def run(tmp_path_factory):
    cc = shutil.which("cc") or shutil.which("gcc")
    if cc is None or shutil.which("patch") is None or not SRC.exists():
        pytest.skip("needs a C compiler, patch(1) and the cached RetroArch tarball")
    d: Path = tmp_path_factory.mktemp("app_dir")
    with tarfile.open(SRC) as tar:
        tar.extractall(d, [m for m in tar if m.name.startswith(C)], filter="data")
    top = d / "RetroArch-1.22.2"
    subprocess.run(["patch", "-p1", "-s", "-F0", "-i", PATCH], cwd=top, check=True)
    (d / "driver.c").write_text(DRIVER)
    files = ["file/file_path.c", "file/file_path_io.c", "file/config_file.c", "file/retro_dirent.c", "streams/file_stream.c",
             "vfs/vfs_implementation.c", "string/stdstring.c", "encodings/encoding_utf.c", "compat/compat_strl.c",
             "compat/compat_posix_string.c", "compat/fopen_utf8.c", "compat/compat_strcasestr.c", "lists/string_list.c", "time/rtime.c"]
    subprocess.run([cc, "-D_GNU_SOURCE", "-DRARCH_INTERNAL", "-I", top / "libretro-common/include", "-o", d / "driver", d / "driver.c",
                    *(top / "libretro-common" / f for f in files)], check=True)

    def go(exe, *args):
        env = dict(os.environ, FAKE_EXE=str(exe), HOME="/nowhere/home")
        return subprocess.run([d / "driver", *map(str, args)], env=env, check=True, capture_output=True, text=True).stdout.strip()
    return go


@pytest.mark.parametrize("exe", ["/", "/retroarch", "retroarch", ""])
def test_a_program_without_a_folder_shortens_no_path(run, tmp_path, exe):
    cfg = tmp_path / "x.cfg"
    assert run(exe, "save", cfg, "/storage/states") == "/storage/states"
    assert run(exe, "save", cfg, "/nowhere/home/.config/a") == "~/.config/a"


def test_the_folder_of_the_program_is_still_shortened(run, tmp_path):
    cfg = tmp_path / "x.cfg"
    assert run("/usr/bin/retroarch", "save", cfg, "/usr/bin/assets") == ":/assets"
    assert run("/usr/bin/retroarch", "load", cfg) == "/usr/bin/assets"
    assert run("/usr/bin/retroarch", "save", cfg, "/storage/states") == "/storage/states"


def test_a_damaged_config_is_read_right(run, tmp_path):
    real, app, cfg = tmp_path / "home/config", tmp_path / "bin", tmp_path / "x.cfg"
    real.mkdir(parents=True)
    app.mkdir()

    def load(value):
        cfg.write_text(f'x = "{value}"\n')
        return run(app / "retroarch", "load", cfg)
    assert load(f":{real}") == str(real)
    # a file or a folder that is still to be made, in one that is there
    assert load(f":{real}/history.lpl") == f"{real}/history.lpl"
    # nothing at either place, or something where ":" leads: upstream's
    assert load(":/assets/none") == f"{app}/assets/none"
    (app / "assets").mkdir()
    assert load(":/assets") == f"{app}/assets"
    wrong = Path(f"{app}{real}")
    wrong.mkdir(parents=True)
    assert load(f":{real}") == str(wrong)
    assert load(str(real)) == str(real)
