"""saturn-emulator 1.1 (D1, D2, D11): the Yaba Sanshiro aport of the R36S.

What the package promises and a build alone does not show: pinned sources, no download inside
CMake, the recompiler and the threads switched on, zstd in libchdr, RetroAchievements out.
"""

import hashlib
import re
import subprocess
import tarfile

from lume_tool import cores_lume as cl
from lume_tool.packages import aport_arches, local_aports
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import get_target

APORT = REPO_ROOT / "aports/yabasanshiro-standalone"
APKBUILD = (APORT / "APKBUILD").read_text()
COMMIT = "381d4ad9e7118c928231513413318fe18fae138b"
OFFLINE, NO_RA, PORT, MEASURE, DISC, FETCH, SLOTS, LEVEL, PAL, DSP, ATLAS, SMOOTH, READS, SAVES, PLAYER = PATCHES = [
    "0001-build-offline-with-system-libraries.patch",
    "0002-leave-retroachievements-out.patch",
    "0003-musl-mesa-and-help.patch",
    "0004-measuring-switches.patch",
    "0005-disc-errors.patch",
    "0006-framebuffer-fetch-of-mesa.patch",
    "0007-lume-state-slots.patch",
    "0008-lume-output-level.patch",
    "0009-european-discs-at-50-hz.patch",
    "0010-lume-dsp-program-decoded-once.patch",
    "0011-lume-textures-from-common-memory.patch",
    "0012-lume-smooth-picture.patch",
    "0013-lume-work-ram-read-without-a-call.patch",
    "0014-lume-saves-never-over-another-save.patch",
    "0015-lume-pad-of-the-player.patch",
]

PROFILE = "yabasanshiro-standalone-aarch64.tar.xz"
MOVED = "a.c:9:1: warning: source locations for function 'Fine' have changed, the profile data may be out of date [-Wcoverage-mismatch]"
LOST = ("a.c:9:1: warning: the control flow of function 'Changed' does not match its profile data (counter 'arcs') [-Wcoverage-mismatch]",
        "a.c:9:1: warning: number of counters in profile data for function 'Changed' does not match its profile data (counter 'arcs', expected 10 and have 9) [-Wcoverage-mismatch]")


def _patch(name):
    return (APORT / name).read_bytes().decode()


def _lines(name, sign):
    """The lines a patch adds (+) or removes (-), without the file headers."""
    return [x[1:].rstrip("\r") for x in _patch(name).split("\n")
            if x.startswith(sign) and not x.startswith(sign * 3)]


def _run(call, tmp_path, carch="aarch64", says="", check=True):
    """Source the APKBUILD as abuild does, with cmake and install printing their arguments."""
    script = ('CARCH="$2"; SAYS="$4"; CFLAGS="-Os"; CXXFLAGS="-Os"; LDFLAGS="-Wl,--as-needed"\n'
              'srcdir="$1/src"; pkgdir="$1/pkg"\n'
              'cmake() { printf "%s\\n" "CFLAGS=$CFLAGS" "CXXFLAGS=$CXXFLAGS" "$@" "$SAYS"; }\n'
              'error() { echo "ERROR: $*"; }\n'
              'install() { printf "%s\\n" "$*"; }\n'
              f'. "$3"\n{call}\n')
    return subprocess.run(["sh", "-c", script, "sh", str(tmp_path), carch, str(APORT / "APKBUILD"), says],
                          capture_output=True, text=True, check=check).stdout.splitlines()


def _profile(tmp_path):
    folder = tmp_path / "src/pgo-profile-aarch64"
    folder.mkdir(parents=True)
    (folder / "a.gcda").write_bytes(b"x")


def test_only_the_r36s_builds_it():
    assert aport_arches(APORT / "APKBUILD") == ["aarch64"]
    assert "yabasanshiro-standalone" in local_aports(get_target("r36s"))
    for t in ("ga36", "vm"):
        assert "yabasanshiro-standalone" not in local_aports(get_target(t))


def test_sources_are_pinned_by_their_checksum():
    assert f"_commit={COMMIT}\n" in APKBUILD
    sums = {n: h for h, n in re.findall(r"^([0-9a-f]{128})  (\S+)$", APKBUILD, re.M)}
    assert sorted(sums) == sorted(
        [f"yabasanshiro-pirry-{COMMIT}.tar.gz", "libchdr-0.3.0.tar.gz", PROFILE, *PATCHES])
    for name in [PROFILE, *PATCHES]:
        assert hashlib.sha512((APORT / name).read_bytes()).hexdigest() == sums[name], name
    assert sorted(p.name for p in APORT.iterdir()) == sorted(["APKBUILD", PROFILE, *PATCHES])


