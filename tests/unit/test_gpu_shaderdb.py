"""lume-gpu 4.1: shader-db on the PC (container assembly, statistics parsing, record)."""
from __future__ import annotations

import json

import pytest

from lume_tool import gpu_shaderdb as sd
from lume_tool.bench_formats import parse_patch_record
from lume_tool.glibc_base import MesaSource

H1 = "a" * 64
H2 = "b" * 64
H3 = "c" * 64
MESA = MesaSource("26.1.6", "mesa-26.1.6.tar.xz", "0" * 128,
                  (("23575.patch", "1" * 128),
                   ("lume-gpu-0001-panvk-display-device-for-khr-display.patch", "2" * 128)))

# what shader-db's run prints: "<file> - <message>", the message from pan_stats_util_debug
# (Mesa's src/util/shader_stats.xml, Bifrost) or from lima's gpir/ppir_print_shader_db
BIFROST = ("12 instrs, 8 tuples, 3 clauses, 1.375000 cycles, 0.416667 arith, 0.000000 t, "
           "0.000000 ldst, 0.375000 v, 2 preloads, 384 threads, 128 code size, 0 loops, "
           "0:0 spills:fills, 0 spill cost, 12 registers used, 4 uniforms used")
RUN_PANFROST = f"""\
/corpus/{H1}.shader_test - MESA_SHADER_POSITION shader: {BIFROST}
/corpus/{H1}.shader_test - MESA_SHADER_VERTEX shader: {BIFROST.replace('1.375000', '0.5')}
/corpus/{H1}.shader_test - MESA_SHADER_FRAGMENT shader: {BIFROST.replace('12 instrs', '7 instrs')}
/corpus/{H2}.shader_test - MESA_SHADER_FRAGMENT shader: {BIFROST}
/corpus/{H2}.shader_test - MESA_SHADER_FRAGMENT shader: {BIFROST.replace('12 instrs', '99 instrs')}
Thread 0 took 0.12 seconds and compiled 2 shaders (0 failed) with 1 threads
"""
RUN_LIMA = f"""\
/corpus/{H1}.shader_test - MESA_SHADER_VERTEX shader: 21 inst, 0 loops, 0:0 spills:fills

/corpus/{H1}.shader_test - MESA_SHADER_FRAGMENT shader: 9 inst, 1 loops, 2:3 spills:fills

"""


def _record(console="r36s", text=RUN_PANFROST, corpus=(H1, H2, H3)):
    gpu = sd.GPUS[console]
    return sd.build_record(sd.parse_run_output(text), gpu, MESA, "k" * 16, list(corpus))


def test_g31_and_mali400_shim_settings():
    r36s, ga36 = sd.GPUS["r36s"], sd.GPUS["ga36"]
    assert (r36s.driver, dict(r36s.env)) == ("panfrost", {"PAN_GPU_ID": "7093"})
    # gpu_id = PAN_GPU_ID << 16: arch_major 7, arch_minor 0, product_major 3 = the G31
    gpu_id = int(dict(r36s.env)["PAN_GPU_ID"], 16) << 16
    assert (gpu_id >> 28 & 0xF, gpu_id >> 24 & 0xF, gpu_id >> 16 & 0xF) == (7, 0, 3)
    assert (ga36.driver, ga36.env) == ("lima", ())


def test_parse_stats_bifrost_and_lima():
    s = sd.parse_stats(BIFROST)
    assert s["instrs"] == 12 and s["cycles"] == 1.375 and s["threads"] == 384
    assert s["code_size"] == 128 and s["spill_cost"] == 0 and s["registers_used"] == 12
    assert (s["spills"], s["fills"]) == (0, 0)
    assert sd.parse_stats("9 inst, 1 loops, 2:3 spills:fills") == {
        "inst": 9, "loops": 1, "spills": 2, "fills": 3}


@pytest.mark.parametrize("bad", ["", "12", "x instrs", "1:2 spills", "1 a, 2 a"])
def test_parse_stats_refuses_garbage(bad):
    with pytest.raises(sd.ShaderDbError):
        sd.parse_stats(bad)


