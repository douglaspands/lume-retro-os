"""Running rootless containers (podman) for the build stages."""

from __future__ import annotations

import subprocess
import threading
from dataclasses import dataclass, field
from pathlib import Path

from lume_tool.heat import BUILD_LABEL
from lume_tool.jobs import CONTAINER_PRIORITY, PRIORITY_PREFIX
from lume_tool.paths import REPO_ROOT
from lume_tool.targets import Target

ALPINE_VERSION = "3.25"
CROSS_IMAGE = "localhost/lume-cross"


def builder_image(target: Target) -> str:
    """The tag carries the Alpine version: ensure_builder() only builds a missing image, so
    without it a builder of the previous release would keep being used after a bump."""
    return f"localhost/lume-builder:{ALPINE_VERSION}-{target.alpine_arch}"


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    print("+ " + " ".join(cmd), flush=True)
    kw.setdefault("check", True)
    from lume_tool import parallel

    if parallel.current() is not None:  # one of two pipelines: prefixed, cancellable
        return parallel.run_process(cmd, **kw)
    return subprocess.run(cmd, **kw)


def image_exists(name: str) -> bool:
    return subprocess.run(
        ["podman", "image", "exists", name], check=False
    ).returncode == 0


_BUILDER_LOCK = threading.Lock()  # both arch pipelines use the x86_64 builder too


def ensure_builder(target: Target) -> str:
    """Build (if missing) the Alpine builder image for the target architecture."""
    name = builder_image(target)
    with _BUILDER_LOCK:
        if not image_exists(name):
            run([
                "podman", "build", "-t", name, "--platform", target.oci_platform,
                "--build-arg", f"ALPINE_VERSION={ALPINE_VERSION}",
                "-f", str(REPO_ROOT / "containers/builder.Containerfile"),
                str(REPO_ROOT / "containers"),
            ])
    return name


_CROSS_LOCK = threading.Lock()  # both arch pipelines ask for the one cross image


def ensure_cross() -> str:
    with _CROSS_LOCK:
        if not image_exists(CROSS_IMAGE):
            run([
                # fixed --platform: with qemu-user in binfmt, the base image tag may point
                # to an ARM variant pulled by another build
                "podman", "build", "-t", CROSS_IMAGE, "--platform", "linux/amd64",
                "-f", str(REPO_ROOT / "containers/cross.Containerfile"),
                str(REPO_ROOT / "containers"),
            ])
    return CROSS_IMAGE


@dataclass
class Container:
    """A `podman run --rm` with volumes. Root in the container = host user (rootless)."""

    image: str
    platform: str | None = None
    volumes: dict[Path, str] = field(default_factory=dict)
    env: dict[str, str] = field(default_factory=dict)
    workdir: str = "/"
    extra: list[str] = field(default_factory=list)

    def argv(self, script: str) -> list[str]:
        cmd = [*PRIORITY_PREFIX, "podman", "run", "--rm", "--network=host",
               "--label", BUILD_LABEL, *CONTAINER_PRIORITY]
        if self.platform:
            cmd += ["--platform", self.platform]
        for host, guest in self.volumes.items():
            # :z (shared SELinux label): the cache and the repository are used by several
            # containers at once; :Z would lock the others out.
            cmd += ["-v", f"{host}:{guest}:z"]
        for k, v in self.env.items():
            cmd += ["-e", f"{k}={v}"]
        cmd += ["-w", self.workdir, *self.extra, self.image, "sh", "-euc", script]
        return cmd

    def sh(self, script: str, **kw) -> subprocess.CompletedProcess:
        return run(self.argv(script), **kw)
