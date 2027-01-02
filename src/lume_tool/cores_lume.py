"""The `_lume` builds of the libretro cores (game-experience-tuning 11.1, P-114).

One mechanism for every core: `aports/libretro-<core>-lume/APKBUILD` is generated from the
APKBUILD of the upstream build of that core (the local `aports/libretro-<core>/APKBUILD`, or
for the four cores the image takes from Alpine a copy in `aports/_upstream/`), so a change of
the upstream aport (commit, sources, build steps) shows up in the `_lume` one after a
`lume cores-lume`, and a test fails until it does. The generated file is a complete APKBUILD
(abuild and the fingerprint of `lume pkg` read only this folder), with these changes and no
others:

* the package name gets the suffix `-lume`, and the source file names and the checksums
  list follow it (the tarballs are the same); the local source files of the upstream aport
  (its numbered patches) are copied next to the generated APKBUILD, unchanged;
* the upstream `build()` and `package()` stay as they are, renamed `_upstream_build()` and
  `_upstream_package()`, and new ones wrap them;
* the new `build()` appends the CPU flags of the architecture to CFLAGS and CXXFLAGS (armv7:
  `-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard`; aarch64: `-mcpu=cortex-a35`;
  x86_64: none, that build is the upstream one) and empties `_cflags`, the per-architecture
  flags some upstream aports pass themselves (`-marm`, `-mfpu=neon`, covered by these);
* the new `package()` renames the library to `<core>_lume_libretro.so`, writes
  `<core>_lume_libretro.info` from the info file of libretro-core-info with the `corename` and
  the `display_name` marked "(Lume)", and checks the result (NEON on armv7). The marked
  corename only labels the core in RetroArch's lists: the options and remaps folders follow
  the library_name the core itself reports, which stays the upstream one (GA36, 2026-11-20),
  so a _lume core shares them with its upstream build and no migration is needed;
* the Cyclone (68000) and DrZ80 (Z80) variants of the two MAME cores, armv7 only, run the
  upstream build with `USE_CYCLONE=1 USE_DRZ80=1` (and `ARM=1` for mame2000, as the board
  platforms of its Makefile do) through a `make` function;
* the recompilers the upstream build leaves off on the consoles (lume-gpu 5.11, RECOMPILERS):
  the `_lume` and `-lto-lume` builds of picodrive and gpsp add per-architecture make variables
  that turn the dynarec on, and package() checks that a symbol of the dynarec is in the
  library on armv7 and aarch64. The upstream aport stays the baseline, without them;
* the LTO variant of every plain `_lume` build (lume-gpu 5.2, P-10, P-114), package
  `libretro-<core>-lto-lume` and core id `<core>_lto_lume`, adds `-flto=auto` (LTO_FLAGS) to
  the same CPU flags, in CFLAGS, CXXFLAGS and LDFLAGS, and checks after the build that the
  objects really carry LTO bytecode. Built only for the consoles (armv7, aarch64), never in the
  image: it is measured against the `_lume` build without LTO before anything adopts it.

* the PGO variant of the cores with a profile in `aports/_pgo/` (lume-gpu 5.8, PGO_PROFILES),
  package `libretro-<core>-pgo-lume` and core id `<core>_pgo_lume`, built only for the
  architectures that have a profile: the profile of training runs on the console (an
  instrumented `-fprofile-generate` build run on the test games), pinned by its sha512 as a
  source file, is unpacked by abuild and read with `-fprofile-use` and
  `-fprofile-prefix-path=$builddir`, so the names, made relative to the build folder once
  (`lume cores-lume` does not make profiles), match whatever the build folder is. Out of the
  image until the A/B adopts it. A core in PGO_IN_LUME has no such package: its plain `_lume`
  build reads the profile and keeps the core id.

* the patches of `aports/_lume_patches/<upstream>/*.patch` (LUME_PATCH_DIR), changes that only
  the Lume builds of a core carry (the gpsp link cable and the parallel-n64 input lockstep,
  both over netpacket, and the gambatte network link cable, lume-link): copied next to the
  generated APKBUILD, added to its source= and pinned by their sha512 like the tarball; abuild
  applies them in its default prepare(). The upstream aport stays without them, and so do the
  Cyclone builds (another emulator). A core in PATCH_MARKERS gets a check in package() that a
  text of its patches is in the library.

* an upstream aport that ships a file besides the core (prboom's factory `prboom.wad` in
  `/usr/share/lume/bios-seed/`, doom-core D4) declares `replaces=` with its builds; each
  generated build gets `replaces=` with the upstream package and every other build of the
  same core, so any two of them install together and own the shared file in turn.

No `-Ofast`, and LTO only in the LTO variant: the optimisation level is the one of the
upstream Makefile.
"""

from __future__ import annotations

import hashlib
import re
import sys
from dataclasses import dataclass
from pathlib import Path

from lume_tool.paths import REPO_ROOT

APORTS = REPO_ROOT / "aports"
UPSTREAM_COPIES = APORTS / "_upstream"
# Patches only the Lume builds of a core carry: aports/_lume_patches/<upstream>/*.patch
LUME_PATCH_DIR = APORTS / "_lume_patches"
# A text only the Lume patches of a core put in its library, checked by package(): the patches
# were applied and their code was built (gambatte builds its link cable only with HAVE_NETWORK,
# which the Makefile sets per platform)
PATCH_MARKERS = {
    # (patch 0007: both Game Boys of a match in each console)
    "libretro-gambatte": "pair: start as the ",
    # the mark at the end of the save state of the one 32/64-bit layout (lume-link 11.7)
    "libretro-genesis-plus-gx": "LUME-PTR64-STATE",
    # the same mark, in the SICPU of the one 32/64-bit save state layout (lume-link 11.9)
    "libretro-snes9x2005-plus": "LUME-PTR64-STATE",
    # the QSound state without its bank pointer, the same on 32 and 64 bit (lume-link)
    "libretro-fbalpha2012": "LUME-QSOUND-STATE",
    # the second GBA of a match, in a copy of the core (patch 0009)
    "libretro-gpsp": "gpsp-pair",
    # the option of the sprites drawn by turns (game-integrity-effects D15)
    "libretro-fceumm": "fceumm_steady_sprites",
    # the check of the wait loop that the deco32 board skips (emulator-code-tuning 8.4)
    "libretro-fbneo": "Lume: no wait loop at",
    # the tiles of a layer drawn from ROM that are kept (emulator-code-tuning 8.5)
    "libretro-mame2003-plus": "Lume: the equal tiles of a layer",
}

