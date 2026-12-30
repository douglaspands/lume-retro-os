# Video drivers: the minimum for a new console

The video driver is the program that hands the drawings of the games to the GPU. Lume starts from Mesa and adds its own patches, the **`lume-gpu`** series (`aports/mesa/`). This page lists what a new console needs to be **at least** at the level of the GA36 and the R36S, and how to check each item.

- **The two drivers of today:** `lima` on the GA36 (Mali-400, OpenGL ES 2) and `panfrost` on the R36S (Mali-G31, OpenGL ES 3.1). The R36S also has Vulkan, through PanVK.
- **(M)** means measured on the console; **(R)**, only read in the code. Each number holds for the console where it was measured. **On another GPU no gain is promised: it has to be measured.**
- **General** is what any console needs; **this GPU** is what only proved useful on that hardware.
- The full measurements are in `docs/tuning/ga36.md` and `docs/tuning/r36s.md` (in Portuguese).

## The mechanisms

### Speed of the driver

| Mechanism | Why it matters | GA36 (`lima`) | R36S (`panfrost`) | How to check it on a new driver |
|---|---|---|---|---|
| **OpenGL in a second thread** (general). The emulator only writes the drawings down, and another core talks to the driver | Without it one core does everything and the others are idle. Heavy N64: 76 → 98% on the GA36 and 87 → 98% on the R36S (M). On the R36S 98% is the ceiling: the screen shows 59 frames per second and the game asks for 60 | Patch `0005`, on by default only for the N64 (`parallel_n64`) | Patch `0006`, on by default also only for the N64 | The driver has to declare `map_unsynchronized_thread_safe`, and may do so only after its memory mapping is reviewed. It passes with: a `:gl0` thread in the process, `glthread_race` and `glshare_race` with no wrong cell, a race detector with no report in the driver, and the same picture |
| **Kept memory stays mapped** (general). The driver reuses blocks without asking the kernel again | Without it the R36S mapped blocks again 535 times a second on the Saturn. With the fix: Saturn 60 → 78%, N64 67 → 74% (M) | Mesa already does it (R) | Patch `0003`, by default | `tests/device/drm_calls.py`: few calls to map and release blocks once the game is under way |
| **A limit for the kept memory** (general) | Without one the driver can hold RAM the game needs (R) | No limit of its own; about 300 MB of RAM are left with a game open (M) | 32 MB; the Saturn uses 3 to 18 MB (M) | `tests/device/gpu_memory.py` and `driver_soak.py`: the memory stops growing |
| **Finding a block without walking the list** (this GPU; check it on the others) | The search was heavy with many blocks. Heavy N64: 72.4 → 76.0% (M) | Patch `0004`, by default | No patch: that search did not show up as a problem | `driver_ab.py --profile`: no list search among the most expensive functions |

### Screen and pace of the frames

| Mechanism | Why it matters | GA36 | R36S | How to check it on a new driver |
|---|---|---|---|---|
| **Vulkan finds the screen** (general, if there is Vulkan). On many chips the screen and the GPU are separate devices | Without it a full-screen Vulkan program does not open | Does not apply: there is no Vulkan | Patch `0001`, by default | PPSSPP opens with Vulkan |
| **Vulkan keeps the colors of the screen** (general, if there is Vulkan) | Mesa clears gamma and color when it takes the screen, and the game loses what the player chose | Does not apply | Patch `0002`, by default | Change the color in Settings and open a Vulkan game: the choice stays |
| **A late game does not wait for the screen** (general). It belongs to RetroArch, not to the driver | The wait takes more time from a game that is already slow. Heavy scene on the R36S: 75 → 90% (M) | RetroArch patch `0036`, by default | The same | `driver_ab.py` in a scene below 100%; a game at the right speed keeps its pace |
| **In SDL, the CPU waits for the screen, not the GPU** (general, for a game limited by the GPU) | In SDL's default mode the GPU waits for the change of frame before it starts the next one. Saturn: 86 → 100% with `SDL_KMSDRM_ATOMIC=0` (M) | Not measured: the Saturn uses a RetroArch core, without SDL | On only for the Saturn; a heavy port is still to be measured | Measure with and without the variable, in a game limited by the GPU |
| **2D frame written straight to the memory of the GPU** (this GPU) | Saves one copy per frame. Mega Drive: average clock from 970 → 918 MHz (M) | By default since 2026-12-30. Saturn, heavy scene: 82 → 90% of full speed, together with the repeated picture that is not sent again (M) | By default (`LUME_FRAME_DMABUF=1`) | `tuning_ab.py` with a plan like `frame-upload-r36s` |

### What SDL needs from the driver

| Needs | Why it matters | How to check |
|---|---|---|
| A screen through KMS/DRM, with GBM and EGL (general) | The console has no window server: without this not even the launcher opens | The launcher shows up and opens a game |
| The names `libEGL.so.1` and `libGLESv2.so.2` (general) | Some programs ask for the name without a number, which Alpine does not ship; Lume gives the right one in a variable (`SDL_VIDEO_EGL_DRIVER`, `SDL_VIDEO_GL_DRIVER`) | The program opens with no library error |
| The same patches in the glibc base of the ports (general) | The ports use another copy of the driver, which does not get the patches by itself | The same patch list as `aports/mesa`, and a port opened on the console |

### Shaders