def test_the_patches_are_applied_in_order():
    source = re.search(r'^source="([^"]*)"$', APKBUILD, re.M).group(1).split()
    assert [s for s in source if s.endswith(".patch")] == PATCHES


def test_nothing_is_downloaded_by_cmake():
    removed = "\n".join(_lines(OFFLINE, "-"))
    for name in ("external_libchdr.cmake", "external_zlib.cmake", "external_libpng.cmake",
                 "https://github.com/nlohmann/json.git"):
        assert name in removed, name
    for name in PATCHES:
        assert not [x for x in _lines(name, "+") if "GIT_REPOSITORY" in x or "URL " in x]


def test_libchdr_decodes_zstd():
    # the fork upstream downloads has no zstd; 0.3.0 has cdzs next to cdfl, cdlz and cdzl
    assert "_chdrver=0.3.0\n" in APKBUILD
    added = "\n".join(_lines(OFFLINE, "+"))
    assert "add_subdirectory(${CMAKE_SOURCE_DIR}/libchdr " in added
    assert "set(LIBCHDR_LIBRARIES chdr-static)" in added


def test_no_desktop_opengl_is_searched_for():
    # the Mesa of the image has no libGL, and without OpenGL "found" the renderer is left out
    added = "\n".join(_lines(OFFLINE, "+"))
    assert re.search(r"if \(USE_EGL\)\n.*\n\t\tset\(OPENGL_FOUND TRUE\)", added)


def test_retroachievements_is_out():
    removed = _lines(NO_RA, "-")
    assert "    RetroAchievements.cpp" in removed
    assert len([x for x in removed if "rcheevos/src/" in x]) >= 23
    # nothing defines the guard of the code that stays in the tree
    everything = APKBUILD + "".join(_patch(p) for p in PATCHES)
    assert not re.search(r"(-D|define\s+)HAVE_RETROACHIEVEMENTS", everything)
    assert _lines(NO_RA, "+").count("#ifdef HAVE_RETROACHIEVEMENTS") > 10


def test_help_and_the_libraries_of_mesa():
    assert any('"--help"' in x for x in _lines(PORT, "+"))
    removed = "\n".join(_lines(PORT, "-"))
    assert "#include <execinfo.h>" in removed
    assert 'setenv("SDL_VIDEO_EGL_DRIVER", "libEGL.so"' in removed


def test_the_extensions_are_compared_by_their_whole_name():
    # Mesa has GL_ARM_shader_framebuffer_fetch_depth_stencil: a substring search takes it for
    # the shorter ARM name and the shaders do not compile
    assert any("strstr((const char*)ext" in x for x in _lines(FETCH, "-"))
    added = "\n".join(_lines(FETCH, "+"))
    for vendor in ("ARM", "EXT"):
        assert f'HasGlExtension(ext, "GL_{vendor}_shader_framebuffer_fetch")' in added


def test_the_measuring_switches_are_off_by_default():
    added = "\n".join(_lines(MEASURE, "+"))
    assert 'getenv("LUME_SATURN_STATS") != NULL' in added
    # the threads and the recompiler only go away on request
    assert '(v != NULL && strcmp(v, "0") == 0) ? 0 : 1' in added
    assert 'strcmp(core, "interpreter") == 0) yinit.sh2coretype = 0;' in added
    # the line that the reader of the proofs takes
    assert "LUME-SATURN-STATS fps=%d std=%d vdp1=%d skip=%d under=%u" in added


def test_a_failed_read_is_never_the_hunk_before_it():
    added = "\n".join(_lines(DISC, "+"))
    assert "pChdInfo->current_hunk_id = -1;" in added
    assert "if (!ReadHunkCHD(hunkid)) return 0;" in added
    # and the errors of the emulator reach the log of the system
    assert 'fprintf(stderr, "yabasanshiro: %s\\n", string);' in added


def test_the_build_turns_the_recompiler_and_the_threads_on(tmp_path):
    _profile(tmp_path)
    out = _run("build", tmp_path)
    for flags in (x for x in out if x.startswith(("CFLAGS=", "CXXFLAGS="))):
        assert "-mcpu=cortex-a35" in flags and "-fno-strict-aliasing" in flags
        # no fused sums: which ones would follow the profile
        assert "-ffp-contract=off" in flags and cl.PGO_FLAGS in flags
        assert f"-fprofile-use={tmp_path}/src/pgo-profile-aarch64 -fprofile-prefix-path={tmp_path}/src/yabasanshiro-pirry-{COMMIT} " in flags
    for option in ("-DYAB_WANT_DYNAREC_DEVMIYAX=ON", "-DUSE_EGL=ON", "-DYAB_PORTS=retro_arena",
                   "-DYAB_WANT_VULKAN=OFF", f"-DGIT_SHA1={COMMIT}", "-DCMAKE_BUILD_TYPE=Release"):
        assert option in out, option