# Lines of the info file a core's Lume patches make true, set in the info file of every Lume build
# of that core (only a core with patches in aports/_lume_patches): `key = "value"` replaces the
# line of libretro-core-info, and package() checks it.
INFO_OVERRIDES: dict[str, tuple[tuple[str, str], ...]] = {
    # the QSound state without its bank pointer (patch 0001) makes the state the same on 32 and
    # 64 bit, so RetroArch's netplay may run the core in a match (lume-link)
    # The number goes up with each patch that changes the emulation or the state: patches 0010 and 0011
    # do both, and a console without them must not join a match
    # (lume2: patch 0013 puts bits in the state that a console without it would not put back)
    "libretro-fbalpha2012": (("savestate_features", "deterministic"), ("display_version", "v0.2.97.29-lume2")),
    # patch 0005 changes what the games see in the frames a match runs again: both consoles or none
    # (lume2: patch 0006 puts the pads in the state, and every check would find a console without them)
    "libretro-genesis-plus-gx": (("display_version", "v1.7.4-lume2"),),
    # patch 0003 makes the state bigger: a console without it cannot take the state of the other.
    # Patch 0004 changes one byte of it (the palette flag of the 32X), which every check would find
    "libretro-picodrive": (("display_version", "1.99-lume2"),),
    # lume-link compares this text before a match, and patches 0013 and 0014 change what the games see:
    # a console without them must not join. The number goes up with each patch that changes the emulation
    "libretro-snes9x2005-plus": (("display_version", "v1.36-lume1"),),
    # lume-link compares this text before a match, and patch 0001 changes when a game draws its
    # random numbers: a console without it must not join. The number goes up with each patch that
    # changes the emulation (emulator-code-tuning 8.4)
    "libretro-fbneo": (("display_version", "v1.0.0.03-lume1"),),
    # in a match each console runs both games (gambatte 0007, gpSP 0009): with a console of before, the
    # GB has no cable at all and the GBA has the slow one
    "libretro-gambatte": (("display_version", "v0.5.0-lume1"),),
    "libretro-gpsp": (("display_version", "Git-lume1"),),
}

FLAGS = {
    "armv7": "-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard",
    "aarch64": "-mcpu=cortex-a35",
    "x86_64": "",
}

# Link-time optimisation, only in the LTO variant (`-lto-lume`): `auto` runs the LTRANS jobs in
# parallel through the make jobserver. Slim objects (no -ffat-lto-objects): a link step that
# does not go through the gcc driver with the linker plugin fails instead of quietly building
# without LTO.
LTO_FLAGS = "-flto=auto"

# Cores whose build reads data back out of an object file, which a slim LTO object does not
# have: they get fat objects (machine code and LTO bytecode both), so the build works and the
# LTO check still sees the bytecode. mupen64plus-next makes asm_defines_gas.h with
# `strings asm_defines.o` for its ARM dynarec (5.6, GA36 build of 2026-12-06).
LTO_FAT = ("libretro-mupen64plus-next",)
LTO_FAT_FLAGS = "-ffat-lto-objects"

# The architectures the LTO variant is built for: the consoles (x86_64 is the vm, whose cores
# are the upstream builds; an LTO build there measures nothing)
LTO_ARCHES = ("armv7", "aarch64")

# Profile-guided builds (lume-gpu 5.8): the architectures with a training profile per core. The
# profile is `aports/_pgo/<upstream>-<arch>.tar.xz`, one top folder `pgo-profile-<arch>/` of
# .gcda files named relative to the build folder (see the module docstring).
PGO_DIR = APORTS / "_pgo"
PGO_PROFILES: dict[str, tuple[str, ...]] = {
    # GA36, 2026-12-07: libretro-fbneo-pgogen-lume on arcade games #1-#3 of the test set
    "libretro-fbneo": ("armv7",),
    # 2026-12-30, on the PC under QEMU (the counters do not depend on the machine), with patches 0001
    # to 0004: arcade games #7, #8, #9 and #11 of the test set and one CPS-1 game, 3000 frames each;
    # #8 and #9 do not take the paths of the tile patches. Until then: GA36, 2026-12-11, #5-#7. Trained
    # again the same day with the fortify headers of the builder: without them 328 functions lost it
    "libretro-mame2003-plus": ("armv7",),
}
# Cores whose plain `_lume` build itself takes the profile (no `-pgo-lume` package): the A/B was
# won on every console that ships the core, and keeping the core id keeps the options and the
# per-game choices already on the cards.
PGO_IN_LUME: dict[str, tuple[str, ...]] = {
    # both consoles, 2026-12-28, each with its own profile, trained on the PC: the counters do not
    # depend on the machine, so the build with them ran under QEMU (framelog.c, six games of 1200
    # frames from a save state, three with the Super FX chip). A/B/A on the consoles with patches
    # 0003 to 0008 in both: a frame 2.3% faster on the GA36 (8.64 -> 8.45 ms) and 5.2% on the R36S
    # (7.21 -> 6.84 ms) (emulator-code-tuning 2.2). Trained again the same way with patches 0009 to
    # 0011, which change the interpreter of the chip (6.4)
    "libretro-snes9x2005-plus": ("armv7", "aarch64"),
    # R36S, 2026-12-30, trained on the PC under QEMU with the -pgogen-lume package: random buttons
    # in four Mega Drive, two Game Gear, one Master System and one Sega CD game, 2400 frames each,
    # and one Mega Drive game with a chip in the cartridge, 3000. A test core trained the same way,
    # but without the headers of the builder, had the frame 5.4 to 9.6% faster on the console; the
    # package, on 2026-12-31, 5.6 to 8.7% in seven games, same picture and sound. The GA36 waits
    # for its own measure (emulator-code-tuning 7.7)
    "libretro-genesis-plus-gx": ("aarch64",),
    # both consoles, 2026-12-23, each with its own profile: libretro-picodrive-pgogen-lume in two
    # 3-minute 32X matches (two games; the game of the link suite out of the training). A/B on a
    # third game (staterun bench, 1200 frames, twice each): the frame 3.8% faster on the R36S
    # (16.36 -> 15.75 ms) and 3.6% on the GA36 (18.75 -> 18.07 ms); with patch 0002 the 32X
    # match at 49.7 of 50 fps (lume-link 11.12)
    "libretro-picodrive": ("armv7", "aarch64"),
    # both consoles, 2026-12-19, each with its own profile: libretro-parallel-n64-pgogen-lume on
    # N64 games #1 and #4 (60 s each); up to +6% on the GA36 and +5% on the R36S (the user,
    # 2026-12-19; psp-n64-portmaster 9)
    "libretro-parallel-n64": ("armv7", "aarch64"),
}
# A function whose control flow changed since the training (a new libc header in a distro upgrade)
# is built without its profile, with a warning instead of an error: one cold function must not stop
# the image (distro-upgrade 4.2: extract_basename of fbneo on Alpine 3.25). The warnings stay in the
# build log (`coverage-mismatch`): more than a few, or one in a hot function, means a new training.
PGO_FLAGS = ("-fprofile-partial-training -fprofile-correction -Wno-missing-profile "
             "-Wno-error=coverage-mismatch")
