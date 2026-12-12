# Threads dos cores pesados e do PPSSPP (lume-gpu 5.14, D16)

Gerado por `lume bench threads --inventory` a partir de `THREAD_OPTIONS`
(`src/lume_tool/bench_threads.py`), lido nos fontes fixados em `aports/` em 2026-12-06.
A carga por núcleo e por thread durante um trecho vem de `lume bench threads` no aparelho;
o que entra ou não por sistema é decidido na 5.15, pelo portão da 5.10.

| Core | Opção | O que vai para outra thread | Valores | Padrão upstream | No Lume | No build | Fonte |
|---|---|---|---|---|---|---|---|
| retroarch | `video_threaded` | video driver on its own thread (frame upload and swap off the core's thread) | true/false | false | true on both consoles (retroarch-ga36.cfg, retroarch-r36s.cfg); false for pcsx_rearmed (retroarch-core.keys) | always | RetroArch 1.22.2 configuration |
| retroarch | `audio_driver` | alsathread: audio delivery on its own thread | alsa/alsathread/... | alsa | alsathread (retroarch-lume.cfg) | always | RetroArch 1.22.2 configuration; game-experience-tuning 7.6 |
| pcsx_rearmed | `pcsx_rearmed_gpu_thread_rendering` | PS1 GPU commands on a second thread | auto/disabled/enabled | auto (on with 2 or more cores) | upstream default | both consoles | frontend/libretro_core_options.h (7b0e8f8) |
| pcsx_rearmed | `pcsx_rearmed_spu_thread` | PS1 sound (SPU) on another thread | disabled/enabled | disabled | upstream default (off) | both consoles (USE_ASYNC_SPU ?= 1 in Makefile.libretro) | frontend/libretro_core_options.h (7b0e8f8) |
| pcsx_rearmed | `pcsx_rearmed_drc_thread` | the dynarec's block compiler on another thread | auto/disabled/enabled | auto | upstream default | both consoles (NDRC_THREAD ?= 1; not with lightrec) | frontend/libretro_core_options.h (7b0e8f8) |
| mupen64plus_next | `mupen64plus-ThreadedRenderer` | GLideN64 renderer on its own thread (more input lag) | True/False | False | True (factory Mupen64Plus-Next.opt) | both consoles (GLideN64) | libretro/libretro_core_options.h (8623e49) |
| mupen64plus_next | `mupen64plus-angrylion-multithread` | software RDP (angrylion) split over worker threads | all threads/1..N | all threads | upstream default | both consoles, only with the angrylion plugin | libretro/libretro_core_options.h (8623e49) |
| mupen64plus_next | `mupen64plus-parallel-rdp-synchronous` | ParaLLEl-RDP: the CPU waits for the GPU at full sync (off = CPU and GPU overlap) | True/False | True | upstream default | only with HAVE_PARALLEL_RDP (Vulkan): not in the console builds | libretro/libretro_core_options.h (8623e49) |
| parallel_n64 | `parallel-n64-angrylion-multithread` | software RDP (angrylion) split over worker threads | off/all threads/1..N | see the source (fork option) | upstream default | both consoles, only with the angrylion plugin | libretro/libretro_core_options.h (cb83dd0) |
| parallel_n64 | `parallel-n64-parallel-rdp-synchronous` | ParaLLEl-RDP: the CPU waits for the GPU at full sync | disabled/enabled | enabled | upstream default | only with ParaLLEl-RDP (Vulkan): candidate on the R36S (4.15) | libretro/libretro_core_options.h (cb83dd0) |
| ppsspp | `[CPU] SeparateSASThread` | PSP sound mixing (SAS) on its own thread | True/False | True with more than one core | upstream default | both consoles | Core/Config.cpp (v1.20.4) |
| ppsspp | `[Graphics] MultiThreading` | render commands recorded and submitted on a render thread | True/False | True | upstream default | both consoles | Core/Config.cpp (v1.20.4) |
| fbneo | (none) | no thread option: the emulation runs on the core's thread | - | - | - | - | libretro core options (77016b4): nothing about threads |
| mame2003_plus | (none) | no thread option: the emulation runs on the core's thread | - | - | - | - | libretro core options (2a60eda): nothing about threads |

Notas:

- O arcade (`fbneo`, `mame2003_plus`, `fbalpha2012`) não tem opção de thread: o que
  sobra para outros núcleos é o vídeo e o som do RetroArch (já ligados); dividir a
  emulação é a P-131 (5.9).
- O `pcsx_rearmed` desliga o `video_threaded` do RetroArch porque já desenha numa thread
  própria (`gpu_thread_rendering`).
- A ParaLLEl-RDP precisa de Vulkan: só conta no R36S, com o PanVK (4.15).