def test_the_build_stops_without_the_profile_or_with_an_old_one(tmp_path):
    (tmp_path / "src").mkdir()
    build = "build && echo BUILT"
    assert _run(build, tmp_path, check=False) == [f"ERROR: no profile in {tmp_path}/src/pgo-profile-aarch64"]
    (tmp_path / "src").rmdir()
    _profile(tmp_path)
    assert _run(build, tmp_path, says=MOVED)[-1] == "BUILT"
    for lost in LOST:
        out = _run(build, tmp_path, says=lost, check=False)
        assert out[-1].startswith("ERROR: the profile is older") and "'Changed'" in out[-2]
        # the training build changes this one itself
        assert _run(build, tmp_path, says=lost.replace("Changed", "void GlCleanShutdown()"))[-1] == "BUILT"


def test_the_profile_is_the_packed_one():
    assert cl.PGO_BY_HAND["yabasanshiro-standalone"] == ("aarch64",)
    assert (APORT / PROFILE).read_bytes() == (cl.PGO_DIR / PROFILE).read_bytes()
    with tarfile.open(APORT / PROFILE) as tar:
        names = tar.getnames()
    assert names and all(n.startswith("pgo-profile-aarch64/") and n.endswith(".gcda") for n in names)
    for part in ("sh2", "vdp1", "vdp2", "scsp"):
        assert [n for n in names if part in n.lower()], part


def test_the_package_holds_the_program_and_the_licenses(tmp_path):
    out = "\n".join(_run("package", tmp_path))
    assert "/pkg/usr/bin/yabasanshiro" in out   # where saturn-bench looks for it
    for name in ("LICENSE", "THIRD-PARTY-NOTICES.md", "LICENSE.libchdr"):
        assert name in out
    assert 'license="GPL-2.0-or-later AND BSD-3-Clause"' in APKBUILD


def test_the_state_slots_of_the_system():
    # D7: what lume-run reads (lume/lume-run/src/slots.rs) and the keys of runners.d/saturn.toml
    added = "\n".join(_lines(SLOTS, "+"))
    for text in ('getenv("LUME_STATE_INFO")', 'getenv("LUME_STATE_SLOT")', "state=%s/%s_{slot}.yss",
                 "picture=%s/%s_{slot}.png", "slots=%d", "SDLK_F2", "SDLK_F4"):
        assert text in added, text
    # the old state stays until the new one is whole
    assert "YabSaveState(part.c_str())" in added and "rename(part.c_str(), last_state_filename)" in added


def test_the_output_level_keeps_the_balance_and_never_clips(tmp_path):
    # the function of the patch, compiled alone: quiet sound 4 times up, loud sound under full scale
    added = "\n".join(_lines(LEVEL, "+"))
    func = added[added.index("#define LUME_OUTPUT_GAIN"):added.index("   lume_output_level(&out_l")]
    main = r"""
    int main(void) {
        s16 l = 400, r = -200;
        int i;
        lume_output_level(&l, &r); printf("%d %d ", l, r);
        l = -32768; r = 16384;
        lume_output_level(&l, &r); printf("%d %d ", l, r);
        for (i = 0; i < 44100; i++) { l = 100; r = 100; lume_output_level(&l, &r); }
        printf("%d", l);
        return 0;
    }
    """
    (tmp_path / "t.c").write_text("#include <stdio.h>\ntypedef short s16; typedef int s32;\n" + func + main)
    subprocess.run(["cc", "-o", tmp_path / "t", tmp_path / "t.c"], check=True)
    out = [int(v) for v in subprocess.run([tmp_path / "t"], capture_output=True, text=True, check=True).stdout.split()]
    assert out[:2] == [1600, -800]
    assert -30001 <= out[2] <= -29998 and 14998 <= out[3] <= 15001   # both sides by the same gain
    assert 390 <= out[4] <= 400   # back a second later