# The training builds (`-pgogen-lume`): the same flags as every _lume build of abuild plus the
# instrumentation, so the profile matches the official build; the profile goes to the card,
# under PGO_CARD_DIR/<core id>, named relative to the build folder already.
PGO_TRAIN = {
    # SNES: the Super FX games keep the GA36 at its top clock and below full speed (95%), the R36S
    # at the edge of it (2026-12-27); each console its own profile
    "libretro-snes9x2005-plus": ("armv7", "aarch64"),
    "libretro-fbneo": ("armv7",),
    "libretro-mame2003-plus": ("armv7",),
    # Mega Drive, Master System, Game Gear and Sega CD: one core for four systems (2026-12-30)
    "libretro-genesis-plus-gx": ("armv7", "aarch64"),
    # N64, limited by the CPU on both consoles: each one trains its own profile (2026-12-18)
    "libretro-parallel-n64": ("armv7", "aarch64"),
    # 32X: picodrive alone uses the whole frame on both consoles, so a match cannot keep 50 fps
    # (lume-link 11.11); the user asked for PGO on it (2026-12-23), each console its own profile
    "libretro-picodrive": ("armv7", "aarch64"),
}
PGO_CARD_DIR = "/storage/.lume-test/pgo"
# Cores whose build stops when a function lost its profile, instead of only warning: the profile was
# trained with the code of the package and none is lost (2026-12-30: a training without the fortify
# headers of Alpine lost 328 functions of MAME and nobody saw it; docs/BUILD.md). A core enters here
# with a profile that passes `lume profile-check` on the log of its package. The others still have
# functions changed by patches after the training.
PGO_STRICT = ("libretro-genesis-plus-gx", "libretro-mame2003-plus")
# Packages written by hand, not generated here, that take a profile the same way (`source=`, the
# flags of PGO_FLAGS and the stop without a profile are in their own APKBUILD)
PGO_BY_HAND: dict[str, tuple[str, ...]] = {
    # the Saturn core of the GA36, limited by the CPU (saturn-emulator 5.2)
    "libretro-yabause": ("armv7",),
    # the Saturn emulator of the R36S: trained on the console, the picture needs its GPU (5.2)
    "yabasanshiro-standalone": ("aarch64",),
}


def pgo_profile_name(upstream: str, arch: str) -> str:
    return f"{upstream}-{arch}.tar.xz"


def pack_profile(upstream: str, arch: str, gcda_dir: Path) -> Path:
    """Pack the .gcda files a training build wrote (copied back from the card) into
    aports/_pgo/<upstream>-<arch>.tar.xz: one top folder pgo-profile-<arch>/, sorted names,
    no times or owners, so the same profile always gives the same bytes and checksum. The
    names must already be relative to the build folder (the -pgogen-lume builds use
    -fprofile-prefix-path); a name with a mangled absolute path is refused."""
    import io
    import tarfile

    if arch not in PGO_TRAIN.get(upstream, ()) + PGO_BY_HAND.get(upstream, ()):
        raise CoresLumeError(f"{upstream} has no PGO training build for {arch} (PGO_TRAIN)")
    files = sorted(p for p in Path(gcda_dir).iterdir() if p.suffix == ".gcda")
    if not files:
        raise CoresLumeError(f"no .gcda in {gcda_dir}")
    absolute = [p.name for p in files if p.name.startswith("#")]
    if absolute:
        raise CoresLumeError(f"{len(absolute)} profile file(s) carry an absolute build path "
                             f"(not from a -pgogen-lume build), e.g. {absolute[0]}")
    out = PGO_DIR / pgo_profile_name(upstream, arch)
    out.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(out, "w:xz", preset=9) as tar:
        for p in files:
            data = p.read_bytes()
            info = tarfile.TarInfo(f"pgo-profile-{arch}/{p.name}")
            info.size, info.mtime, info.mode = len(data), 0, 0o644
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    return out


# The per-architecture flags the upstream aports put in `_cflags`: the generated build drops
# them because FLAGS already has these (neon-vfpv4 is a NEON FPU of the Cortex-A7).
UPSTREAM_CFLAGS_COVERED = {"-marm", "-mfpu=neon"}


@dataclass(frozen=True)
class Variant:
    upstream: str                  # upstream aport name, e.g. "libretro-mame2000"
    cyclone: bool = False          # the Cyclone/DrZ80 build of a MAME core (armv7 only)
    make_args: str = ""            # added to every make call of the build
    label: str = "Lume"            # appended to corename and display_name, in parentheses
    arch: str | None = None        # replaces the arch= of the upstream aport
    lto: bool = False              # the LTO variant of the _lume build (LTO_FLAGS)
    pgo: bool = False              # the PGO variant (a profile in PGO_PROFILES)
    pgo_gen: bool = False          # the PGO training variant (PGO_TRAIN)

    @property
    def package(self) -> str:
        return (self.upstream + ("-cyclone" if self.cyclone else "")
                + ("-lto" if self.lto else "") + ("-pgo" if self.pgo else "")
                + ("-pgogen" if self.pgo_gen else "") + "-lume")

    @property
    def suffix(self) -> str:
        """What the core id gets after the upstream id (`_lto_lume` for fbneo_lto_lume)."""
        return (("_cyclone" if self.cyclone else "") + ("_lto" if self.lto else "")
                + ("_pgo" if self.pgo else "") + ("_pgogen" if self.pgo_gen else "") + "_lume")

    @property
    def profile_arches(self) -> tuple[str, ...]:
        """The architectures this build reads a PGO profile on, () for a build without one."""
        if self.pgo:
            return PGO_PROFILES[self.upstream]
        if self.cyclone or self.lto or self.pgo_gen:
            return ()
        return PGO_IN_LUME.get(self.upstream, ())


