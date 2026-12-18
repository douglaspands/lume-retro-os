# R36S: o sistema de fábrica (ArkOS) como referência

Lido em 2026-12-15 (change `overclock-and-factory-settings`, tarefa 1.1) do backup do cartão de
fábrica do R36S (`sd_r36s_20261102.img.zst`, guardado pelo usuário em `backup/r36s/`; o sha256 do
`.zst` confere com o `.sha256`). O cartão físico dá erro de leitura no leitor (setores com
`Medium Error`), por isso a leitura foi feita no backup: descomprimido em `cache/tmp/` e montado
por loop só para leitura (`udisksctl loop-setup -r`). Nada foi gravado no cartão nem na imagem.

Nada aqui foi medido no aparelho: é o que os arquivos declaram. O sistema é o ArkOS (kernel 4.4
da Rockchip, EmulationStation, driver fechado `libmali`). O Lume não usa nada disso. Só as
configurações entram como candidatas ao A/B no Lume (tarefas 3.x).

## 1. Clocks (device tree de fábrica)

Origem: `BOOT/rk3326-r35s-linux.dtb`, o que o `boot.ini` carrega (`load mmc 1:1 ... rk3326-r35s-linux.dtb`),
decompilado com o `dtc` do nosso kernel.

| Bloco | Pontos | Tensão | Observação |
|---|---|---|---|
| CPU (`cpu0-opp-table`) | 1008, 1200, 1248, 1296 MHz | 1,175 / 1,30 / 1,35 / 1,35 V | teto de 1296 MHz, o mesmo do Lume; `rockchip,max-volt` 1,35 V |
| GPU (`gpu-opp-table`) | 400, 480, **520 MHz** | 1,05 / 1,125 / **1,15 V** | o 520 MHz a 1,15 V (`opp-microvolt-L0`) é o ponto que o Lume não tinha (tarefa 2.2) |
| RAM (`dmc`) | 528, 666, 786 MHz | 0,975 / 1,05 / 1,10 V | **`status = "disabled"`**: a RAM fica no clock do bootloader, como no Lume |

## 2. Governors e prioridade dos processos

Origem: `root/usr/local/bin/perfmax`, `perfnorm` e `root/etc/emulationstation/es_systems.cfg`.

- Todo jogo abre com `sudo perfmax %GOVERNOR% %ROM%; nice -n -19 <runner> ...; sudo perfnorm`.
  O emulador roda com **`nice -n -19`**, a prioridade mais alta para um processo comum.
- `perfmax` escreve o mesmo governor (o do sistema no EmulationStation) na GPU, na CPU e na RAM.
  Com `ondemand`, ele usa `simple_ondemand` na GPU, `ondemand` na CPU (com `up_threshold` 85 e
  `sampling_down_factor` 150) e `dmc_ondemand` na RAM. Com `powersave`, ele fixa a GPU em
  400 MHz, a CPU em 1008 MHz e a RAM em 528 MHz.
- `perfnorm` volta ao fim do jogo: `interactive` na CPU e `dmc_ondemand` na GPU e na RAM.

## 3. PSP (PPSSPP)

Origem: `root/usr/local/bin/ppsspp.sh`, `root/opt/ppsspp/` e `EASYROMS/psp/ppsspp/PSP/SYSTEM/`.

- Padrão: o **PPSSPP standalone 1.17.1** (`/opt/ppsspp/PPSSPPSDL`, texto `v1.17.1-74-g39fdba4f6`
  no binário), aberto com `--fullscreen`. Alternativas: `standalone-2021` (`/opt/ppsspp-2021`) e
  o core `ppsspp_libretro`.
- O `ppsspp.sh` copia o `ppsspp.ini.sdl` por cima do `ppsspp.ini` antes de abrir o jogo e copia de
  volta ao sair. **O ini que vale é o `ppsspp.ini.sdl`** (igual ao `ppsspp.ini` no cartão).
- Ini geral, chaves de desempenho:

| Chave | Valor | | Chave | Valor |
|---|---|---|---|---|
| `GraphicsBackend` | `0 (OPENGL)` | | `ForceMaxEmulatedFPS` | **30** |
| `CPUCore` | 1 (JIT) | | `SkipGPUReadbackMode` | 0 |
| `CPUSpeed` | **333** | | `SkipBufferEffects` | False |
| `NumWorkerThreads` | 8 | | `FrameSkip` | 1 |
| `SeparateIOThread` | True | | `FrameSkipType` | 0 |
| `IOTimingMethod` | 0 | | `AutoFrameSkip` | True |
| `FastMemoryAccess` | True | | `InternalResolution` | 1 |
| `RenderingMode` | 1 | | `TextureFiltering` | 1 |
| `HardwareTransform` | True | | `TexScalingLevel` | 1 |
| `SoftwareSkinning` | True | | `BloomHack` | **3** |
| `VertexDecCache` | True | | `VSyncInterval` | True |
| `TextureBackoffCache` | True | | `SplineBezierQuality` | 0 |
| `AudioBackend` | 1 | | `ExtraAudioBuffering` | True |

  A nota anterior desta change dizia `SkipGPUReadbackMode = 1`: o valor do ini que vale é 0, e só
  2 arquivos por jogo usam 1.
- **15 arquivos por jogo** (`<código>_ppsspp.ini`; a proposta contava 19). Além do mapeamento de
  botões (igual nos 15), o que eles mudam em relação ao ini geral, por chave (o número é a
  quantidade de arquivos):

| Chave | Valor por jogo (arquivos) | Geral |
|---|---|---|
| `TexScalingType` | 0 (14), 1 (1) | 3 |
| `AutoFrameSkip` | False (13) | True |
| `BloomHack` | 0 (10) | 3 |
| `FrameSkipType` | 1 (9) | 0 |
| `SplineBezierQuality` | 1 (8) | 0 |
| `TextureFiltering` | 3 (7), 2 (3) | 1 |
| `FrameSkip` | 3 (5), 0 (3), 4 (3), 5 (1) | 1 |
| `VSyncInterval` | False (5) | True |
| `RenderDuplicateFrames` | False (5) | True |
| `CPUSpeed` (CPU do PSP emulada, MHz) | 666 (4), 88 (3), 1000 (1) | 333 |
| `InternalResolution` | 2 (4), 0 (1) | 1 |
| `SkipBufferEffects` | True (4) | False |
| `DisableRangeCulling` | True (3) | False |
| `SkipGPUReadbackMode` | 1 (2) | 0 |
| `NumWorkerThreads` | 8 (2), 6 (2) | 8 |
| `AnisotropyLevel` | 4 (1) | 0 |
| `ForceMaxEmulatedFPS` | 60 (1) | 30 |
| `FrameRate`/`FrameRate2` | 30 (1) | 0 |
| `RenderingMode` | 0 (1) | 1 |
| `TextureBackoffCache` | False (1) | True |
| `UnthrottlingMode` | `SKIP_FLIP` (1) | `CONTINUOUS` |

  O resto são chaves de som, rede, tela de toque, trapaças e estado salvo. Os códigos dos jogos
  não estão neste documento.

## 4. N64

Origem: `root/etc/emulationstation/es_systems.cfg`, `root/usr/local/bin/n64.sh` e
`root/home/ark/.config/retroarch32/retroarch-core-options.cfg`.

- Padrão: o primeiro da lista do `es_systems.cfg` (o `es_settings` não muda), o **`parallel_n64` do
  RetroArch 32 bits**, com as opções:
  - `parallel-n64-gfxplugin = "rice"` (o plugin de vídeo Rice, não o Angrylion nem o GLideN64);
  - `parallel-n64-gfxplugin-accuracy = "low"`;
  - `parallel-n64-screensize = "320x240"`;
  - `parallel-n64-framerate = "original"`;
  - `parallel-n64-cpucore = "dynamic_recompiler"`;
  - `parallel-n64-send_allist_to_hle_rsp = "disabled"`.
- Alternativas: `parallel_n64`, `mupen64plus_next` e `mupen64plus` no RetroArch 64 bits, e o
  mupen64plus standalone (`/opt/mupen64plus`) com os plugins Rice, Glide64mk2 ou GLideN64
  (`n64.sh`).

## 5. RetroArch

Origem: `root/home/ark/.config/retroarch/retroarch.cfg` e `retroarch32/retroarch.cfg` (iguais
nestas chaves).