| Mechanism | Why it matters | GA36 and R36S | How to check it on a new driver |
|---|---|---|---|
| **Cache kept on the card**, with a copy in RAM during the game (general) | Without it the games compile everything again each time the console is turned on. N64 on the GA36: 50% more drawing work done in the first 10 s; the time to the first frame did not change (M) | By default on both, up to 16 MB | `tests/device/shader_cache_ttff.py`; the second time the game opens, the cache file does not grow |
| **Compiling before playing** | It would avoid pauses in the first session | **Refused on both:** no gain (M). In `panfrost` part of the shaders is only born when the drawing happens | `lume gpu precompile`; it only goes in if the first session gets better |

### Clock and what the kernel reports

| Mechanism | Why it matters | GA36 | R36S | How to check it on a new driver |
|---|---|---|---|---|
| **The clock does not change while the GPU is off** (this GPU; test it on every board) | On the R36S, changing the clock with the GPU asleep made 36 of 36 wake-ups fail, and the kernel went down (M) | Not tested | Kernel patch `0038` | `tests/device/gpu_wake.py`. **Careful: on a kernel with the fault this test crashes the console.** Only with somebody near and no game open |
| **No clock floor for the GPU** (project decision) | On the R36S a floor of 480 MHz hung the GPU twice (M). It reaches the top by itself | No floor | No floor; ceiling of 480 MHz, or 520 with overclock | 30 minutes of a heavy game without a hang |
| **GPU use and memory per program** (general) | The status bar and our measurements depend on it | Kernel patch `0035` | The kernel already reports it | The `drm-engine-*` lines are in the `fdinfo` of the game |
| **Count of the frames delivered** (general) | Measures frames per second in any program | Kernel patch `0036` | The same | `drm-page-flips` goes up during the game |

## Step by step for a new console

1. **Measure with no patch at all**, with the Mesa of the stable Alpine and at least four games (light, heavy, 2D and 3D): speed, time of each thread per frame, memory, clock and temperature.
2. **Record the conformance baseline** before changing the driver. The new console has to be added first to `src/lume_tool/gpu_conformance.py`.

   ```sh
   uv run lume gpu conformance install --board <console>
   uv run lume gpu conformance run --board <console> --label base
   ```

3. **Check every row of the tables** and write down: already there, has to be ported, or does not apply, with the reason.
4. **Port one patch at a time.** First the measured reason, then the patch and the alternating comparison (current, new, new, current). The test driver is mounted over the installed one and goes away at the end.

   ```sh
   uv run python tests/device/driver_ab.py --console <console> --tools <folder> --watch \
     --systems n64:3 --from-frame 1500 --to-frame 2100 --runs A,B,B,A \
     --lib A=image --lib B=<new driver> --env B:mesa_glthread=true --shots <folder>
   ```

   The programs of `--tools` are in `tools/gpu-driver-ab/` and are compiled for the console.
5. **Pass every gate:**
   - a gain larger than the difference between two equal runs, and no other game worse;
   - **the same picture, point by point**, at the same frame. If two runs of the current driver already differ, use another frame or another game;
   - no added delay on the controls (`--delay`);
   - conformance: `uv run lume gpu conformance compare --board <console> base <new>`, with no test that used to pass and now fails;
   - 30 minutes in a row with five games (`tests/device/driver_soak.py`): no hang, no kernel warning, stable memory, the menu and the save states working.
6. **Record it** in `docs/tuning/<console>.md`, the refused items too, and build the glibc base of the ports again with the same series.

> **What is still missing on today's consoles:** on the GA36, patches `0004` and `0005` passed the conformance comparison on 2026-12-30: 17,160 OpenGL ES 2.0 tests, and none got worse. 505 fail the same with and without the patches, and Mesa already knows 504 of them: 458 are about adding or subtracting in the stencil mask while writing only part of its bits, which may affect some PSP game. On the R36S, `0003` and `0006` passed on 2026-12-30: 24,787 OpenGL ES tests of the groups they touch, with no difference. Left out: 2,764 texture tests of GLES 3.0 (filtering, wrap and units), for lack of time, and 64 with huge buffers, which do not fit in the console's memory. Vulkan on the R36S only has the baseline, with one test in every hundred.

## What did not work

So that nobody repeats it without a new reason:

| Idea | Where | Result |
|---|---|---|
| Declaring the second thread safe without changing the driver | `panfrost`, on the PC | 24 reports of the race detector: the mapping has to change with it |
| Replacing a busy texture with another one, without waiting for the GPU | GA36 | No gain: the wait did not show up in the measured games |
| Asking the kernel less often whether a block is free | GA36 | No gain: almost all of the wait is for work the GPU has not finished |
| Keeping the emulator off core 0 | R36S | No gain |
| NEON memory functions in place of those of musl | GA36 | Some much faster on their own; no gain in the games |
| Joining several drawings into one | GA36, PSP | Not done: only 2.6% of the drawings in a row arrive with no change |
| Joining the vertex output of several drawings | GA36, PSP | Not done: it would only pay with some 600 drawings per frame or more (estimate) |
| N64 in Vulkan (parallel-RDP) | R36S | 368 GPU faults and 9.6 frames per second |
| Turning off the image compression of the GPU (AFBC) for the 2D frame | R36S | Worse than the frame written straight to memory |

## Rule for the patches

The `lume-gpu` patches written by AI carry `Generated-by: LLM` and stay **only in Lume**. The authors of Panfrost ask for no AI-written code in that part of Mesa: never send them to the original project.

**Every new driver improvement that goes into Lume gets its row on this page, in the same commit.**

Back to [Development](en-Development).