def test_run_output_to_record_panfrost():
    rec = _record()
    assert rec["console"] == "r36s" and rec["driver"] == "panfrost" and rec["gpu"] == "Mali-G31"
    assert [(s["hash"], s["stage"]) for s in rec["shaders"]] == [
        (H1, "vertex"), (H1, "fragment"), (H1, "position"), (H2, "fragment")]
    # a stage compiled twice keeps its first statistics
    assert rec["shaders"][3]["stats"]["instrs"] == 12
    assert rec["failed"] == [H3]
    assert rec["mesa"] == {"version": "26.1.6", "build_key": "k" * 16, "patches": [
        "23575.patch", "lume-gpu-0001-panvk-display-device-for-khr-display.patch"]}


def test_run_output_to_record_lima():
    rec = _record("ga36", RUN_LIMA, (H1,))
    assert [s["stats"] for s in rec["shaders"]] == [
        {"inst": 21, "loops": 0, "spills": 0, "fills": 0},
        {"inst": 9, "loops": 1, "spills": 2, "fills": 3}]
    assert rec["failed"] == []


def test_record_refuses_files_outside_the_corpus():
    with pytest.raises(sd.ShaderDbError):
        _record(text="/corpus/some-game.shader_test - MESA_SHADER_FRAGMENT shader: 1 inst\n")
    with pytest.raises(sd.ShaderDbError):
        _record(corpus=(H2,))  # H1 has statistics but is not in the corpus


def test_record_roundtrip_and_validation(tmp_path):
    rec = _record()
    p = tmp_path / "r.json"
    sd.dump_record(p, rec)
    assert sd.load_record(p) == rec
    for mutate in (
        lambda r: r.update(extra=1),
        lambda r: r.update(console="vm"),
        lambda r: r.update(driver="lima"),
        lambda r: r["shaders"][0].update(stage="hull"),
        lambda r: r["shaders"][0]["stats"].update(instrs=-1),
        lambda r: r["shaders"].append(dict(r["shaders"][0])),
        lambda r: r["failed"].append(H1),
        lambda r: r["mesa"].update(patches=["/home/x/a.patch"]),
        lambda r: r["shaders"][0].update(name="x"),
    ):
        bad = json.loads(json.dumps(rec))
        mutate(bad)
        with pytest.raises(sd.ShaderDbError):
            sd.parse_record(bad)


def test_summarize_fills_the_patch_record_block():
    before = _record()
    after = json.loads(json.dumps(before))
    after["shaders"][0]["stats"]["cycles"] = 0.25   # vertex 0.5 -> 0.25: -50%
    after["shaders"][1]["stats"]["cycles"] = 2.75   # fragment 1.375 -> 2.75: +100%
    s = sd.summarize(before, after)
    assert s == {"improved": 1, "worsened": 1, "unchanged": 2, "mean_delta_pct": 12.5}
    after["shaders"][2]["stats"]["threads"] = 768   # more threads is better
    assert sd.summarize(before, after, "threads")["improved"] == 1
    rec = parse_patch_record({
        "schema_version": 1, "id": "lume-gpu-0002", "record_kind": "patch", "console": "r36s",
        "hypothesis": "h", "variants": ["a", "b"], "shaderdb": s, "conformance": None,
        "device": {}, "decision": "refused", "refused_stage": "shader-db", "reason": "worse"})
    assert rec.shaderdb == s
    with pytest.raises(sd.ShaderDbError):
        sd.summarize(before, _record("ga36", RUN_LIMA, (H1,)))
    with pytest.raises(sd.ShaderDbError):
        sd.summarize(before, after, "nothing")


def test_image_tag_follows_containerfile_and_inputs():
    args = sd.image_build_args()
    assert args["SHADERDB_COMMIT"] == sd.SHADERDB_COMMIT
    assert args["FOSSILIZE_COMMIT"] == sd.FOSSILIZE_COMMIT
    text = sd.CONTAINERFILE.read_text()
    tag = sd.image_tag(text, args)
    assert tag.startswith("localhost/lume-shaderdb:") and tag == sd.image_tag(text, dict(args))
    assert sd.image_tag(text + "\n", args) != tag
    assert sd.image_tag(text, {**args, "FOSSILIZE_COMMIT": "0" * 40}) != tag
    argv = sd.image_build_argv(tag, args)
    assert argv[:6] == ["podman", "build", "-t", tag, "--platform", "linux/amd64"]
    assert f"SHADERDB_COMMIT={sd.SHADERDB_COMMIT}" in argv
    assert argv[-3:] == ["-f", str(sd.CONTAINERFILE), str(sd.CONTAINERFILE.parent)]
    # every ARG of the Containerfile gets its value from Python
    import re
    declared = set(re.findall(r"^ARG (\w+)", text, re.M))
    assert declared == set(args)