| Chave | Valor |
|---|---|
| `video_driver` | `gl` |
| `video_threaded` | `true` |
| `video_vsync` | `true` |
| `video_max_swapchain_images` | 3 |
| `video_frame_delay` | 0 |
| `audio_latency` | 128 |
| `run_ahead_enabled` | `false` |

## 6. Candidatas ao A/B no Lume (tarefas 3.x)

- PSP: `ForceMaxEmulatedFPS = 30`, `FrameSkip = 1` automático, `BloomHack = 3`, `CPUSpeed = 333`,
  `VSyncInterval = True`, e o OpenGL contra o Vulkan do Lume; por jogo, as chaves da tabela acima.
- N64: o `parallel_n64` do Lume com o plugin Rice e a precisão baixa, contra o padrão de hoje.
- Prioridade: `nice -n -19` contra o `lume-powerctl` (tarefa 3.6).
- RetroArch: `video_threaded = true` e `audio_latency = 128`, só se o Lume ainda não tiver medido.

## 6b. Pontos de teste de 1416 e 1512 MHz da CPU (overclock-and-factory-settings 7.1)

Lido em 2026-12-17 no ROCKNIX (`ROCKNIX/distribution`, commit `5fb872eca2b9fe9e920842d5744c0f43981f4b10`, licença GPL-2.0+ ou MIT dos device trees), por `ctx upstream get rocknix`. Crédito: projeto ROCKNIX. O kernel do ArkOS (christianhaitian/linux), o outro projeto declarado, não aparece na busca de código do GitHub e não foi lido.

| Ponto | Tensão | Onde | Estado na fonte |
|---|---|---|---|
| 1416 MHz | 1,35 V (`<1350000 1350000 1350000>`), `turbo-mode` | `projects/ROCKNIX/devices/RK3326/linux/dts/rockchip/rk3326.dtsi` | **ligado em todos os aparelhos RK3326** do ROCKNIX; o mesmo arquivo tira os pontos de 600, 816 e 1200 MHz |
| 1512 MHz | 1,35 V, `turbo-mode` | `.../rk3326s-gkd-pixel2.dts` (só nesse aparelho) | **desligado** (`status = "disabled"`), com a nota "post-resume crash repro (fixed by 034); test 1512MHz itself before re-enabling" |

- O mesmo device tree anota que tensões menores que as da tabela de fábrica travavam o aparelho em 1416 e 1512 MHz.
- **Regulador:** no Lume, o `vdd_arm` (DCDC2 do RK817, `board/r36s/dts/rk3326-r36s-v5.dts`) vai de 0,95 a 1,35 V. É o mesmo topo do ROCKNIX e o mesmo `rockchip,max-volt` da fábrica (seção 1). Os dois pontos cabem sem mudar o regulador, e **nenhum passa de 1,35 V**: a tensão é a do topo de fábrica (1296 MHz), só a frequência sobe.
- **Decisão da 7.1:**
  - **1416 MHz entra** na variante de teste, a 1,35 V: há fonte, e ela usa o ponto em todos os RK3326.
  - **1512 MHz entra como teste de risco**, a 1,35 V: há fonte para a tensão, mas a própria fonte o deixa desligado, por travamento. Na 7.4 ele só é testado depois de o 1416 passar no estresse de 30 min, e nunca com suspensão.
- **Prova no R36S (7.4, 2026-12-17):** a 1416 MHz e 1,35 V, com os 4 núcleos em carga, o console **travou em segundos** (tela congelada; religado pelo usuário). Este R36S não sustenta o ponto que o ROCKNIX usa nos RK3326. A diferença pode ser o chip (lote ou revisão) ou a fonte de alimentação da placa. O 1512 MHz não foi testado. O R36S fica sem overclock de CPU.

## 7. Como refazer

- `zstd -d` do backup em `cache/tmp/`, `udisksctl loop-setup -r -f <img>` e
  `udisksctl mount -b <loop>p3 -o ro` (o `EASYROMS` é NTFS e não monta sozinho).
- DTB: `dtc -I dtb -O dts BOOT/rk3326-r35s-linux.dtb`.
- Diferença por jogo do PPSSPP: comparar cada `<código>_ppsspp.ini` com o `ppsspp.ini`, chave por
  chave, dentro da mesma seção.
