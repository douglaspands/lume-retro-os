# GA36: tabela DVFS da CPU e emuladores da imagem completa

Lido em 2026-12-15 (change `overclock-and-factory-settings`, tarefa 1.2) da imagem completa
`r36s_ga36_completo.img`, guardada no backup do usuário (`ga36/`). A imagem foi montada por loop
só para leitura (`udisksctl loop-setup -r`), e o `SYSTEM` (squashfs) dentro dela também. O sha256
da imagem conferiu com o `.sha256` antes e depois da leitura
(`834c1e53dc1a0ef89de63ee306bc2dbb01edb258ffd57fadb7454ef8e18f8c98`).

**Atenção:** essa imagem é o EmuELEC **com as mudanças do projeto EmuELEC do usuário** (o mesmo de `README.md`; os comentários
`# R36:` no `emuelecRunEmu.sh`, o `cpu-ondemand-tune` e a escolha de core). Ela não é o EmuELEC
puro do fabricante. O FEX (`script.bin`) e o kernel 3.4 são os da fábrica.

Nada aqui foi medido no aparelho: é o que os arquivos declaram.

## 1. Tabela DVFS da CPU (FEX)

Origem: `script.bin` no offset `0x1366000` da imagem, seção `[dvfs_table]`, decodificado como em
`gpu.md` (seção 5).

| Ponto | Clock | Tensão |
|---|---|---|
| `LV1` | 1536 MHz | 1,50 V |
| `LV2` | **1344 MHz** | **1,46 V** |
| `LV3` | 1200 MHz | 1,32 V |
| `LV4` | 1008 MHz | 1,20 V |
| `LV5` | 816 MHz | 1,10 V |
| `LV6` | 648 MHz | 1,04 V |
| `LV7`, `LV8` | 0 (sem ponto) | 1,04 V |

Outras chaves da seção: `max_freq = 1200000000`, `extremity_freq = 1344000000`,
`min_freq = 120000000`, `LV_count = 8`.

- O uso normal da fábrica para em 1200 MHz (`max_freq`). O 1344 MHz é o `extremity_freq`, que o
  `cpu_budget_cooling` do kernel 3.4 só libera com a temperatura baixa. Isso confere com
  `cpuinfo_max_freq = 1344000` e com a queda para 1104 MHz acima de cerca de 56 °C
  (`README.md`, "CPU, temperatura e DRAM").
- O 1200 MHz a 1,32 V é o mesmo ponto que o nosso device tree já usa.
- **O ponto de 1344 MHz pede 1,46 V.** A AXP223 aceita isso no DCDC3 (faixa de 600 a 1860 mV no
  `dmesg` de fábrica, passo de 20 mV), mas é mais que o limite de 1,32 V do `reg_dcdc3` no nosso
  `sun8i-a33-ga36-mb-v1.2.dtsi` e mais que o máximo recomendado de 1,40 V da datasheet do A33,
  citado no comentário desse mesmo arquivo. A decisão de usar o ponto fica com a tarefa 2.3.
- `[power_sply]` no boot: `dcdc3_vol = 1200` (CPU), `dcdc2_vol = 1100` (GPU), `dcdc5_vol = 1500`
  (DDR3). `[target] boot_clock = 1008`.
- `[ths_para]`: trips de 75, 90 e 110 °C, os mesmos do `README.md`.

## 2. Emuladores

Origem: `SYSTEM` (squashfs), em `usr/config/emulationstation/es_systems.cfg`,
`usr/bin/emuelecRunEmu.sh`, `usr/bin/ppsspp.sh` e `usr/config/ppsspp/PSP/SYSTEM/`. A partição
`STORAGE` da imagem não tem configuração de usuário, então valem os padrões de `usr/config`.

### PSP

- Padrão: o **PPSSPP standalone** (`PPSSPPSDL`, `default="true"` no `es_systems.cfg`), aberto pelo
  `ppsspp.sh` com `SDL_AUDIODRIVER=alsa` e `--fullscreen`. Há também os cores `ppsspp_libretro`
  e `spring_ppsspp_libretro`, que não são o padrão.
- A versão não aparece como texto no binário. O formato do ini (`GraphicsBackend = 0 (OPENGL)`,
  `FrameRate2`, `UnthrottlingMode`) é o das versões 1.1x.
- **Versão: PPSSPP 1.16.x** (conferido em 2026-12-16, por dois limites):
  - **piso, a 1.16:** o binário traz o caminho `Core/RetroAchievements.cpp`, que entrou na 1.16. O ini tem as chaves `UberShaderVertex` e `UberShaderFragment` da mesma versão;
  - **teto, abaixo da 1.17:** o ini gravado pelo binário (`R36-STORAGE/.config/ppsspp/PSP/SYSTEM/ppsspp.ini`) não tem chaves que o 1.17.1 da fábrica do R36S grava, como `Graphics.UnthrottleMode`, `Network.TCPNoDelay`, `Debugger.DrawFrameGraph`, as teclas de giro do analógico e `Control.ComboKey<N>Toggle`. Ele ainda usa o nome antigo `Achievements.bAchievementsSaveStateInChallengeMode`, que a 1.17 trocou por `AchievementsSaveStateInHardcoreMode`.
  - O build é o pacote `PPSSPPSDL-5f79a431f766c68ec93bbe90abfe772e34307eaa` do EmuELEC 4.7 (`EmuELEC-A33.arm`). Esse commit não está no repositório principal do PPSSPP no GitHub.