def test_a_european_disc_runs_at_50_hz():
    # the region is known only after YabauseInit; "force 50hz" keeps its place before it
    added = "\n".join(_lines(PAL, "+"))
    assert "if (res == 0 && SmpcInternalVars->regionid > 6)\n    YabauseSetVideoFormat(VIDEOFORMATTYPE_PAL);" in added
    assert _patch(PAL).index(" res = YabauseInit(&yinit);") < _patch(PAL).index("+  if (res == 0 && Smpc")
    # a state made at 60 Hz does not bring the 60 Hz back
    assert "if (pal && !yabsys.IsPal)" in added and "yabsys.MaxLineCount = 313;" in added


def test_the_dsp_program_is_decoded_only_when_it_changes():
    added, removed = "\n".join(_lines(DSP, "+")), "\n".join(_lines(DSP, "-"))
    assert "dsp_decode(&s_ops[c++], dsp->mpro[i]);" in added
    assert "dsp_run_op(dsp, &r, &s_ops[k], ram16, mdec_ct, ring_mask, rbp12);" in added
    assert "dsp_step(dsp, &r, dsp->mpro[s_np_idx[k]]" in removed
    # the sum of the last step goes to the next sample, whose program is not known yet
    assert "(i == c - 1) ? DOP_SHIFTER : s_ops[i + 1].flags;" in added


def test_the_atlas_is_common_memory_sent_to_a_texture_the_gpu_does_not_read():
    added, removed = "\n".join(_lines(ATLAS, "+")), "\n".join(_lines(ATLAS, "-"))
    assert "#define NUM_TEXTURE_BUFFER 3" in added
    assert "tm->memory + (size_t)y0 * tm->width" in added
    assert "glMapBufferRange" in removed and "glMapBufferRange" not in added


def test_the_picture_is_smoothed_only_on_the_way_to_the_screen():
    added = "\n".join(_lines(SMOOTH, "+"))
    assert "_Ygl->aamode == AA_BILNEAR_FILTER && targetFbo == _Ygl->default_fbo" in added
    assert 'yinit.video_filter_type = pre.getInt("filter", 3);' in added


def test_the_work_ram_is_read_without_a_call_and_the_rest_goes_back_to_it():
    added = "\n".join(_lines(READS, "+"))
    code = {n: int(v, 16) for n, v in re.findall(r"^#define (\w+)\s+(0x[0-9A-F]{8})u", added, re.M)}
    # ldr x10, [x19, #104 / #112 / #120]: the three functions the recompiled code calls
    for n, name in enumerate(("CALL_BYTE", "CALL_WORD", "CALL_LONG")):
        assert code[name] == 0xF9400000 | (104 + 8 * n) // 8 << 10 | 19 << 5 | 10, name
    assert code["BLR_X10"] == 0xD63F0000 | 10 << 5
    # a read of w0 = [x27 + w0] in one, two and four bytes
    for n, name in enumerate(("LDRB", "LDRH", "LDR")):
        assert code[name] == n << 30 | 0x38604800 | 27 << 5, name
    # every read that is replaced can be put back
    for size, call in (("LDR", "CALL_LONG"), ("LDRH", "CALL_WORD"), ("LDRB", "CALL_BYTE")):
        assert re.search(rf"at\[0\] == {size} .*\n?.*\n?.*put\(at(?: - 1)?, {call}, BLR_X10\)", added), size
    assert 'getenv("LUME_FASTMEM")' in added
    assert added.count("FastmemWram(0x") == 2 and added.count("      FastmemWramFree(") == 2


def test_a_save_is_never_written_over_another_one():
    # what the code does is proved in tests/saturn/saves_proof.py; here, that both writers use it
    added, removed = _lines(SAVES, "+"), _lines(SAVES, "-")
    assert "         tableaddr = addr + (chain[next++] * blocksize * 2) + 9;" in added
    assert len([x for x in added if "GetFreeBlocks(addr, blocksize, savesize, size, block)" in x]) == 2
    assert len([x for x in added if x.strip() == "savesize = (datasize + 0x1D) / (blocksize - 6) + 1;"]) == 2
    # the old save went before the check of the room
    assert len([x for x in removed if "DeleteSave(addr, block, blocksize);" in x]) == 2
    assert len([x for x in added if "DeleteSave(addr, block, blocksize);" in x]) == 2