def test_mesa_build_script_and_options():
    opts = sd.mesa_options()
    for o in ("-Dgallium-drivers=lima,panfrost", "-Dtools=drm-shim", "-Dshader-cache=disabled",
              "-Dvulkan-drivers=panfrost", "-Dmesa-clc=enabled", "--prefix=/opt/mesa"):
        assert o in opts
    script = sd.mesa_build_script(MESA, "k" * 16, 6)
    assert "tar -xJf /src/mesa-26.1.6.tar.xz -C /build\n" in script
    # the aports/mesa series, in order, before meson
    i1 = script.index("patch -p1 -i /patches/23575.patch")
    i2 = script.index("patch -p1 -i /patches/lume-gpu-0001-")
    assert i1 < i2 < script.index("meson setup _build")
    assert "ninja -C _build -j 6\n" in script
    assert "_build/src/panfrost/drm-shim/libpanfrost_noop_drm_shim.so" in script
    assert "_build/src/gallium/drivers/lima/drm-shim/liblima_noop_drm_shim.so" in script
    assert script.rstrip().endswith(f"> /opt/mesa/{sd.MARKER}")


def test_mesa_key_changes_with_the_patch_series():
    k = sd.mesa_key(MESA, "localhost/lume-shaderdb:x")
    other = MesaSource(MESA.version, MESA.tarball, MESA.sha512,
                       MESA.patches + (("lume-gpu-0002-x.patch", "3" * 128),))
    assert k != sd.mesa_key(other, "localhost/lume-shaderdb:x")
    assert k != sd.mesa_key(MESA, "localhost/lume-shaderdb:y")
    assert k == sd.mesa_key(MESA, "localhost/lume-shaderdb:x")


def test_run_script_preloads_the_console_shim():
    s = sd.run_script(sd.GPUS["r36s"], "/corpus", 4)
    assert "LD_PRELOAD=/opt/mesa/lib/libpanfrost_noop_drm_shim.so PAN_GPU_ID=7093 ./run -j 4 " \
           "/corpus > /out/run.txt 2> /out/run.err || rc=$?" in s
    assert "export MESA_SHADER_CACHE_DISABLE=true" in s
    s = sd.run_script(sd.GPUS["ga36"], "/corpus", 4)
    assert "LD_PRELOAD=/opt/mesa/lib/liblima_noop_drm_shim.so ./run" in s
    assert "PAN_GPU_ID" not in s


def test_vulkan_probe_only_on_panfrost():
    s = sd.vulkan_probe_script(sd.GPUS["r36s"])
    assert "PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1" in s and "vulkaninfo" in s
    with pytest.raises(sd.ShaderDbError):
        sd.vulkan_probe_script(sd.GPUS["ga36"])


def test_container_argv_mounts_mesa_at_its_prefix(tmp_path):
    from lume_tool.container import Container

    argv = Container(image="localhost/lume-shaderdb:x", platform="linux/amd64",
                     volumes={tmp_path / "mesa": sd.MESA_PREFIX, tmp_path / "out": "/out"}).argv(
        sd.run_script(sd.GPUS["r36s"], "/corpus", 2))
    assert f"{tmp_path / 'mesa'}:/opt/mesa:z" in argv
    assert argv[-4:-1] == ["localhost/lume-shaderdb:x", "sh", "-euc"]


def test_corpus_dir_and_hashes(tmp_path):
    gles = tmp_path / "store" / "gles"
    gles.mkdir(parents=True)
    (gles / f"{H2}.shader_test").write_text("x")
    (gles / f"{H1}.shader_test").write_text("x")
    (gles / "notes.txt").write_text("x")
    assert sd.corpus_dir(tmp_path / "store") == gles
    assert sd.corpus_dir(gles) == gles
    assert sd.corpus_hashes(gles) == [H1, H2]