# The 12 local cores and the 4 Alpine ones (copies in aports/_upstream)
CORES = (
    "libretro-fceumm", "libretro-nestopia", "libretro-gambatte", "libretro-gpsp",
    "libretro-snes9x2005-plus", "libretro-genesis-plus-gx", "libretro-picodrive",
    "libretro-fbneo", "libretro-fbalpha2012", "libretro-fbalpha2012-cps1",
    "libretro-fbalpha2012-cps2", "libretro-fbalpha2012-neogeo", "libretro-pcsx-rearmed",
    "libretro-mednafen-pce-fast", "libretro-mame2003-plus", "libretro-mame2000",
    # Atari 2600 (section 16 of game-experience-tuning, P-132)
    "libretro-stella",
    # Nintendo 64 (psp-n64-portmaster 2.3, Glide64)
    "libretro-parallel-n64",
    # Nintendo 64 on the R36S (GLideN64; catalog core_by_arch aarch64, 2026-12-02)
    "libretro-mupen64plus-next",
    # Doom (doom-core)
    "libretro-prboom",
    # MSX and ColecoVision (msx-core)
    "libretro-bluemsx",
    # WonderSwan and WonderSwan Color (wonderswan-core)
    "libretro-mednafen-wswan",
    # Neo Geo Pocket and Neo Geo Pocket Color (neogeo-pocket-core)
    "libretro-mednafen-ngp",
)

VARIANTS = tuple(Variant(c) for c in CORES) + (
    Variant("libretro-mame2000", True, "ARM=1 USE_CYCLONE=1 USE_DRZ80=1", "Lume, Cyclone",
            "armv7"),
    Variant("libretro-mame2003-plus", True, "USE_CYCLONE=1 USE_DRZ80=1", "Lume, Cyclone",
            "armv7"),
) + tuple(Variant(c, label="Lume, LTO", lto=True) for c in CORES) + tuple(
    Variant(c, label="Lume, PGO", pgo=True) for c in PGO_PROFILES) + tuple(
    Variant(c, label="Lume, PGO training", pgo_gen=True) for c in PGO_TRAIN)
# (lume-gpu 5.2: one LTO variant per plain _lume build; none for the suspended Cyclone ones;
# 5.8: one PGO variant per core with a profile)

# Variants whose aport is kept but which are out of the image (commented out in their package
# list), with the reason. GA36, 2026-11-20: abuild refuses the Cyclone/DrZ80 builds for text
# relocations (the assembly is not position independent); the user decides the way out (P-114).
SUSPENDED = {
    "libretro-mame2000-cyclone-lume": "text relocations (P-114)",
    "libretro-mame2003-plus-cyclone-lume": "text relocations (P-114)",
}


# The _lume builds that won against the upstream build (game-experience-tuning 11.3, the
# user's decision of 2026-11-20) and replace it in the image (rootfs/packages.txt) and in the
# catalog. Every other _lume aport stays out of the image, ready to be measured again.
ADOPTED = (
    "libretro-snes9x2005-plus-lume",
    "libretro-genesis-plus-gx-lume",
    "libretro-pcsx-rearmed-lume",
    # Atari 2600 (16.3, P-132): the default of the system until the A/B of 16.4 decides
    "libretro-stella-lume",
    # Nintendo 64 (psp-n64-portmaster D1): only the _lume build ships, never measured against
    # the upstream one
    "libretro-parallel-n64-lume",
    # (mupen64plus_next, GLideN64, left the image 2026-12-21: one core per system, the user)
    # 32X and GBA (lume-gpu 5.11, the GA36 2026-12-07): the builds with the recompiler, 32X
    # from 38.7% to full speed, GBA at full speed on 600 MHz instead of 874
    "libretro-picodrive-lume",
    "libretro-gpsp-lume",
    # fbneo with PGO (lume-gpu 5.8, the user, 2026-12-07): +7% and +2% on the two GA36 arcade
    # games that still hit the CPU limit; armv7 has the profile, aarch64 builds the plain _lume
    # flags until the R36S training
    "libretro-fbneo-pgo-lume",
    # mame2003_plus with PGO (lume-gpu 5.8, the user, 2026-12-12): 95.5% -> 99.0% on the GA36
    # arcade game under full speed, audio underrun seconds 79 -> 30 of 120; the core of 5 of
    # the user's 8 arcade games. aarch64 builds the plain _lume flags until the R36S training
    "libretro-mame2003-plus-pgo-lume",
    # Doom (doom-core 4.8, the user, 2026-12-14: one core only, the best of the three): the
    # LTO build won the A/B on the GA36 (full speed on the four games with 948 against 1042 MHz
    # on game 1 and never above the others), so it is the only Doom core of the image
    "libretro-prboom-lto-lume",
    # GB and GBC (lume-link 8.1): the build that carries the network link cable patch
    # (aports/_lume_patches/libretro-gambatte), the one GB core of the image; even with the
    # upstream build on the GA36 (11.3, 2026-11-20: same clock, same frame rate)
    "libretro-gambatte-lume",
    # NES (game-integrity-effects D15, the user, 2026-12-27): the build with the sprites drawn by
    # turns put together (aports/_lume_patches/libretro-fceumm)
    "libretro-fceumm-lume",
    # Arcade, CPS-1, CPS-2 and Neo Geo (lume-link, the user, 2026-12-21): the build with the QSound
    # state patch, whose info file says deterministic, so the system's own core plays in a match;
    # even with the upstream build on the GA36 (11.3, 2026-11-20)
    "libretro-fbalpha2012-lume",
    # MSX and ColecoVision (msx-core D7, 2026-12-26): full speed with the three builds on both
    # consoles; the LTO one asks for the lowest clock (GA36: 636 MHz against 654 of _lume and
    # 659 of upstream, R36S: 775 against 782 and 773)
    "libretro-bluemsx-lto-lume",
    # WonderSwan (wonderswan-core D5): the only core of the system until the A/B of the three
    # builds (task 3.2) decides
    "libretro-mednafen-wswan-lume",
    # Neo Geo Pocket (neogeo-pocket-core 3.2): the three builds tie in speed; the LTO one asks for
    # the lowest clock (GA36: 1152 MHz against 1200 of the other two, R36S: 1003 against 1103)
    "libretro-mednafen-ngp-lto-lume",
)

