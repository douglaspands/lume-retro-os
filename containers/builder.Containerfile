# Alpine builder (stages 2, 3 and 4): abuild, rootfs with apk --root, SYSTEM and image.
# Built for each target architecture (--platform linux/amd64|arm64|arm/v7), so the apk
# post-install scripts really run.
ARG ALPINE_VERSION=3.25
FROM docker.io/library/alpine:${ALPINE_VERSION}

# syslinux only exists on x86 Alpine and is only used by the vm image (the consoles use U-Boot)
RUN apk add --no-cache \
        alpine-sdk abuild ccache sudo \
        mtools dosfstools sfdisk \
        squashfs-tools zstd \
        jq bash coreutils findutils tar xz cpio \
        busybox-static exfatprogs \
    && if [ "$(apk --print-arch)" = x86_64 ]; then apk add --no-cache syslinux; fi \
    && adduser -D -G abuild builder \
    && echo 'builder ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/builder

ENV PACKAGER="lume <lume@localhost>" \
    CCACHE_DIR=/cache/ccache \
    SRCDEST=/cache/distfiles
WORKDIR /work
