# Shader-db on the PC (lume-gpu D3, task 4.1): the tools around the project's Mesa.
#
# This image holds only what does not change with the lume-gpu patch series: the build
# dependencies of Mesa (x86_64, LLVM only for mesa_clc/the precompiled panfrost shaders, as
# in glibc_base stage 1), Mesa's shader-db (`run`) and Fossilize (`fossilize-replay`,
# `fossilize-disasm`, `fossilize-convert-db`, `fossilize-list`), both pinned by commit. Mesa itself (tarball + aports/mesa patches) is
# built by `lume gpu shaderdb` into the cache, so a new patch never rebuilds the image.
#
# Every argument comes from lume_tool/gpu_shaderdb.py (image_build_args); the image tag is a
# hash of this file and those arguments.
ARG BASE_IMAGE=docker.io/library/debian:trixie-slim
FROM ${BASE_IMAGE}

ARG SNAPSHOT_URL
ARG SUITE=trixie
ARG LLVM=19
ARG SHADERDB_URL
ARG SHADERDB_COMMIT
ARG FOSSILIZE_URL
ARG FOSSILIZE_COMMIT

# apt only from the pinned snapshot (same setup as lume_tool.glibc_base.apt_setup)
RUN rm -f /etc/apt/sources.list.d/* \
    && printf 'deb [check-valid-until=no] %s %s main\n' "$SNAPSHOT_URL" "$SUITE" > /etc/apt/sources.list \
    && printf 'Acquire::Check-Valid-Until "false";\nAPT::Install-Recommends "false";\nAPT::Install-Suggests "false";\n' > /etc/apt/apt.conf.d/90lume \
    && printf 'Package: *\nPin: release n=%s\nPin-Priority: 1001\n' "$SUITE" > /etc/apt/preferences.d/90lume \
    && apt-get update \
    && apt-get -y --allow-downgrades dist-upgrade \
    && apt-get -y install \
        build-essential pkgconf meson ninja-build cmake bison flex patch git ca-certificates \
        python3-mako python3-yaml python3-packaging python3-ply xz-utils \
        llvm-${LLVM}-dev libclang-${LLVM}-dev libclang-cpp${LLVM}-dev \
        libclc-${LLVM}-dev libclc-${LLVM} libllvmspirvlib-${LLVM}-dev spirv-tools \
        glslang-tools libdrm-dev libexpat1-dev zlib1g-dev libzstd-dev libudev-dev \
        libdisplay-info-dev \
        libepoxy-dev libgbm-dev \
        libvulkan-dev libvulkan1 vulkan-tools \
    && rm -rf /var/lib/apt/lists/*

# Mesa's shader-db: only `run` is used (the shaders come from the corpus; its own
# shaders/glmark serve as the Mesa sample of the verification)
RUN git clone "$SHADERDB_URL" /opt/shader-db \
    && git -C /opt/shader-db checkout --detach "$SHADERDB_COMMIT" \
    && make -C /opt/shader-db run \
    && rm -rf /opt/shader-db/.git

# Fossilize: replay of captured Vulkan pipelines (.foz) on PanVK through the drm-shim, and the
# database tools (fossilize-convert-db: .foz <-> JSON, to look inside a clean corpus database;
# fossilize-list: its entries), lume-gpu 4.11
RUN git clone "$FOSSILIZE_URL" /tmp/fossilize \
    && git -C /tmp/fossilize checkout --detach "$FOSSILIZE_COMMIT" \
    && git -C /tmp/fossilize submodule update --init --recursive \
    && cmake -S /tmp/fossilize -B /tmp/fossilize/build -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DFOSSILIZE_TESTS=OFF \
    && ninja -C /tmp/fossilize/build fossilize-replay fossilize-disasm fossilize-convert-db \
        fossilize-list \
    && install -d /opt/fossilize/bin \
    && for p in fossilize-replay fossilize-disasm fossilize-convert-db fossilize-list; do \
         f=$(find /tmp/fossilize/build -type f -name "$p" | head -n 1); \
         test -n "$f" && install -m 755 "$f" /opt/fossilize/bin/ || exit 1; \
       done \
    && rm -rf /tmp/fossilize

ENV PATH=/opt/fossilize/bin:$PATH
WORKDIR /opt/shader-db