# Adopted cores whose upstream build stays in the image too, as the alternative core of the
# system in the catalog: only the arcade ones (fbneo, the CPS-3 default and the alternative of
# the PGO build; mame2003_plus, the alternative of its PGO build). The image ships only the
# selected core of every other system (the user, 2026-12-21: Doom since doom-core 4.8, GBA and
# the rest since lume-link), so the upstream prboom, gpsp, picodrive and stella left it.
UPSTREAM_ALSO_IN_IMAGE = ("libretro-fbneo", "libretro-mame2003-plus")


@dataclass(frozen=True)
class Recompiler:
    make_args: tuple[tuple[str, str], ...]   # (CARCH, variables added to every make call)
    symbol: str                              # a function of the dynarec, checked in the .so
    what: str                                # one comment line for the generated aport


# Dynarecs the upstream build does not turn on for the consoles (lume-gpu 5.11). The variables
# are the ones upstream's own ARM builds set (read in the pinned sources); x86_64 keeps the
# upstream build. Applied to the `_lume` and `-lto-lume` builds of the core, never to the
# upstream aport, which stays the baseline they are measured against.
RECOMPILERS = {
    # The "unix" platform of Makefile.libretro takes ARCH from `gcc -dumpmachine`, "armv7" on
    # Alpine, and the Makefile turns use_sh2drc on only for ARCH "arm" (or aarch%, x86%...):
    # the GA36 runs the two SH-2 of the 32X on the interpreter (Sega CD has no SH-2). use_sh2drc=1 alone is the set of
    # upstream's own ARMv7 libretro build (jni/Android.mk, armeabi-v7a): the SH-2 dynarec, the
    # other ARM assembly (Cyclone, DrZ80, SVP drc, asm renderers, which ARCH=arm would bring)
    # off: not all of it is position independent (mix_arm.S loads absolute addresses from
    # .text, DrZ80 has address tables), and abuild refuses text relocations (the Cyclone/DrZ80
    # MAME builds, P-114). aarch64 already has it (ARCH "aarch64"), checked by the symbol only.
    "libretro-picodrive": Recompiler(
        (("armv7", "use_sh2drc=1"),), "sh2_execute_drc",
        "SH-2 dynarec (32X) on armv7\n# (on aarch64 upstream already builds it)"),
    # The "unix" platform of the gpsp Makefile sets HAVE_DYNAREC only on x86; the ARM (arm/
    # arm_stub.S) and ARM64 (arm/arm64_stub.S) backends need HAVE_DYNAREC=1 and CPU_ARCH, the
    # set of upstream's own Android build (jni/Android.mk) and of its armv*/arm64 platforms.
    # MMAP_JIT_CACHE follows from HAVE_DYNAREC in the unix platform (no RWX section).
    "libretro-gpsp": Recompiler(
        (("armv7", "HAVE_DYNAREC=1 CPU_ARCH=arm"), ("aarch64", "HAVE_DYNAREC=1 CPU_ARCH=arm64")),
        "execute_arm_translate_internal",
        "ARM/ARM64 dynarec of the GBA CPU\n# (the unix platform of the Makefile turns it on only for x86)"),
}


class CoresLumeError(Exception):
    pass


def upstream_path(name: str) -> Path:
    local = APORTS / name / "APKBUILD"
    return local if local.is_file() else UPSTREAM_COPIES / f"{name}.APKBUILD"


def core_id(text: str) -> str:
    """The core id of an upstream APKBUILD (`fbneo` for fbneo_libretro.so)."""
    ids = set(re.findall(r"/usr/lib/libretro/(\w+)_libretro\.so", text))
    if len(ids) != 1:
        raise CoresLumeError(f"expected one core library in package(), found {sorted(ids)}")
    return ids.pop()


def lume_patches(v: Variant) -> list[str]:
    """The file names of the patches only the Lume builds of this core carry, in order."""
    folder = LUME_PATCH_DIR / v.upstream
    if v.cyclone or not folder.is_dir():
        return []
    return sorted(p.name for p in folder.glob("*.patch"))


def lume_id(v: Variant) -> str:
    """The new core id: the library is `<id>_libretro.so`, the info `<id>_libretro.info`."""
    return core_id(upstream_path(v.upstream).read_text()) + v.suffix


def lto_arch(text: str) -> str:
    """The arch= of an LTO variant: the consoles (LTO_ARCHES) the upstream aport builds for."""
    m = re.search(r'^arch="([^"]*)"$', text, re.M)
    arches = (m.group(1) if m else "all").split()
    return " ".join(a for a in LTO_ARCHES
                    if f"!{a}" not in arches and any(x in ("all", a) for x in arches))


def variant_arch(v: Variant, text: str) -> str | None:
    """The arch= the generated aport gets, or None to keep the upstream one. A suspended
    variant gets "" (never built), an LTO one the consoles of the upstream (lto_arch)."""
    if v.package in SUSPENDED:
        return ""
    if v.lto:
        # adopted (doom-core 4.8): every architecture of the upstream, like an adopted PGO
        # build; under measurement: the consoles only
        return v.arch if v.package in ADOPTED else lto_arch(text)
    if v.pgo:
        # adopted: every architecture of the upstream, like the plain _lume build (one without a
        # profile builds the plain _lume flags, the vm's x86_64 the upstream build); under
        # measurement: only the architectures with a profile
        return v.arch if v.package in ADOPTED else " ".join(PGO_PROFILES[v.upstream])
    if v.pgo_gen:
        return " ".join(PGO_TRAIN[v.upstream])
    return v.arch


def _sub1(pattern: str, repl: str, text: str, what: str) -> str:
    new, n = re.subn(pattern, repl, text, count=1, flags=re.M)
    if n != 1:
        raise CoresLumeError(f"no {what} in the upstream APKBUILD")
    return new


def _assignment(text: str, key: str) -> str | None:
    m = re.search(rf'^{key}=(?:"([^"]*)"|(\S*))$', text, re.M)
    return None if m is None else (m.group(1) if m.group(1) is not None else m.group(2))