def test_the_buttons_of_the_3d_pad_move_its_triggers(tmp_path):
    # the code of the patch, compiled alone over a copy of the tables it changes; the whole emulator
    # is proved by tests/saturn/pad_proof.py
    added = "\n".join(_lines(PLAYER, "+"))
    code = added[added.index("static void LumeRTriggerPressed"):added.index("PerAnalog_struct * Lume3DPadAdd(PortData_struct * port)\n{")]
    code += added[added.index("PerAnalog_struct * Lume3DPadAdd(PortData_struct * port)\n{"):].split("\n}\n")[0] + "\n}\n"
    (tmp_path / "t.c").write_text(r"""
    #include <stdio.h>
    typedef unsigned char u8; typedef unsigned int u32; typedef int s32;
    typedef struct { u8 perid; u8 padbits[2]; } PerPad_struct;
    typedef struct { u8 perid; u8 analogbits[9]; } PerAnalog_struct;
    typedef struct { int size; u8 data[16]; } PortData_struct;
    typedef struct { u8 name; void (*Press)(void *); void (*Release)(void *);
                     void (*SetAxisValue)(void *, u32); void (*MoveAxis)(void *, s32, s32); } PerBaseConfig_struct;
    typedef struct { u32 key; PerBaseConfig_struct * base; void * controller; } PerConfig_struct;
    #define PERCB(f) ((void (*)(void *)) f)
    #define PERPAD_RIGHT_TRIGGER 4
    #define PERPAD_LEFT_TRIGGER 5
    static void PerPadRTriggerPressed(PerPad_struct * p) { p->padbits[1] &= 0x7F; }
    static void PerPadRTriggerReleased(PerPad_struct * p) { p->padbits[1] |= 0x80; }
    static void PerPadLTriggerPressed(PerPad_struct * p) { p->padbits[1] &= 0xF7; }
    static void PerPadLTriggerReleased(PerPad_struct * p) { p->padbits[1] |= 8; }
    static PerBaseConfig_struct table[] = { { 3 }, { 4, PERCB(PerPadRTriggerPressed), PERCB(PerPadRTriggerReleased) },
                                            { 5, PERCB(PerPadLTriggerPressed), PERCB(PerPadLTriggerReleased) } };
    static PerAnalog_struct pad = { 0x16, { 0xFF, 0xFF, 0x7F, 0x7F, 0x7F, 0x7F } }, other;
    static PerConfig_struct keys[4] = { { 0, &table[0], &pad }, { 1, &table[1], &pad }, { 2, &table[2], &pad }, { 3, &table[2], &other } };
    static PerConfig_struct * perkeyconfig = keys;
    static u32 perkeyconfigsize = 4;
    static int full;
    static PerAnalog_struct * Per3DPadAdd(PortData_struct * port) { return full ? NULL : &pad; }
    """ + code + r"""
    static void show(void) { printf("%02X %d %d %d %d|", pad.analogbits[1], pad.analogbits[2], pad.analogbits[3], pad.analogbits[4], pad.analogbits[5]); }
    int main(void) {
        PerAnalog_struct * p = Lume3DPadAdd(NULL);
        show();
        keys[1].base->Press(p); show();
        keys[2].base->Press(p); show();
        keys[1].base->Release(p); show();
        keys[2].base->Release(p); show();
        full = 1;
        printf("%d %d", keys[0].base == &table[0] && keys[3].base == &table[2], Lume3DPadAdd(NULL) == NULL);
        return 0;
    }
    """)
    subprocess.run(["cc", "-o", tmp_path / "t", tmp_path / "t.c"], check=True)
    out = subprocess.run([tmp_path / "t"], capture_output=True, text=True, check=True).stdout.split("|")
    # bits (0 is pressed), x, y, R, L: the same bytes as the core of the GA36
    assert out == ["FF 127 127 0 0", "7F 127 127 255 0", "77 127 127 255 255", "F7 127 127 0 255", "FF 127 127 0 0",
                   "1 1"]


def test_the_pad_and_the_buttons_come_from_the_environment():
    added, removed = _lines(PLAYER, "+"), _lines(PLAYER, "-")
    assert '  const char * type = getenv("LUME_PAD_TYPE");' in added
    assert '  if( file != NULL && fs::exists(file) ) return file;' in added
    # both players, and the functions of the recorded profile only change what they call
    assert len([x for x in added if "padbits = Lume3DPadAdd(&PORTDATA" in x]) == 2
    # (getPlayerJsonFromInputConfig lost its profile with a single call more: the package did not build)
    assert [x.strip() for x in removed] == [
        "padbits = Per3DPadAdd(&PORTDATA1);", "padbits = Per3DPadAdd(&PORTDATA2);",
        "getPlayerJsonFromInputConfig(0, mKeyboardInputConfig, joystics );",
        "getPlayerJsonFromInputConfig(i, it->second , joystics );",
        "getPlayerJsonFromInputConfig(i, mKeyboardInputConfig, joystics );",
        "std::string path = getConfigPath();"]