def test_cli_diff_and_parser(tmp_path, capsys):
    from lume_tool import cli

    before = _record()
    after = json.loads(json.dumps(before))
    after["shaders"][0]["stats"]["cycles"] = 0.25
    sd.dump_record(tmp_path / "a.json", before)
    sd.dump_record(tmp_path / "b.json", after)
    assert cli.main(["gpu", "shaderdb-diff", str(tmp_path / "a.json"),
                     str(tmp_path / "b.json")]) == 0
    assert json.loads(capsys.readouterr().out)["improved"] == 1
    args = cli._parser().parse_args(["gpu", "shaderdb", str(tmp_path), "--console", "ga36",
                                     "--mesa-sample"])
    assert (args.gpu_command, args.console, args.mesa_sample) == ("shaderdb", "ga36", True)


def test_cli_vulkan_probe_refuses_ga36_before_building(capsys):
    from lume_tool import cli

    assert cli.main(["gpu", "shaderdb", "--console", "ga36", "--vulkan-probe"]) == 1
    assert "no Vulkan" in capsys.readouterr().err


# --- lume-gpu 4.11: Vulkan pipelines replayed by Fossilize on PanVK --------------------------

def test_container_has_the_fossilize_database_tools():
    text = sd.CONTAINERFILE.read_text()
    for tool in ("fossilize-replay", "fossilize-convert-db", "fossilize-list"):
        assert f" {tool}" in text.split("RUN git clone \"$FOSSILIZE_URL\"", 1)[1], tool
    # the same commit as the console package
    from lume_tool.paths import REPO_ROOT

    assert f"_commit={sd.FOSSILIZE_COMMIT}" in (REPO_ROOT / "aports/fossilize/APKBUILD").read_text()


def test_vulkan_replay_script_replays_each_database_on_panvk():
    s = sd.vulkan_replay_script(sd.GPUS["r36s"], [H1, H2], 4)
    assert "LD_PRELOAD=/opt/mesa/lib/libpanfrost_noop_drm_shim.so PAN_GPU_ID=7093" in s
    assert "panfrost_icd" in s and "MESA_SHADER_CACHE_DISABLE=true" in s
    for h in (H1, H2):
        assert (f"PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1 fossilize-replay --num-threads 4 "
                f"--enable-pipeline-stats /out/{h}.csv /corpus/{h}.foz > /out/{h}.log 2>&1") in s
        assert f"> /out/{h}.status" in s
    with pytest.raises(sd.ShaderDbError):
        sd.vulkan_replay_script(sd.GPUS["ga36"], [H1], 1)
    with pytest.raises(sd.ShaderDbError):
        sd.vulkan_replay_script(sd.GPUS["r36s"], ["../x"], 1)


def test_replay_csv_and_databases(tmp_path):
    csv = ("Database,Pipeline type,Pipeline hash,PSO wall duration (ns),PSO duration (ns),"
           "Stage duration (ns),Executable name,Subgroup size,Instructions\n"
           f"/corpus/{H1}.foz,GRAPHICS,00000000000000bb,10,9,5,vertex,8,12\n"
           f"/corpus/{H1}.foz,GRAPHICS,00000000000000bb,10,9,4,fragment,8,7\n"
           f"/corpus/{H1}.foz,COMPUTE,00000000000000cc,3,3,3,compute,8,20\n")
    assert sd.parse_replay_csv(csv) == {"pipelines": 2, "executables": 3}
    assert sd.parse_replay_csv("") == {"pipelines": 0, "executables": 0}
    with pytest.raises(sd.ShaderDbError):
        sd.parse_replay_csv("a,b\n1,2\n")
    v = tmp_path / "store" / "vulkan"
    v.mkdir(parents=True)
    for name in (f"{H2}.foz", f"{H1}.foz", f"{H1}.spv", "capture.0011.1.foz"):
        (v / name).write_bytes(b"x")
    assert sd.vulkan_databases(tmp_path / "store") == [H1, H2]
    assert sd.vulkan_databases(v) == [H1, H2]


def test_cli_vulkan_replay_refuses_before_building(tmp_path, capsys):
    from lume_tool import cli

    assert cli.main(["gpu", "shaderdb", str(tmp_path), "--console", "ga36",
                     "--vulkan-replay"]) == 1
    assert "no Vulkan" in capsys.readouterr().err
    assert cli.main(["gpu", "shaderdb", str(tmp_path), "--console", "r36s",
                     "--vulkan-replay"]) == 1
    assert "no corpus Fossilize database" in capsys.readouterr().err
