"""`lume release`: doctor, then the console build, then (optionally) the card.

    lume release [--lang CODE] [--clean] [--jobs N] [--flash /dev/sdX [--yes]]
                 [--roms DIR]

It calls the same functions as `lume build console` and `lume flash console --full`
(no subprocess). `--roms` copies a folder of games (e.g. var/roms_default/) into the ROMS of
the card it has just written, so it needs `--flash`. The steps are injectable for the tests.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path
from typing import Callable

from lume_tool import lang


def _default_doctor() -> int:
    from lume_tool.doctor import main_doctor

    return main_doctor()


def _default_build(language: str, clean: bool, jobs: int | None) -> str:
    """The body of `lume build console`; returns the build id."""
    from lume_tool import jobs as jobs_mod
    from lume_tool import stage_inputs
    from lume_tool.build import build_image_target
    from lume_tool.cli import _heat_guarded
    from lume_tool.targets import get_image

    jobs_mod.set_jobs(jobs)  # the option beats LUME_JOBS
    print(jobs_mod.summary(), flush=True)
    stage_inputs.set_clean(clean)
    image = get_image("console")
    _heat_guarded(lambda: build_image_target(image, language=language))
    return _latest_build_id()


def _latest_build_id() -> str:
    from lume_tool.flash import find_build
    from lume_tool.targets import get_image

    try:
        return find_build(get_image("console"), "latest")[0].name
    except Exception:  # only for the summary line
        return "?"


def _default_flash(device: str, yes: bool, roms: Path | None) -> int:
    from lume_tool.flash import main_flash
    from lume_tool.targets import get_image

    return main_flash(get_image("console"), device, False, "latest", yes, False, roms)


def main_release(language: str | None = None, clean: bool = False, jobs: int | None = None,
                 flash: str | None = None, yes: bool = False, roms: Path | None = None, *,
                 doctor: Callable[[], int] = _default_doctor,
                 build: Callable[[str, bool, int | None], str] = _default_build,
                 flash_card: Callable[[str, bool, Path | None], int] = _default_flash,
                 clock: Callable[[], float] = time.monotonic) -> int:
    if roms is not None and flash is None:
        print("error: --roms copies the games into the card that --flash writes; "
              "give --flash /dev/sdX too", file=sys.stderr)
        return 2
    if yes and flash is None:
        print("error: --yes goes with --flash", file=sys.stderr)
        return 2
    if roms is not None and not Path(roms).is_dir():
        print(f"error: --roms {roms}: not a folder", file=sys.stderr)
        return 2
    language = language or lang.DEFAULT
    lang.retro_language(language)  # validate before anything runs
    started = clock()

    print("== doctor ==", flush=True)
    if doctor() != 0:
        print("release stopped: fix the FAIL lines above (nothing was built)", file=sys.stderr)
        return 1

    print("== build console ==", flush=True)
    build_id = build(language, clean, jobs)
    built = clock()

    card = "not written (no --flash)"
    if flash is not None:
        print(f"== flash console {flash} --full ==", flush=True)
        rc = flash_card(flash, yes, roms)
        if rc != 0:
            print(f"release: build {build_id} done, but the card was NOT written (flash "
                  f"exit {rc})", file=sys.stderr)
            return rc
        card = f"written to {flash}" + (f", games copied from {roms}" if roms else "")

    done = clock()
    print(f"== release summary ==\nbuild:  {build_id} (language {language})\ncard:   {card}\n"
          f"time:   build {_fmt(built - started)}, total {_fmt(done - started)}")
    return 0


def _fmt(seconds: float) -> str:
    m, s = divmod(int(seconds), 60)
    h, m = divmod(m, 60)
    return f"{h}h{m:02d}m{s:02d}s" if h else f"{m}m{s:02d}s"