_WRAPPER = r'''
# --- Lume build (generated by lume_tool.cores_lume from the upstream aport; edit the generator,
# not this block). @WHAT@ ---
_lume_core="@CORE@"
_lume_id="@ID@"
_lume_label="@LABEL@"
_lume_infodir=/usr/share/libretro/info   # where libretro-core-info installs the info files
case "$CARCH" in
armv7) _lume_flags="@ARMV7@" ;;
aarch64) _lume_flags="@AARCH64@" ;;
*) _lume_flags="" ;;
esac
@LTO@@MAKE@
build() {
	# the flags go last in the CFLAGS/CXXFLAGS of the environment, which every Makefile of this
	# core takes (checked with make -n); `_cflags` is the per-arch part that some upstream
	# aports add themselves, covered by the flags
	_cflags=""
	if [ -n "$_lume_flags" ]; then
		export CFLAGS="$CFLAGS $_lume_flags"
		export CXXFLAGS="$CXXFLAGS $_lume_flags"
		# and in the LDFLAGS: a core whose Makefile links with -flto (Stella) makes its code at
		# the link, which would otherwise fall back to the distro default (armv7: no NEON)
		export LDFLAGS="$LDFLAGS $_lume_flags"
	fi
@UPSTREAM_BUILD@}

package() {
	_upstream_package
	_libdir="$pkgdir"/usr/lib/libretro
	_so="$_libdir/${_lume_id}_libretro.so"
	mv "$_libdir/${_lume_core}_libretro.so" "$_so" || return 1
	# the info file of the upstream core (libretro-core-info) under the new core id; its
	# corename names the folder of the options of the core, so it must differ
	_info="$_lume_infodir/${_lume_core}_libretro.info"
	_out="$pkgdir"/usr/share/libretro/info/${_lume_id}_libretro.info
	[ -f "$_info" ] || { error "$_info is missing (libretro-core-info)"; return 1; }
	install -dm755 "$pkgdir"/usr/share/libretro/info
	sed -e "s/^\(corename *= *\"[^\"]*\)\"/\1 (${_lume_label})\"/" \
		-e "s/^\(display_name *= *\"[^\"]*\)\"/\1 (${_lume_label})\"/" \
@INFO_SED@		"$_info" > "$_out"
	grep -q "^corename *= *\".*(${_lume_label})\"" "$_out" \
		|| { error "no corename in $_info"; return 1; }
@INFO_CHECK@	# armv7: the flags reached the compiler (the FPU default of the distro is vfpv3-d16, no NEON)
	if [ "$CARCH" = armv7 ]; then
		_attrs=$(readelf -A "$_so") || return 1
		echo "$_attrs" | grep -E 'Tag_(CPU_name|CPU_arch|FP_arch|Advanced_SIMD_arch)'
		echo "$_attrs" | grep -q Tag_Advanced_SIMD_arch \
			|| { error "no NEON in $_so: the CPU flags did not reach the compiler"; return 1; }
@CYCLONE_CHECK@	fi
@RECOMPILER_CHECK@@PATCH_CHECK@}
'''

_PATCH_CHECK = '''	# the Lume patches are in the library (aports/_lume_patches)
	grep -qF "@MARKER@" "$_so" \\
		|| { error "the Lume patches are not in $_so"; return 1; }
'''

_RECOMPILER = '''
# the recompiler the upstream build leaves off (lume-gpu 5.11): @WHAT@
case "$CARCH" in
@CASES@*) _lume_make="" ;;
esac
make() {
	command make "$@" $_lume_make
}
'''

_RECOMPILER_CHECK = '''	# the recompiler is in the library (lume-gpu 5.11)
	case "$CARCH" in
	armv7|aarch64)
		_syms=$(readelf -sW "$_so") || return 1
		echo "$_syms" | grep -qw @SYMBOL@ \\
			|| { error "@SYMBOL@ is not in $_so: the recompiler is off"; return 1; }
		;;
	esac
'''

_MAKE = '''
# Cyclone (68000) and DrZ80 (Z80): the ARM assembly CPU cores of this emulator
make() {
	command make "$@" @ARGS@
}
'''

_CYCLONE_CHECK = '''		# the assembly CPU cores really are in the library
		_syms=$(readelf -sW "$_so") || return 1
		for _s in CycloneRun DrZ80Run; do
			echo "$_syms" | grep -q "$_s" || { error "$_s is not in $_so"; return 1; }
		done
'''


_LTO = '''# the LTO variant (lume-gpu 5.2): link-time optimisation on top of the CPU flags, measured
# against the _lume build without it before anything adopts it
_lume_flags="$_lume_flags @LTO_FLAGS@"
'''

_PGO_TEST_ONLY = '''# a test package until the A/B adopts it: no image build compiles it, only `lume pkg`
_lume_test_only=1
'''

_PGO = '''# the PGO variant (lume-gpu 5.8): the profile of training runs on the console, unpacked by
# abuild from its pinned source; -fprofile-prefix-path makes its names relative to the build
# folder, whatever that folder is. An architecture without a profile yet builds the plain _lume
# flags (an adopted core ships on both consoles, its profile trained on each in turn)
_lume_pgo_arches="@PGO_ARCHES@"
case " $_lume_pgo_arches " in
*" $CARCH "*) _lume_flags="$_lume_flags -fprofile-use=$srcdir/pgo-profile-$CARCH -fprofile-prefix-path=$builddir @PGO_FLAGS@" ;;
esac
'''

_PGO_GEN = '''# a test package (never in an image): the instrumented build for the training runs
_lume_test_only=1
# the PGO training variant (lume-gpu 5.8): the flags of every _lume build plus the counters; the
# profile is written on the console under @DIR@ when the core is unloaded, named relative to
# the build folder, and made into aports/_pgo/<upstream>-<arch>.tar.xz for the -pgo-lume build
_lume_flags="$_lume_flags -fprofile-generate=@DIR@ -fprofile-update=prefer-atomic -fprofile-prefix-path=$builddir"
'''

_PGO_BUILD = r'''	# the profile is there for the architectures that have one (an empty one would build
	# without it, silently)
	case " $_lume_pgo_arches " in
	*" $CARCH "*)
		ls "$srcdir/pgo-profile-$CARCH"/*.gcda >/dev/null 2>&1 \
			|| { error "no profile in $srcdir/pgo-profile-$CARCH"; return 1; } ;;
	esac
@PGO_RUN@'''

# the warnings of a lost profile, the ones of lume_tool.profile_check (LOG_NAME is its file)
_PGO_STRICT_RUN = r'''	# a function that is not the one of the training is built without its profile, and GCC only
	# warns: stop there (PGO_STRICT). "source locations have changed" is not a loss
	_log="$srcdir/profile-build.log"
	_upstream_build > "$_log" 2>&1 || { cat "$_log"; return 1; }
	cat "$_log"
	if grep -E "(control flow of function|number of counters in profile data for function) .* does not match" "$_log"; then
		error "the functions above lost their profile: train it again (docs/BUILD.md)"
		return 1
	fi
'''

