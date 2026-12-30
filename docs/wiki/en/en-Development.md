# Development

This part is for people who want to build the image, change the system or test on the consoles. The full documentation (in Portuguese) is in the repository: `README.md`, `docs/BUILD.md`, `docs/LAUNCHER.md`, `docs/LOGS.md`, `docs/LUME-LINK.md`, `docs/SERVICOS.md` and the changes in `openspec/`.

> **Made by AI, with human supervision.** Lume Retro OS was created by artificial intelligence (Claude, by Anthropic) under the supervision of the developer Douglas Panhota. The code, the patches, the tests and this documentation were written by Claude; every change was asked for, decided, reviewed and proved on the consoles by the developer, with a plan in `openspec/` for each one.

## Build the image

Requirements: Linux with `podman` (rootless), [`uv`](https://docs.astral.sh/uv/), `qemu-user` registered in binfmt for armv7 and aarch64, and about 17 GB free for the cache (`.cache/`). Everything compiles in containers.

```sh
uv sync                                   # creates the .venv with the lume command
uv run lume doctor                        # checks the PC and says how to fix what is missing
uv run lume build console                 # the single card of the GA36 and the R36S
uv run lume flash console /dev/sdX        # writes the whole card (asks for confirmation)
```

- **First time:** each console boots through its maker's bootloader, which is not in the repository. Copy the start of each original card and point `LUME_GA36_FACTORY` and `LUME_R36S_FACTORY` at the copies (details in `README.md`).
- **All at once:** `uv run lume release --flash /dev/sdX --roms var/roms_default` checks the PC, builds and writes, with the free sample games.
- **Partial builds (fragments):** `uv run lume build lume-core` rebuilds only that package (and what depends on it) and archives a build without an image, ready for `lume push`. `uv run lume build --console r36s kernel` redoes only one console's kernel.
- **One package:** `uv run lume pkg r36s retroarch` rebuilds a package of `aports/` for a layer (`ga36`, `r36s`, `vm`).
- **Send to the console over the cable:** `uv run lume push` (see [Update over the PC cable](en-Update-over-the-PC-cable)); `lume push --hot lume-core` swaps a fragment in RAM, without a reboot.
- **The x86 VM:** `uv run lume build vm`, `uv run lume vm` (window; `--ssh` for the `lume dev` commands) and `uv run lume test-vm` (acceptance test).
- **Experiments:** `--experiment` archives a build without moving `latest`; `--variant NAME` builds an experiment kernel.
- The build uses half the cores at low priority and skips the stages whose inputs did not change; `--clean` forces them all and `--jobs N` changes the parallelism.

## What the image contains

One card, two hardware layers: each console boots its own system, and both use the same games partition `ROMS` (exFAT, readable on any PC).

| Part | What it is |
|---|---|
| Base | **stable Alpine Linux** (the root is read-only, in squashfs) |
| Kernel | Linux from the `linux-lts` line of stable Alpine, built by the project, with numbered patches per console |
| Graphics | the project's Mesa: `lima` on the GA36 (Allwinner A33), `panfrost` and Vulkan (PanVK) on the R36S (Rockchip RK3326) |
| SDL | SDL3, with `sdl2-compat` for SDL2 programs |
| Emulators | RetroArch with libretro cores: **one emulator per system**, chosen to run well on both consoles (the arcade boards keep alternatives, and the Nintendo 64 has two); PPSSPP for the PSP; LÖVE |
| Ports | the PortMaster glibc base, isolated from the system |
| Bootloaders | each console's factory ones, at the start of the card |

### The `lume-*` services and packages

| Package | What it does |
|---|---|
| `lume-launcher` | the launcher: the interface (`lume-ui`, in Rust and SDL3), the game lists and the supervisor that opens each game (`lume-run`) and draws the Fn menu (`lume-menu`); and `lume-ctl`, which shows the state of the services, follows the events and sends requests, only when called |
| `lume-launcher-data` | translations, themes and the theme template |
| `lume-games` | the game catalog: systems, runners, lists and the launcher index service (`lume-index`) |
| `lume-core` | the core scripts and settings: logs, session, frontend service |
| `lume-input` | the console's controls: one virtual gamepad, Fn and the shortcuts, volume |
| `lume-audio` | sound: mixer, headphone jack, audio test |
| `lume-power` | power and memory: profiles, suspend, ZRAM swap, backlight |
| `lume-powerctl` | CPU and GPU clocks by the load and bottleneck of the game |
| `lume-saves` | save and settings persistence, and the card maintenance requests (`lume-card`) |
| `lume-usb` | the OTG port: files (MTP), USB network, playing with another console (`lume-link`) |
| `lume-net` | Wi-Fi and Bluetooth (`lume-netd`, `lume-btd`) and SSH over Wi-Fi |
| `lume-retroarch-cfg` | RetroArch settings: per console, factory, and gamepad autoconfig |
| `lume-bootsel` | the boot logo with the bar and the device tree (DTB) choice in the initramfs |
| `lume-initramfs-static` | the card tools of the initramfs (partitions, exFAT, check, expansion) |
| `lume-logd` | collection of the diagnostic logs |
| `lume-diag` | self-test, hardware information and the hardware summary |
| `lume-glibc` | runs a PortMaster glibc port in its own isolated space |
| `lume-cardid` | the card's fingerprint (to know whether it moved to another console) |
| `lume-devmem` | reads or writes one hardware register (diagnostics) |

## Every `lume` command

Run with `uv run lume <command>` (or `.venv/bin/lume`). Each has `--help`.

### Build

| Command | What it does |
|---|---|
| `lume doctor` | checks what a build needs (podman, binfmt, uv, disk, factory boot areas, git) and how to fix it |
| `lume build console\|vm` | builds the image; `--all` builds the vm, tests it and then the console; `--lang`, `--clean`, `--jobs`, `--experiment` |
| `lume build <fragments>` | rebuilds only those packages and the ones that depend on them, for `lume push` (`--console` limits it to one console) |
| `lume build kernel --console <c>` | only one console's kernel, modules and DTBs; `--variant NAME` for an experiment kernel |
| `lume release` | `doctor`, `build console` and, with `--flash`, writes the card; `--roms` copies a games folder |
| `lume pkg <layer> <names>` | builds packages of `aports/` for `ga36`, `r36s` or `vm`; `--checksum` only updates the sha512 sums |
| `lume cores-lume` | generates the APKBUILDs of the `_lume` cores (built with the CPU flags) from the upstream ones |
| `lume build-glibc --arch armhf\|arm64` | builds the glibc base of the PortMaster ports |
| `lume dtb-import` | converts factory RK3326 device trees for the project's kernel |
| `lume gpu corpus\|conformance\|shaderdb\|shaderdb-diff\|precompile` | graphics driver work: the shader corpus, conformance (dEQP, VK-CTS), compiler statistics, precompilation |

### Install and update

| Command | What it does |
|---|---|
| `lume flash console\|vm <disk>` | writes the image to the card; `--full` (default) with `ROMS`, `--update` only the system, keeping the games; `--build`, `--eject` |
| `lume push` | updates the console over the cable; `--build`, `--dry-run`, `--hot <fragment>`, `--console`, `--own-only`, `--ga36-boot`, `--no-wait` |
| `lume eject <disk>` | flushes, unmounts and powers off the card safely |
| `lume vm` | runs the vm image in QEMU/KVM; `--headless`, `--gamepad`, `--share`, `--roms`, `--ssh` |
| `lume discs chd` | converts disc images (ISO, CSO, CUE/BIN, GDI) to CHD with zstd, checking each one |
| `lume profile-check` | lists the functions that lost their recorded profile (PGO) in a build, from a package or from `--log FILE` |

### Console tools over the cable (`lume dev`)

All take `--host` (the console's address; `127.0.0.1:PORT` for the vm) and most take `--console ga36|r36s|vm` (refuse when the console on the cable is the other one).

| Command | What it does |
|---|---|
| `lume dev wait` | waits until the console answers over the cable |
| `lume dev sh <command>` | runs a command on the console as root |
| `lume dev ctl <args>` | runs the console's `lume-ctl`: `status` (the state of each service, or "not running"), `watch` (changes and events, live), `list` and `<service> <request>` (for example `power reload`); details in `docs/SERVICOS.md` |
| `lume dev shot [file]` | saves a PNG of the screen; `--compare`/`--update` compare with the reference |
| `lume dev keys <sequence>` | presses buttons, for example `a,down*3,fn+start` |
| `lume dev log` | prints the log of the current boot |
| `lume dev check` | runs the console's self-test |
| `lume dev replay record\|stop\|play` | records and plays a RetroArch replay |
| `lume dev record` / `lume dev play` | records the buttons pressed on the console and plays them back, measuring the delay |
| `lume dev run <script>` | runs a test script (`tests/device/scripts/`) |
| `lume dev roms push <folder>` | copies the missing test games to the card, checking SHA256 |
| `lume dev watch <fragment>` | on every saved file: fragment build and `push --hot` |

### Tests and measurements

| Command | What it does |
|---|---|
| `lume test-vm` | automated acceptance test of the vm (`--keep` keeps the disk) |
| `lume power report` | summarizes the card's energy metrics by scenario and system (no game names) |
| `lume bench run\|report\|dynarec\|threads\|import` | the performance tests on the consoles and the reports in `docs/benchmark/` |
| `uv run pytest` | the PC tests (`tests/unit` and others) |

### Playing with another console

| Command | What it does |
|---|---|
| `lume link-proxy --center <console>` | relays a match between consoles on the PC's cables; `--port`, `--delay`, `--loss`, `--cut-after` simulate faults |
| `uv run python tests/device/link_match.py` | opens and checks a match on both consoles through the PC |

### Cleanup

| Command | What it does |
|---|---|
| `lume clean` | lists (and with `--yes` removes) build leftovers: old images, old kernel trees, `cache/tmp` scratch |

## The console's services and the automated tests

### `lume-ctl`: see and poke the services

`lume-ctl` (package `lume-launcher`) shows the state of the console's services, follows the events and sends requests. **Nothing starts it and nothing of it keeps running:** each call reads the files in `/run/lume` and ends. It runs as root (over SSH, or from the PC with `lume dev ctl`). The output is in English and never carries a game name or the content of a request.

| On the console | What it does |
|---|---|
| `lume-ctl status [<service>...]` | one block per service: its state, or `not running` (stopped), or `unavailable` (there is a state, but of a version this build does not read) |
| `lume-ctl watch [<service>...]` | the blocks and then every change and every new `events.log` event, live; Ctrl-C ends it |
| `lume-ctl list` | the services and the requests each one accepts |
| `lume-ctl <service>` | one service's block and its requests |
| `lume-ctl <service> <request...>` | sends the request (for example `power reload`) and says where to see the result |

- **Services:** `power`, `sleep`, `link`, `bt`, `net`, `card`, `clock`, `audio` and `progress`.
- **Exit codes:** `0` done; `1` refused or service busy; `2` a request the service does not accept (nothing is sent); `3` service not running.
- **On the PC:** `uv run lume dev ctl status`, `uv run lume dev ctl --console r36s watch power`, `uv run lume dev ctl power reload`. It is the same program, with its output and exit code.

### The service contract

Each service lives in `/run/lume/<service>/` and has two channels: the **`state`**, a file of `key value` lines with the version on the first line (`version 1`), replaced whole, written only by the service; and the **`cmd`**, a FIFO where any client writes one request per line without waiting for an answer (the result shows up in the `state` or in the `events.log`). Readers check the version and treat one they do not know as an unavailable service; a `state` left by a service that died (its `pid` no longer exists) counts as "not running". The channels, who writes and who reads each one, the formats and the versions are in the inventory of `docs/SERVICOS.md` (section 19 has the contract and section 21 `lume-ctl`).

### Tests of playing with another console

- **On the PC, no device:** `cargo test --manifest-path lume/Cargo.toml -p lume-link --test e2e` (about 15 s; runs on every merge). Two simulated consoles on loopback, each with the real `lume-link` and `lume-run` and a fake launcher, RetroArch, menu and power service: invitation, the automatic GBA match, the GB cable, single-cartridge with and without the BIOS, performance mode, a dropped link and a different version.
- **On the consoles, nobody at the controls:** `tests/device/link_suite.py`, with both consoles on the PC's cables (the match goes through `lume link-proxy`). One match per system that has a link mode in the catalog; before each one both go back to the home screen, and saves and settings are put back at the end.

  ```sh
  uv run python tests/device/link_suite.py list --config <suite.toml>
  uv run python tests/device/link_suite.py run --config <suite.toml> [--only <system>]... [--report <file>]
  uv run python tests/device/link_suite.py record --config <suite.toml> --system <system> --console r36s|ga36
  ```

  `list` shows the systems with a link mode and whether the configuration has each one. `run` plays the matches and prints the table of checks (the game opens, connection, data both ways, desync, performance mode on both, speed, the link cut with each game going on alone at normal speed), with no game names, and keeps it in `cache/tmp/link-suite/`; it exits 1 if any system fails. `record` records, with a person at the console, the buttons up to the link room of the games that only use the cable there (GBA, GB/GBC and N64).
- **The configuration lives outside git** (in `cache/` or `var/`), because it names the games to use: a TOML with the center, the match time and, per system and console, a piece of the game's file name. None of it enters the repository. Format and checks: `docs/LUME-LINK.md`.

## Video drivers: the minimum for a new console

To take Lume to another console, its video driver needs at least the mechanisms the GA36 and the R36S already have. The page [Video drivers](en-Video-drivers) has each one, with what was measured, how to check it on a new driver, the step by step and what did not work.

## The `tools/` folder

| Folder | What it is |
|---|---|
| `tools/link-proxy` | the match relay through the PC (`lume link-proxy`), a project of its own |
| `tools/gba-link-harness` | PC test bench of the GBA link cable |
| `tools/n64-link-harness` | PC test bench of the N64 multiplayer |
| `tools/core-ab-harness` | compares two builds of a core side by side |
| `tools/wiki-shots` | renders the pictures of this manual from the screen prototype |

## How the project works

- Every change is an OpenSpec change (`openspec/changes/`), with proposal, design, specs and tasks, and proofs on the consoles written down in `docs/BRINGUP-*.md`.
- Upstream (kernel, U-Boot, aports, RetroArch) stays pristine and pinned; changes are numbered patches.
- Always the stable release: the base, the kernel, Mesa, SDL and RetroArch follow stable Alpine.
- Open items that need a change of their own are in `docs/PENDENCIAS.md`.