- Ini geral (`ppsspp.ini`), chaves de desempenho:

| Chave | Valor | | Chave | Valor |
|---|---|---|---|---|
| `GraphicsBackend` | `0 (OPENGL)` | | `ForceMaxEmulatedFPS` | 60 |
| `CPUCore` | 1 (JIT) | | `SkipGPUReadbackMode` | 1 |
| `NumWorkerThreads` | 4 | | `SkipBufferEffects` | False |
| `SeparateIOThread` | True | | `FrameSkip` | 1 |
| `IOTimingMethod` | 0 | | `FrameSkipType` | 1 |
| `FastMemoryAccess` | True | | `AutoFrameSkip` | True |
| `RenderingMode` | 1 | | `InternalResolution` | 1 |
| `HardwareTransform` | True | | `TextureFiltering` | 2 |
| `SoftwareSkinning` | True | | `TexScalingLevel` | 1 |
| `VertexDecCache` | True | | `AnisotropyLevel` | 0 |
| `TextureBackoffCache` | True | | `BloomHack` | 0 |
| `SplineBezierQuality` | 0 | | `HighQualityDepth` | 1 |
| `VSyncInterval` | False | | `MultiSampleLevel` | 0 |

  Diferença para o R36S de fábrica: aqui o `ForceMaxEmulatedFPS` é 60, não 30.
- **9 arquivos por jogo** (`<código>_ppsspp.ini`), com códigos que também estão entre os do
  cartão de fábrica do R36S. Além do mapeamento de botões (igual nos 9), o que eles mudam em
  relação ao ini geral, por chave (o número é a quantidade de arquivos):

| Chave | Valor por jogo (arquivos) | Geral |
|---|---|---|
| `AutoFrameSkip` | False (7) | True |
| `SplineBezierQuality` | 1 (7), 2 (1) | 0 |
| `SkipGPUReadbackMode` | 0 (4) | 1 |
| `TextureFiltering` | 3 (4), 1 (2) | 2 |
| `CPUSpeed` (CPU do PSP emulada, MHz) | 88 (3), 666 (3), 333 (2), 1000 (1) | 0 (padrão) |
| `FrameSkip` | 0 (3), 3 (2), 4 (1) | 1 |
| `SkipBufferEffects` | True (3) | False |
| `NumWorkerThreads` | 8 (2), 6 (2) | 4 |
| `InternalResolution` | 2 (2), 0 (1) | 1 |
| `AnisotropyLevel` | 4 (2) | 0 |
| `FrameSkipType` | 0 (2) | 1 |
| `FrameRate`/`FrameRate2` | 30 (1) | 0 / -1 |
| `RenderingMode` | 0 (1) | 1 |
| `TextureBackoffCache` | False (1) | True |
| `UnthrottlingMode` | `SKIP_FLIP` (1) | `CONTINUOUS` |
| `ReplaceTextures` | True (9) | False |

  O resto são chaves de tela de toque, trapaças e estado salvo, sem efeito no desempenho.

### N64

- Padrão: o core **`mupen64plus_32b`** do RetroArch (`default="true"`). As alternativas são
  `mupen64plus_next`, `mupen64plus_next_alt` e `parallel_n64_32b`, além do mupen64plus standalone
  (`mupen64plussa`) com os plugins `rice` ou `glide64mk2`, aberto pelo `m64p.sh`.
- Opções de fábrica do `Mupen64Plus-Next GLES2.opt`: só o tamanho de tela (`640x480` em 4:3,
  `640x360` em 16:9), o aspecto `4:3` e `alt-map = False`. Nada de desempenho.

## 3. Prioridade e clock dos processos

- **Sem `nice`, `renice` nem `chrt`** no `emuelecRunEmu.sh` e no `ppsspp.sh` (diferente do R36S
  de fábrica, que usa `nice -n -19`).
- Clock: o `emuelecRunEmu.sh` chama `maxperf` (governor `performance`) só quando a chave
  `maxperf` do jogo, do sistema ou global vale 1. Senão chama `normperf` (`ondemand`) e reaplica o
  `cpu-ondemand-tune jogo` (ver `sistema/cpu-ondemand-tune`), que também põe a DRAM na cena 0.

## 4. Como refazer

- FEX: o decodificador de `gpu.md` (seção 5), lendo os primeiros 116 MiB da imagem, nas seções
  `dvfs_table`, `power_sply`, `ths_para` e `target`.
- Squashfs: `udisksctl loop-setup -r -f <R36-SYSTEM>/SYSTEM`, que monta só para leitura.
- Diferença por jogo do PPSSPP: comparar cada `<código>_ppsspp.ini` com o `ppsspp.ini`, chave por
  chave, dentro da mesma seção.