_UPSTREAM_BUILD = "\t_upstream_build\n"

_LTO_BUILD = r'''	_upstream_build || return 1
	# LTO reached the compiler: an object of the build carries LTO bytecode (the assembly
	# objects of a core have none, so one is enough)
	for _o in $(find . -name '*.o' -type f); do
		readelf -SW "$_o" 2>/dev/null | grep -q '\.gnu\.lto_' && return 0
	done
	error "no LTO bytecode in the objects: the LTO flags did not reach the compiler"
	return 1
'''


def lto_flags(v: Variant) -> str:
    """The flags the LTO variant adds: LTO_FLAGS, plus fat objects for the LTO_FAT cores."""
    return LTO_FLAGS + (f" {LTO_FAT_FLAGS}" if v.upstream in LTO_FAT else "")


def recompiler(v: Variant) -> Recompiler | None:
    """The recompiler a variant turns on: the `_lume` and LTO builds of a RECOMPILERS core."""
    return None if v.cyclone else RECOMPILERS.get(v.upstream)


def _recompiler_block(r: Recompiler) -> str:
    cases = "".join(f'{a}) _lume_make="{args}" ;;\n' for a, args in r.make_args)
    return _RECOMPILER.replace("@WHAT@", r.what).replace("@CASES@", cases)


def _wrapper(v: Variant, text: str) -> str:
    out = _WRAPPER
    rec = recompiler(v)
    info = INFO_OVERRIDES.get(v.upstream, ()) if lume_patches(v) else ()
    what = ("CPU flags of the architecture and LTO, nothing else changed (no -Ofast)" if v.lto
            else "CPU flags of the architecture and the PGO profile, nothing else changed "
                 "(no -Ofast, no LTO)" if v.profile_arches
            else "CPU flags of the architecture and the PGO counters (training build), "
                 "nothing else changed" if v.pgo_gen
            else "CPU flags of the architecture, nothing else changed (no -Ofast, no LTO)")
    if (v.pgo or v.pgo_gen) and (v.lto or v.cyclone or (v.pgo and v.pgo_gen)):
        raise CoresLumeError(f"{v.package}: PGO goes on the plain _lume build only")
    if rec:
        what = what.replace("nothing else changed", "dynarec on (5.11), nothing else")
    if rec and v.make_args:
        raise CoresLumeError(f"{v.package}: make_args and a recompiler both define make()")
    for key, value in (
        ("@WHAT@", what),
        ("@CORE@", core_id(text)), ("@ID@", lume_id(v)), ("@LABEL@", v.label),
        ("@ARMV7@", FLAGS["armv7"]), ("@AARCH64@", FLAGS["aarch64"]),
        ("@LTO@", (_LTO.replace("@LTO_FLAGS@", lto_flags(v)) if v.lto else "")
         + ((("" if v.package in ADOPTED else _PGO_TEST_ONLY)
             + _PGO.replace("@PGO_FLAGS@", PGO_FLAGS)
             .replace("@PGO_ARCHES@", " ".join(v.profile_arches))) if v.profile_arches else "")
         + (_PGO_GEN.replace("@DIR@", f"{PGO_CARD_DIR}/{core_id(text)}") if v.pgo_gen
            else "")),
        ("@MAKE@", _MAKE.replace("@ARGS@", v.make_args) if v.make_args
         else _recompiler_block(rec) if rec else ""),
        ("@UPSTREAM_BUILD@", _LTO_BUILD if v.lto else _PGO_BUILD.replace(
            "@PGO_RUN@", _PGO_STRICT_RUN if v.upstream in PGO_STRICT else _UPSTREAM_BUILD)
         if v.profile_arches
         else _UPSTREAM_BUILD),
        ("@CYCLONE_CHECK@", _CYCLONE_CHECK if v.cyclone else ""),
        ("@RECOMPILER_CHECK@",
         _RECOMPILER_CHECK.replace("@SYMBOL@", rec.symbol) if rec else ""),
        ("@PATCH_CHECK@",
         _PATCH_CHECK.replace("@MARKER@", PATCH_MARKERS[v.upstream])
         if lume_patches(v) and v.upstream in PATCH_MARKERS else ""),
        ("@INFO_SED@", "".join(f'\t\t-e \'s/^{k} *=.*/{k} = "{val}"/\' \\\n' for k, val in info)),
        ("@INFO_CHECK@", "".join(
            f'\tgrep -q \'^{k} = "{val}"$\' "$_out" \\\n'
            f'\t\t|| {{ error "no {k} line in $_info"; return 1; }}\n' for k, val in info)),
    ):
        out = out.replace(key, value)
    return out


