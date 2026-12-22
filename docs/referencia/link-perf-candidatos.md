# Partida entre dois consoles: candidatos de velocidade (arcade, PS1, Sega CD, 32X, Neo Geo)

Preparado em 2026-12-21, **sem os consoles** (só leitura do repositório, das fontes fixadas e dos
relatórios). Nada aqui foi medido na partida: são hipóteses com o plano de A/B pronto para a próxima
janela de aparelho. Nenhum nome de jogo nem caminho: os jogos são posições da grade, como nos outros
planos de `tests/device/tuning/`.

## Como ler

- **O problema** (suíte de partidas, rodada de 2026-12-21, modo desempenho nos dois): arcade ~46 fps
  no GA36 e ~51 no R36S de 60; PS1 ~50 fps no R36S e 58,8 no GA36; Sega CD ~56 de 59,92; 32X 49,2 de
  50 (98,4%) e Neo Geo 58,8 de 59,18 (já na rodada anterior, falta repetir). Fonte: "Pontos abertos"
  de [`docs/LUME-LINK.md`](../LUME-LINK.md).
- **O que o `tuning_ab.py` mede**: **um console, sem netplay** (abre o jogo e mede o core sozinho).
  Ele mostra o custo do core e das opções, não o custo do netplay. Numa partida o RetroArch grava um
  save state a cada quadro (`netplay_sync_pre_frame` serializa o quadro inteiro; PS1: 4,25 MB, cerca
  de 255 MB/s só de cópia) e refaz quadros quando a entrada do outro chega diferente. Por isso cada
  plano diz o que ele responde, e a **confirmação é sempre a suíte**:
  `uv run python tests/device/link_suite.py run --config <suite.toml> --only <sistema>`.
- **O clock já está no teto** numa partida (modo desempenho, `match on`): o que sobra são o custo do
  core e o do netplay. A medida útil nos planos é quadros/s e velocidade (o clock só separa os jogos
  que já chegam à velocidade cheia).
- Os planos usam `positions` e `position` (posição na grade), o mesmo jeito dos outros. As opções
  que mudam a **emulação** (relógio da CPU, região) têm de ser iguais nos dois consoles: o netplay
  não sincroniza opções do core. As que mudam só a imagem ou o som da saída não entram no estado que
  os consoles comparam, mas ainda assim valem iguais nos dois (o CRC e o som dependem delas).

## Marcas de netplay (o que atrasa ou quebra o determinismo)

| Item | Efeito | Decisão |
|---|---|---|
| `run_ahead_enabled` | soma quadros de atraso e subtrai do mínimo do netplay (a conta fica sem sinal) | já `false` no modo; **nunca ligar** |
| `preemptive_frames_enable` | outro save state por quadro, soma ao *rollback* | já `false` |
| `netplay_input_latency_frames_min` (2 no PS1 e no arcade, 1 nos outros) e `_range` 2 | mais atraso de entrada (cada quadro = 16,7 ms) para refazer menos quadros | não mexer para ganhar fps: sem botões na partida da suíte quase não há quadros refeitos; mexe só na sensação |
| `video_frame_delay_auto` e `video_frame_delay` | tira folga do quadro (menos atraso de vídeo, mais risco de perder o quadro) | fora: piora a velocidade num core que já não cabe |
| `pcsx_rearmed_drc_thread` | o patch 0002 do core a **desliga em netplay**: o PS1 de uma partida roda como "disabled", não como "auto" | medir o PS1 sozinho com ela desligada (variante `drc-thread-off`) para ver o custo real |
| `pcsx_rearmed_spu_thread` e `pcsx_rearmed_gpu_thread_rendering` | trabalho em outra thread que precisa estar parado na hora de gravar o estado | `spu_thread` já recusado; `gpu_thread` entra como teste (`gpu-thread-off`), mas **ligar** thread nova em partida é risco de determinismo: não propor |
| `fbneo-cpu-speed-adjust`, `picodrive_overclk68k`, `genesis_plus_gx_overclock`, região, `*_nostalls` | mudam a emulação (ciclos por quadro) | só iguais nos dois; não são para ganhar velocidade |
| `fbneo-cyclone` / `fbneo_cyclone_lume` | o estado do 68000 deixa de valer entre armv7 e aarch64 (e foi recusado sem ganho) | fora |
| `fbneo-hiscores` | o core já as desliga em netplay (`retro_memory.cpp`) | nada a ganhar |
| frameskip de qualquer core | só a imagem (a emulação roda todos os quadros), mas é troca de imagem | só medir; olhar a imagem antes de qualquer ideia de "opção da partida" |
| `picodrive` no Sega CD / MD | o replay não é bit a bit (`picodrive-ab.md`, item 4): mais risco de dessincronia | **não é candidato** a partida |
| `fbalpha2012` e `mame2003_plus` | o RetroArch recusa o netplay (`.info` `serialized` e `basic`) | fora; ver a ideia de patch do arcade |

O RetroArch já avisa os cores de que os quadros refeitos não precisam de imagem nem de som
(`RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE` sem os bits de vídeo e de áudio durante o *replay*, lido
em `runloop.c` do 1.22.2). O `fbneo` obedece (`pBurnDraw` nulo, sem som); o `pcsx_rearmed` da cópia
local (`5083e91`, não o fixado `7b0e8f8`) **não** chama a função: ver as ideias de patch.

## Já recusado ou adotado (não propor de novo)

De `docs/tuning/ga36.md`, `docs/tuning/r36s.md`, `docs/tuning/README.md`, `docs/benchmark/threads.md`
e dos planos de `tests/device/tuning/`:

- **RetroArch, todos os cores:** `video_max_swapchain_images=2` (recusado em todos; no PS1 do GA36
  mostra 54,9 mas o jogo cai a 91,5%), `audio_latency=96`, `audio_resampler_quality=1`,
  `video_threaded=false` (volta a travar o GA36 e piora o arcade; o PS1 usa a thread desde
  2026-12-19), `audio_driver=alsathread` (adotado), `video_vsync=false`, `video_adaptive_vsync`,
  `video_hard_sync`, `video_frame_delay_auto` (`pacing-psx-ga36.toml`), alocador `mimalloc` (arcade),
  Mesa alternativo, `frame-dmabuf` e `noafbc`.
- **Arcade (`fbneo`, `fbneo-options.toml`):** `frameskip` Auto e Fixed 1, interpolação de amostra e de
  FM desligadas, `samplerate` 44100, `cpu-speed-adjust` 80%. Builds: LTO, Cyclone e `mame2003_plus`
  alternativos recusados; PGO (`fbneo_pgo_lume`, só armv7) e o ponto de 1200 MHz adotados;
  `fbalpha2012` e `mame2000` não rodam partida.
- **PS1:** `pcsx_rearmed_spu_thread` (recusado no GA36 e no R36S), vídeo no thread principal (recusado
  no GA36; o R36S sem perda), os testes de ritmo do quadro do GA36.
- **32X e Sega:** o `picodrive` do upstream (sem o dinarec do SH-2, 38,7%); o dinarec e o LTO já foram
  medidos (`dynarec-cores.toml`); as opções de som do `picodrive` (`picodrive-sound.toml`) são de
  qualidade, não de velocidade (custam ~1%).
- **Referência de fábrica:** o `docs/referencia/` tem as opções de fábrica só do PPSSPP, do N64 e do
  RetroArch (`video_threaded`, `audio_latency=128`, `run_ahead=false`, `swapchain=3`). **Não há
  opções de fábrica de `fbneo`, `pcsx_rearmed`, `genesis_plus_gx` nem `picodrive`** (o GA36 de
  fábrica, pelo `es_systems.cfg` em `ga36-emuelec/cores-fabrica.md`, usa o `FbneoSA` standalone no
  arcade e no Neo Geo, e o `pcsx_rearmed`, o `genesis_plus_gx` e o `picodrive` do RetroArch; o
  ArkOS do R36S não foi lido para esses sistemas). A diferença é de **core**, não de opção: ver
  abaixo.