def generate(v: Variant) -> str:
    src = upstream_path(v.upstream)
    text = src.read_text()
    old = _assignment(text, "pkgname")
    if old != v.upstream:
        raise CoresLumeError(f"{src}: pkgname is {old!r}, not {v.upstream}")
    for m in re.finditer(r'\b_cflags="([^"]*)"', text):
        extra = set(m.group(1).split()) - UPSTREAM_CFLAGS_COVERED
        if extra:
            raise CoresLumeError(f"{src}: _cflags has {sorted(extra)} that FLAGS does not cover")
    new = v.package
    wrapper = _wrapper(v, text)

    text = _sub1(r"^pkgname=\S+$", f"pkgname={new}", text, "pkgname")
    text = _sub1(r'^pkgdesc="(.*)"$', rf'pkgdesc="\1 ({v.label} build)"', text, "pkgdesc")
    # a suspended variant is not built at all (arch=""): the full
    # console build compiles every local aport of the architecture, not only the listed ones
    arch = variant_arch(v, text)
    if arch is not None and (arch or v.package in SUSPENDED):
        text = _sub1(r'^arch="[^"]*"$', f'arch="{arch}"', text, "arch")
    # libretro-core-info for the info file, binutils for readelf (both only to build)
    if re.search(r'^makedepends="', text, re.M):
        text = _sub1(r'^makedepends="([^"]*)"$',
                     r'makedepends="\1 libretro-core-info binutils"', text, "makedepends")
    else:
        text = _sub1(r'^(license="[^"]*")$',
                     r'\1\nmakedepends="libretro-core-info binutils"', text, "license")
    # a shared file besides the core: this build replaces the upstream one and its siblings
    if re.search(r'^replaces="', text, re.M):
        others = [v.upstream] + [x.package for x in VARIANTS
                                 if x.upstream == v.upstream and x.package != new]
        text = _sub1(r'^replaces="[^"]*"$', f'replaces="{" ".join(others)}"', text, "replaces")
    text = _sub1(r"^build\(\) \{$", "_upstream_build() {", text, "build()")
    text = _sub1(r"^package\(\) \{$", "_upstream_package() {", text, "package()")
    # the checksums are named after the source files, which carry the package name
    text, n = re.subn(rf"^([0-9a-f]{{128}})  {re.escape(old)}-", rf"\g<1>  {new}-", text,
                      flags=re.M)
    if n == 0:
        raise CoresLumeError(f"{src}: no checksum line named {old}-*")
    marker = '\nsha512sums="'
    if text.count(marker) != 1:
        raise CoresLumeError(f"{src}: expected one sha512sums block")
    if v.profile_arches:
        # the profiles are local sources, pinned by their checksum like the tarball
        names = [pgo_profile_name(v.upstream, a) for a in v.profile_arches]
        text = _sub1(r'^source="([^"]*)"$',
                     lambda m: 'source="' + m.group(1).rstrip("\n\t ") + "".join(
                         f"\n\t{n}" for n in names) + '\n\t"', text, "source")
        sums = "".join(f"{hashlib.sha512((PGO_DIR / n).read_bytes()).hexdigest()}  {n}\n"
                       for n in names)
        text = text.replace(marker, marker + "@PGO_SUMS@", 1)
        text = re.sub(r'(sha512sums="@PGO_SUMS@)(.*?)(^")', lambda m: 'sha512sums="'
                      + m.group(2) + sums + m.group(3), text, count=1, flags=re.S | re.M)
    patches = lume_patches(v)
    if patches:
        # local sources pinned by their checksum, applied by abuild's default prepare()
        text = _sub1(r'^source="([^"]*)"$',
                     lambda m: 'source="' + m.group(1).rstrip("\n\t ") + "".join(
                         f"\n\t{n}" for n in patches) + '\n\t"', text, "source")
        sums = "".join(
            f"{hashlib.sha512((LUME_PATCH_DIR / v.upstream / n).read_bytes()).hexdigest()}  {n}\n"
            for n in patches)
        text, n = re.subn(r'(^sha512sums=")(.*?)(^")',
                          lambda m: m.group(1) + m.group(2) + sums + m.group(3), text,
                          count=1, flags=re.S | re.M)
        if n != 1:
            raise CoresLumeError(f"{src}: no sha512sums block closed on its own line")
    head, tail = text.split(marker)
    text = head.rstrip("\n") + "\n" + wrapper + marker + tail

    header = (
        f"# GENERATED by `lume cores-lume` (lume_tool.cores_lume) from {src.relative_to(REPO_ROOT)}.\n"
        "# Do not edit: change the upstream aport or the generator and generate again.\n"
        "# Lume Retro OS build of the core with the CPU flags of the console, next to the build\n"
        "# of the upstream (game-experience-tuning 11, P-114). Not in the catalog until 11.5.\n"
        + ("# LTO variant (lume-gpu 5.2): the same build with link-time optimisation, consoles\n"
           "# only, out of the image, measured against the _lume build without LTO.\n"
           if v.lto and v.package not in ADOPTED else "")
        + ("# LTO variant adopted (it won its A/B): the same build with link-time optimisation,\n"
           "# in the image, on every architecture of the upstream (the vm's x86_64 gets the LTO\n"
           "# flag without CPU flags).\n"
           if v.lto and v.package in ADOPTED else "")
        + ("# PGO variant (lume-gpu 5.8): the same build guided by the profile of training runs\n"
           "# on the console (aports/_pgo, pinned below), only for the architectures that have\n"
           "# one, measured against the _lume build without it.\n"
           if v.pgo else "")
        + ("# Guided by the PGO profile of training runs on the consoles (aports/_pgo, pinned\n"
           "# below; PGO_IN_LUME), on the architectures that have one.\n"
           if v.profile_arches and not v.pgo else "")
        + ("# PGO training variant (lume-gpu 5.8): the same build with the profile counters, a\n"
           "# test package run on the console to write the profile of the -pgo-lume build.\n"
           if v.pgo_gen else "")
        + (f"# Carries the patches only the Lume builds have, from aports/_lume_patches/{v.upstream}\n"
           "# (LUME_PATCH_DIR), pinned below.\n" if lume_patches(v) else "")
        + "# The comments below are the ones of the upstream aport, which describes its own build.\n"
        "\n"
    )
    return header + text


def target_path(v: Variant) -> Path:
    return APORTS / v.package / "APKBUILD"


def local_sources(v: Variant) -> list[str]:
    """The source= entries of the upstream aport that are files of its folder (patches)."""
    text = upstream_path(v.upstream).read_text()
    m = re.search(r'^source="([^"]*)"$', text, re.M)
    if m is None:
        return []
    names = [s for s in m.group(1).split() if "://" not in s]
    if names and upstream_path(v.upstream).name != "APKBUILD":
        raise CoresLumeError(f"{v.upstream}: an upstream copy cannot have local sources {names}")
    return names


def _copies(v: Variant) -> list[tuple[Path, Path]]:
    src = upstream_path(v.upstream).parent
    dst = target_path(v).parent
    out = [(src / name, dst / name) for name in local_sources(v)]
    out += [(PGO_DIR / n, dst / n)
            for n in (pgo_profile_name(v.upstream, a) for a in v.profile_arches)]
    out += [(LUME_PATCH_DIR / v.upstream / n, dst / n) for n in lume_patches(v)]
    return out


def write_all() -> list[Path]:
    out = []
    for v in VARIANTS:
        path = target_path(v)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(generate(v))
        out.append(path)
        for src, dst in _copies(v):
            dst.write_bytes(src.read_bytes())
            out.append(dst)
    return out


def stale() -> list[Path]:
    """The generated files that are missing or differ from what the generator writes."""
    old = [target_path(v) for v in VARIANTS
           if not target_path(v).is_file() or target_path(v).read_text() != generate(v)]
    old += [dst for v in VARIANTS for src, dst in _copies(v)
            if not dst.is_file() or dst.read_bytes() != src.read_bytes()]
    return old


def main(check: bool = False) -> int:
    if check:
        old = stale()
        for p in old:
            print(f"stale: {p.relative_to(REPO_ROOT)}")
        return 1 if old else 0
    for p in write_all():
        print(p.relative_to(REPO_ROOT))
    return 0


if __name__ == "__main__":
    sys.exit(main(check="--check" in sys.argv[1:]))