## Por sistema

### Arcade (`fbneo`; no GA36 `fbneo_pgo_lume`)

- **Hoje:** o sistema usa `fbalpha2012` e alternativos `mame2003_plus_pgo_lume`, `mame2003_plus`,
  `fbneo_pgo_lume`, `fbneo` (`systems.json`). A partida abre o `fbneo` nos dois (o único com
  `savestate_features = deterministic`); atraso de entrada 2 + 2. Opções do core: nenhuma de
  desempenho (só as de BIOS dos outros cores nos `.opt` de fábrica).
- **Fábrica (GA36):** arcade e Neo Geo em `FbneoSA` standalone (e o `AdvanceMame`), não no libretro
  (`cores-fabrica.md`). Sem opções libretro de fábrica para comparar.
- **Medido sozinho (GA36):** `fbneo` 80,0% a 1200 MHz no jogo mais lento (PGO 80,6%), 62 a 68% a
  1008 MHz; `fbalpha2012` 100% a 810 MHz nas mesmas placas; `mame2003_plus` 95,5% a 1181 MHz (PGO
  99,0%). No R36S o `fbneo` fica em 96,3% a 1296 MHz, com 99 s de 120 de falha de áudio. A partida
  (46 e 51 fps de 60) é o `fbneo` mais o custo do netplay: **a diferença está no core, não nas
  opções**.
- **Candidatos de opção** (`link-perf-arcade.toml`; nomes conferidos em `retro_common.cpp` do commit
  fixado `77016b4d`):
  - `fbneo-allow-depth-32 = disabled` (saída de vídeo em 16 bits em vez de 32);
  - `fbneo-frameskip-type = Manual` com limiar 45 (só Auto e Fixed foram medidos; troca de imagem).
- **Candidatos de build** (`link-perf-arcade-build.toml`): `fbneo_lume` (as flags de CPU do console, sem
  perfil) e `fbneo_pgo_lume`. No R36S não há PGO: a variante termina em "not-installed" e o
  `fbneo_lume` é a pergunta; um **PGO treinado no aarch64** é a evolução se ele ganhar (build, não
  patch).
- **Pré-requisito:** os jogos dessas posições abrem no `fbneo` pela escolha de core por jogo no cartão
  (um plano de opções recusa outro core).
- **Comandos:**
  - `.venv/bin/python tests/device/tuning_ab.py link-perf-arcade --console ga36 --dry-run`, depois
    sem `--dry-run`, e o mesmo com `--console r36s`;
  - `.venv/bin/python tests/device/tuning_ab.py link-perf-arcade-build --console r36s` (e `ga36`).
- **Ideia de patch numerado (não escrita):** `fbalpha2012` capaz de partida: o `.info` com
  `savestate_features = deterministic` e o 68000 em C nos dois (sem o Cyclone no armv7), para o estado
  valer entre GA36 e R36S. O ganho possível é grande (100% a 810 MHz contra 80% a 1200 MHz) mas **não
  está provado**: o 68000 em C pode ser mais lento que o Cyclone, e o determinismo do
  `fbalpha2012` não foi estudado. Começar medindo o `fbalpha2012` sem Cyclone sozinho
  (`board-cores.toml` com um build de teste) e só depois o estado. Hoje o `.info` do RetroArch
  recusa a partida nele.
- **Fora de escopo, mas é a alavanca mais direta:** o modo de clock alto (`overclock`, 1344 MHz no GA36
  mediu +14% em jogo limitado pela CPU, a +10 °C; no R36S os pontos de 1416 e 1512 MHz estão em
  `r36s-arkos/README.md`, 6b). Decisão do usuário, bateria e calor.

### Neo Geo (`fbneo`; no GA36 `fbneo_pgo_lume`)

- **Hoje:** sistema `neogeo` com `fbalpha2012` por padrão e `fbneo_pgo_lume` e `fbneo` alternativos; a
  partida abre o `fbneo` (mesmos atrasos do arcade).
- **Medido sozinho (GA36, 3 jogos):** `fbneo` 100,2% a 1008 MHz, `fbalpha2012` 100,2% a 810 MHz. O PGO
  foi treinado e medido nos jogos de arcade 1 a 3, nunca em Neo Geo. Na partida 58,8 de 59,18 fps.
- **Candidatos** (`link-perf-neogeo.toml`, comparação de cores): `fbneo` (A, o core da partida)
  contra `fbneo_pgo_lume`, `fbneo_lume` e `fbalpha2012` (a referência que não faz partida). A pergunta
  é quanta folga de clock cada build deixa, já que a partida soma o estado a cada quadro. As opções do
  `fbneo` são as de `link-perf-arcade.toml`; para rodá-las no Neo Geo, ponha o core por jogo em
  `fbneo` e troque o `system` do plano.
- **Comando:** `.venv/bin/python tests/device/tuning_ab.py link-perf-neogeo --console ga36`
  (`--console r36s` para o `fbneo_lume`; o PGO sai "not-installed" lá).

### PlayStation (`pcsx_rearmed_lume`)

- **Hoje:** `pcsx_rearmed_lume`; opções de fábrica só `pcsx_rearmed_bios=auto` e a abertura da BIOS;
  `video_threaded` ligado desde 2026-12-19; atraso de entrada 2 + 2 e o patch 0002 do core (dinarec
  sem thread em partida).
- **Fábrica:** `pcsx_rearmed` igual ao nosso (e `swanstation` alternativo no GA36); sem opções de
  fábrica conhecidas, portanto sem diferença a copiar.
- **Medido sozinho:** GA36 100,4% a 600 MHz e 55 quadros no painel de 55,7 Hz; R36S 100% a 735-784 MHz,
  59 quadros. A partida: 58,8 no GA36 e **~50 no R36S**, o contrário do que o clock sozinho faria
  esperar. Hipótese a medir (não confirmada): o custo no R36S é do estado de 4,25 MB a cada quadro e
  do dinarec síncrono (a thread de compilação fica desligada em partida nos dois consoles, então isso
  sozinho não explica a diferença entre eles: a causa no R36S segue aberta).
- **Candidatos** (`link-perf-psx.toml`; nomes conferidos nas fontes do PS1 e no commit `7b0e8f8`):
  `drc-thread-off` (o custo de uma partida, informativo), `gpu-thread-off`, `reverb-off`,
  `spu-interp-off`, `dithering-off`, e `lite-combo` (os quatro de custo). Reverb e interpolação
  tiram qualidade de som: só como ideia de "opção só da partida" (o mecanismo `core_options` do modo
  do GB aplicaria), nunca padrão. **Sem melhora acima do ruído, sem proposta.**
- **Comandos:** `.venv/bin/python tests/device/tuning_ab.py link-perf-psx --console r36s` e `--console ga36`;
  uma variante: `--only pcsx_rearmed_lume:drc-thread-off`.
- **Ideias de patch numerado (não escritas):** (1) `pcsx_rearmed` honrar
  `RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE` nos quadros refeitos (pular a conversão da imagem e o
  resample do som, sem tocar no estado do GPU e da SPU); conferir antes no commit fixado se o core
  já faz algo parecido. (2) Medir o tempo do `retro_serialize` em partida e, se pesar, um caminho
  rápido no contexto `ROLLBACK_NETPLAY` (cartões de memória e blocos que não mudam no quadro).
  Qualquer um exige o patch 0002 como base e a prova de estado igual nas duas arquiteturas.

### Sega CD (`genesis_plus_gx_lume`)

- **Hoje:** `genesis_plus_gx_lume`, opção de fábrica só `genesis_plus_gx_bios=enabled`; atraso 1 + 2;
  BIOS obrigatória por região.
- **Fábrica:** `genesis_plus_gx` padrão e `picodrive` alternativo (igual ao nosso).
- **Medido sozinho:** o jogo de Sega CD **não tem linha** em `docs/tuning/`; o Mega Drive do mesmo
  core roda a 100% a 816 MHz no GA36. A primeira medida do plano é a linha de base dele.
- **Candidatos** (`link-perf-segacd.toml`; nomes conferidos no commit `b72b8c96`):
  - `genesis_plus_gx_cd_precache = enabled` (lê o disco inteiro para a RAM; o decodificador de CHD
    deixa de rodar a cada quadro). **Só no R36S**: um disco de 650 MB não cabe nos 512 MB do GA36.
  - `genesis_plus_gx_frameskip = auto` (só a imagem).
  - O formato do disco (CHD comprimido contra cue/bin) também pesa: comparar o mesmo disco nos dois
    formatos é uma medida à parte, sem plano.
- **Comandos:** `.venv/bin/python tests/device/tuning_ab.py link-perf-segacd --console r36s`;
  no GA36 só `--only genesis_plus_gx_lume:frameskip-auto`.
- **Não é candidato:** o `picodrive` (replay não exato, `picodrive-ab.md`) e os núcleos Nuked (2,4 vezes
  a CPU).

### Sega 32X (`picodrive_lume`)

- **Hoje:** `picodrive_lume` com o dinarec do SH-2 (38,7% → velocidade cheia, lume-gpu 5.11); modo
  `pads` com `arch` em `same` (só dois consoles da mesma arquitetura até a prova do par misto).
- **Fábrica:** o 32X da fábrica do GA36 usa o `picodrive` como único alternativo, sem padrão
  (`cores-fabrica.md`); sem opções conhecidas.
- **Medido sozinho:** `picodrive_lume` e `picodrive_lto_lume` a 100% (756 e 912 MHz, jogos
  diferentes); o upstream sem dinarec 38,7%. Na partida 49,2 de 50 (98,4%).
- **Candidatos** (`link-perf-32x.toml`; nomes conferidos no commit `1890c293`):
  `picodrive_sound_rate` 22050 e 32000 (o FM é calculado na taxa de saída: menos taxa, menos
  trabalho; troca de qualidade, igual nos dois), `picodrive_renderer = good` (o estudo manda **não
  mudar** o `accurate`; entra só para saber o que o renderizador vale e olhar a imagem),
  `picodrive_frameskip = auto`. O LTO contra o `_lume` na mesma partida: `link-perf-32x-build.toml`
  (pacote de teste copiado antes).
- **Comandos:** `.venv/bin/python tests/device/tuning_ab.py link-perf-32x --console ga36` e
  `link-perf-32x-build --console ga36`. O R36S só importa quando houver o par R36S + R36S.

## Ordem sugerida para a próxima janela (um console por vez)

1. `--dry-run` de cada plano (sem tocar no console): confere os jogos e a ordem.
2. R36S (mais lento na partida): `link-perf-psx` (começa por `drc-thread-off`), `link-perf-arcade`,
   `link-perf-arcade-build`, `link-perf-segacd`, `link-perf-neogeo`.
3. GA36: `link-perf-arcade`, `link-perf-neogeo`, `link-perf-32x`, `link-perf-32x-build`,
   `link-perf-psx`.
4. Candidato com ganho acima do ruído: **a suíte de partidas** decide
   (`link_suite.py run --only <sistema>`), e a troca de opção ou de core vai por change com A/B
   medido, como a regra de versões do projeto.
5. Qualquer patch de core sai como patch numerado em `aports/_lume_patches/` (nada foi escrito
   aqui).

## O que este trabalho não conseguiu confirmar

- O custo real do netplay por quadro em cada core (só a suíte mede); os planos só dizem o custo do
  core e das opções sozinhos.
- As opções do PS1 foram conferidas na fonte local (`5083e91`) e no commit `7b0e8f8` (mesmos nomes e
  padrões); a chamada de `GET_AUDIO_VIDEO_ENABLE` foi procurada só na fonte local.
- Quais posições da grade a suíte usa: os planos usam 1 e 2 (arcade e PS1), 1 a 3 (Neo Geo) e 1 (os
  demais), as mesmas dos planos antigos; se a suíte usa outro jogo, mude `positions`.
