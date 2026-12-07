# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor e o vigia
`cache/tmp/tempwatch.py 300 85`), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Outras changes ativas no branch `feature/lume-gpu` (herdadas da `feature/launcher-adjustments`):
`psp-n64-portmaster` (a 2.15 dela usa o PanVK com o patch da tela, que a 3.1 daqui absorve no `aports/mesa`),
`launcher-adjustments`, `lume-shaders` (depende do P-89, que a 4.9 ataca), `hide-clock`,
`r36s-usb-proof`. Nenhum nó TREE nesta change.

Decisões do usuário (2026-12-03): critério (b) por média de classe; Mesa próprio nos consoles sem
LLVM; placar oficial no menor clock entre o Lume e o original (ganho acima do original em linha
à parte); desempate no teto do painel pela energia e depois pela carga; 3 execuções, 10 s de
aquecimento e 60 s medidos; frente de CPU e sistema dentro da change; nome `lume-gpu` mantido.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | sonnet | 1 |
| 3.1 | — | — | AG | opus | 1 |
| 2.3 | — | USUARIO | PR | — | 1 |
| 1.6 | — | — | PR | — | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 1.3 | 1.1 | — | AG | opus | 2 |
| 1.4 | 1.1 | — | AG | sonnet | 2 |
| 4.2 | 1.1 | — | AG | opus | 2 |
| 5.1 | — | — | AG | sonnet | 2 |
| 5.3 | — | — | AG | sonnet | 2 |
| 5.4 | — | — | AG | opus | 2 |
| 3.2 | 3.1 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 2 |
| 1.5 | 1.2, 1.4 | — | AG | opus | 3 |
| 4.1 | 3.1 | — | AG | opus | 3 |
| 4.5 | 3.1 | — | AG | opus | 3 |
| 5.2 | — | — | AG | opus | 3 |
| 5.5 | — | — | AG | opus | 3 |
| 3.3 | 3.2, 3.5 | R36S, GA36 | PR | — | 3 |
| 1.7 | — | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36 | AG | opus | 4 |
| 3.5 | 3.2 | CPU, ARCH:armv7, ARCH:aarch64, GA36 | AG | opus | 4 |
| 4.11 | 4.1 | CPU, ARCH:aarch64 | AG | opus | 4 |
| 4.12 | 3.5 | R36S, GA36 | AG | sonnet | 4 |
| 5.11 | 5.2 | — | AG | opus | 4 |
| 2.1 | 1.3 | R36S, USUARIO | PR | — | 4 |
| 2.2 | 1.3 | GA36, USUARIO | PR | — | 4 |
| 5.6 | 5.2, 5.3, 5.4, 5.5, 4.5 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 4 |
| 5.14 | 5.1 | — | AG | sonnet | 4 |
| 5.12 | 5.6 | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36 | AG | opus | 5 |
| 5.13 | 1.5, 1.7, 3.3 | R36S, GA36 | AG | opus | 5 |
| 5.15 | 5.14, 1.7, 3.3 | R36S, GA36 | AG | opus | 5 |
| 5.17 | 5.7, 5.14 | R36S, GA36 | AG | opus | 6 |
| 5.16 | 5.15, 5.9 | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36 | AG | opus | 7 |
| 2.4 | 1.5, 1.7, 2.1, 2.3, 3.3, 4.2, 5.1 | R36S, USUARIO | PR | — | 5 |
| 3.4 | 3.3, 1.5 | R36S, GA36, USUARIO | PR | — | 5 |
| 4.6 | 4.5, 5.6, 3.3 | R36S, GA36 | PR | — | 5 |
| 4.13 | 4.2, 4.11, 4.12 | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36 | AG | opus | 5 |
| 4.14 | 1.5, 1.7, 3.3 | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36 | AG | opus | 5 |
| 4.15 | 1.5, 1.7, 3.3, 4.6 | R36S | AG | opus | 6 |
| 2.5 | 1.5, 1.7, 2.2, 2.3, 3.3, 4.2, 5.1 | GA36, USUARIO | PR | — | 6 |
| 2.6 | 2.4, 2.5, 3.4 | — | PR | — | 7 |
| 4.3 | 4.1 | USUARIO (licença do `malioc`) | AG | opus | 7 |
| 5.7 | 2.1, 2.2 | — | AG | opus | 7 |
| 4.4 | 4.1, 4.3, 1.1 | — | AG | sonnet | 8 |
| 5.8 | 5.6, 2.6 | — | AG | opus | 8 |
| 5.9 | 2.6 | — | AG | opus | 8 |
| 4.7 | 4.4, 2.4, 4.6 | — | AG | opus | 9 |
| 4.8 | 4.7 | CPU, ARCH:aarch64, R36S, USUARIO | PR | — | 10 |
| 5.10 | 5.6, 5.7, 5.8, 5.9, 5.12, 5.13, 5.15, 5.16, 5.17, 2.6 | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36, USUARIO | PR | — | 10 |
| 4.9 | 4.7, 2.5 | — | AG | opus | 11 |
| 4.10 | 4.9 | CPU, ARCH:armv7, GA36, USUARIO | PR | — | 12 |
| 6.1 | 4.8, 4.10, 5.10 | R36S, GA36, USUARIO | PR | — | 13 |

Modelos aprovados pelo usuário em 2026-12-04 (como propostos: 15 opus, 5 sonnet); 1.7 e 5.11
aprovadas em 2026-12-06 (opus, como propostas); 5.12 a 5.17 aprovadas em 2026-12-06 com a
atualização "energia sem bloquear" e a D16 (5.14 sonnet, as outras opus). Cada onda
ainda é mostrada antes de começar, como manda a regra.

```
placar     1.1 ──┬── 1.2 ──┬── 1.5 ─────────────────────┐
                 ├── 1.4 ──┘                            │
                 ├── 1.3 ── 2.1 (J0 R36S) ──────────────┼── 2.4 (J1) ──┐
                 │          2.2 (J0 GA36) ──────────────┼── 2.5 (J2) ──┼── 2.6 (placar inicial)
                 └── 4.2 (corpus) ──────────────────────┘              │
           2.3 (port 3D, usuário) ──────────────────────┘              │
mesa       3.1 ── 3.2 (build) ── 3.3 (prova) ── 3.4 (sem patch, J1/J2) ┘
driver     3.1 ── 4.1 (shader-db) ── 4.3 (malioc) ── 4.4 (diff) ──┐
           3.1 ── 4.5 (dEQP/CTS) ── 4.6 (conformidade base) ──────┼── 4.7 (ciclo R36S) ── 4.8 (J3)
                                                     2.4 ─────────┘         └── 4.9 (GA36) ── 4.10 (J4)
cpu        5.1, 5.2, 5.3, 5.4, 5.5 ── 5.6 (build) ──┐
           2.1/2.2 ── 5.7 (clocks) ─────────────────┼── 5.10 (A/B J3/J4)
           2.6 ── 5.8 (PGO), 5.9 (threads) ─────────┤
           5.1 ── 5.14 (threads, inventário) ── 5.15 ── 5.16 (emu dividido, + 5.9)
                                             └─ 5.17 (núcleos ociosos, + 5.7)
           5.6 ── 5.12 (libc); 1.5/1.7/3.3 ── 5.13 (pacing) ┘
fim        4.8, 4.10, 5.10 ── 6.1 (placar final, J5)
caminho crítico: 1.1 → 1.3 → 2.1 → 2.4 → 2.6 → 5.9 → 5.10 → 6.1
                 (e 3.1 → 4.1 → 4.3 → 4.4 → 4.7 → 4.9 → 4.10 → 6.1)
```

**Ondas:** 1 = 1.1, 3.1 (subagentes, cada um em `out/worktrees/<nó>`), 2.3 e 1.6 (sessão
principal); 2 = 1.2, 1.3, 1.4, 4.2, 5.1, 5.3, 5.4 e o build 3.2; 3 = 1.5, 4.1, 4.5, 5.2, 5.5 e a
prova 3.3; 4 = J0 (2.1, 2.2) e o build 5.6; 5 = J1 (2.4, 3.4 e 4.6 no R36S); 6 = J2 (2.5, 3.4 e
4.6 no GA36); 7 = 2.6, 4.3, 5.7; 8 = 4.4, 5.8, 5.9; 9 = 4.7; 10 = J3 (4.8, 5.10 no R36S);
11 = 4.9; 12 = J4 (4.10, 5.10 no GA36); 13 = J5 (6.1). Merges um por vez, cada um seguido da
suíte de unidade e das suítes de shell. Os modelos de cada onda são mostrados de novo ao usuário
antes de ela começar; vários subagentes ao mesmo tempo só com o pedido do usuário para a onda.

**Janelas de aparelho:**
- **J0** (usuário troca os cartões): R36S com o cartão do ArkOS e GA36 com o do EmuELEC,
  inventário só de leitura (2.1, 2.2).
- **J1** (R36S, usuário): linha de base do ArkOS e do Lume (2.4), o Mesa próprio sem patch contra
  o do Alpine (3.4), captura do corpus (4.2), o dynarec (5.1); a conformidade base (4.6) roda sem
  o usuário no fim da janela.
- **J2** (GA36, usuário): o mesmo da J1 com o EmuELEC.
- **J3** (R36S, usuário): portão da série do driver (4.8) e o A/B da CPU e sistema (5.10).
- **J4** (GA36, usuário): portão do `lima` (4.10) e o A/B da CPU e sistema (5.10).
- **J5** (os dois, usuário): placar final (6.1).

## 1. Placar: formatos e ferramentas

- [x] 1.1 Congelar os formatos (spec `factory-benchmark`, D5, D13): o esquema do conjunto por classe em `var/lume-gpu/` (classe, peso pesado ou controle, trecho, sem nome no repositório; só o esquema e um exemplo fictício entram no git), o registro de uma execução (sistema, console, método de medição de cada lado, clocks, quadros com carimbo de tempo, carga, energia, temperatura e bateria de partida) e o registro de um patch ou ajuste (hipótese, resultado, decisão). Verificação: `tests/unit/test_bench_formats.py` lê e grava cada formato, recusa campo faltando e recusa qualquer campo de nome de jogo ou caminho de ROM no relatório.
- [ ] 1.2 Coletor do Lume (D9): durante o trecho, os carimbos de tempo de cada troca de quadro pelo evento de vblank e de flip do DRM no tracefs, o `fdinfo` (`drm-engine-*`, `drm-page-flips`) e as métricas do `logd`, gravados no formato da 1.1; tracefs ligado só durante o trecho. Verificação: testes de unidade com um tracefs e um `fdinfo` falsos (média, percentil 99, quadro perdido) e uma execução na `vm` só para a lógica, anotada como `vm`.
  - Código e 22 testes no branch (2026-12-04, `bench_collect.py`). **Aberto:** a execução na `vm` (só com o pedido do usuário) e o tracefs, que não existe nos kernels dos consoles (`CONFIG_FTRACE` desligado no `defconfig` do arm64 e no `sunxi_defconfig`); ver a proposta 1.7 no fim do arquivo.
- [x] 1.3 Coletor e inventário do sistema original (D9, D12, spec `factory-benchmark`): um script de shell POSIX enviado pela SSH que só lê `sysfs`, `procfs`, tracefs e debugfs e devolve pela conexão ou por um arquivo em `tmpfs`, apagado ao fim; o inventário registra a versão do kernel, do `libmali`/`libMali.so` e do módulo, a variante (fbdev, GBM ou X11), a glibc, os clocks máximos de CPU, GPU e DRAM, a taxa do painel, a rede disponível e os métodos de tempo de quadro que existem. Verificação: testes do shell contra uma árvore falsa de cada kernel (3.4 e 4.4), nenhum comando que grave fora do `tmpfs` (teste que procura `>`, `mount`, `cp` e gerenciadores de pacote no script).
- [x] 1.4 Relatório do placar (spec `factory-benchmark`, D5, D12): razão original/Lume por jogo, média geométrica por classe, ruído por classe, desempate pela energia e pela carga, mais duas execuções quando o ruído passa de 3%, classe "sem comparação", linha à parte para clock acima do original, fatores explicados (clock maior do original, taxa do painel); saída agregada em `docs/benchmark/<console>.md`, sem nomes. Verificação: testes de unidade com execuções fictícias (classe que ganha, que perde, que empata, ruído alto, sem comparação), e um teste que falha se aparecer nome ou caminho de ROM na saída.
- [x] 1.5 Execução do placar no Lume (D5): abrir o jogo pelo launcher, ir ao trecho (demonstração, cena fixa ou save state, pelo controle virtual do `lume dev`), 10 s de aquecimento, 60 s medidos, três execuções, clocks travados no menor entre o Lume e o original pelo `lume-powerctl`, partida em temperatura de repouso e bateria entre 40% e 90% descarregando; `lume bench run` e `lume bench report`; `docs/benchmark/README.md` com o método. Verificação: testes de unidade com o aparelho falso do `lume dev` (ordem dos passos, recusa fora da faixa de bateria ou de temperatura, clocks pedidos ao `lume-powerctl`) e o comando documentado rodando contra o falso.
  - Feita em 2026-12-05 (`bench_run.py`, 39 testes; o comando do README roda contra o falso). O travamento de clock virou **teto** pelo subcomando novo `lume-powerctl cap` (1.2), aplicado depois de o jogo abrir e conferido antes e depois da medida; sem piso, porque um piso de GPU já travou o R36S. Efeito: no modo `auto` um jogo sob teto pode sair com gargalo `thermal` (ler assim na 2.4). Trechos e posição no launcher num segundo arquivo privado, `var/lume-gpu/bench-nav.toml` (exemplo fictício em `docs/benchmark/`). Precisa do `lume-powerctl` 1.2 na imagem (entra no próximo build).
- [ ] 1.7 Tracefs nos kernels dos consoles para o coletor da 1.2 (aprovada em 2026-12-06): `CONFIG_FTRACE=y` e `CONFIG_ENABLE_DEFAULT_TRACERS=y` (eventos de trace, sem o traçador de funções) em `board/ga36/kernel.config` e `board/r36s/kernel.config`, mais `CONFIG_UCLAMP_TASK=y` para a 5.4. Verificação: testes da configuração do kernel; build do kernel dos dois consoles; no aparelho, `/sys/kernel/tracing` com os eventos `drm_vblank_event` e de flip, e tempo de boot e tamanho do kernel sem subir além do ruído (P-58).
  - **GA36 (2026-12-06, build `20261206-212001`, boots 319 a 321):** `CONFIG_FTRACE=y` e `CONFIG_UCLAMP_TASK=y` no `/proc/config.gz`; `/sys/kernel/tracing/events/drm/` com `drm_vblank_event`, `drm_vblank_event_queued` e `drm_vblank_event_delivered` (os dois que o coletor da 1.2 usa); não há evento próprio de flip, o `drm_vblank_event_delivered` é o fim do flip entregue ao cliente. Tempo de boot dentro do ruído (ver a 3.3). **Tamanho:** a imagem de boot do GA36 foi de 7,4 MB (`20261203-132631`) para 8,0 MB; parte vem do FTRACE, parte de outras mudanças do kernel entre os dois builds; acima do ruído, sem efeito medido no boot: **aceito pelo usuário em 2026-12-06** (o tracefs é a base do placar). **Falta:** o R36S.
- [x] 1.6 `docs/PENDENCIAS.md`: anotar `lume-gpu` nos itens P-89, P-136, P-10, P-23, P-59, P-114, P-130 e P-131, combinando o momento com o usuário (a árvore principal tem alterações abertas nesse arquivo). Verificação: os itens citam a change e o tema 6 continua ordenado.

## 2. Inventário e linha de base contra o original

- [ ] 2.1 J0, R36S com o cartão do ArkOS: rodar o inventário da 1.3 e decidir o método de tempo de quadro e de carga da GPU desse lado (questão em aberto do D9), o transporte da coleta e se o caminho (b) do D6 é preciso no R36S. Verificação: inventário anotado aqui (versões, clocks, métodos), sem nada gravado no cartão de fábrica (soma do cartão antes e depois, quando lido pelo PC).
- [ ] 2.2 J0, GA36 com o cartão do EmuELEC: o mesmo da 2.1. Verificação: igual à 2.1.
- [ ] 2.3 O usuário escolhe o jogo da classe de ports 3D, um que o ArkOS e o EmuELEC também rodem (ou deixa a classe "sem comparação"); a escolha fica só no conjunto em `var/`. Verificação: a classe tem um jogo no conjunto privado, ou o relatório marca "sem comparação".
- [ ] 2.4 J1, linha de base do R36S: os trechos de cada jogo definidos no conjunto privado e conferidos nos dois sistemas; três execuções por sistema e por trecho, ArkOS e Lume (Mesa do Alpine), com os métodos da 2.1. Verificação: `docs/benchmark/r36s.md` com a razão e o ruído por classe e o gargalo publicado pelo `lume-powerctl` (`gpu`, `cpu`, `sync`) de cada classe; validado com ROMs de teste do usuário.
- [ ] 2.5 J2, linha de base do GA36: o mesmo da 2.4 com o EmuELEC. Verificação: `docs/benchmark/ga36.md` como na 2.4.
- [ ] 2.6 Placar inicial e prioridades (D10): por console, as classes que perdem, por quanto e o gargalo de cada uma; as classes com gargalo `sync` viram tarefa do P-93 e não do compilador; anotar aqui a ordem de ataque das 4.7, 4.9 e 5.7 a 5.9. Verificação: seção de prioridades aqui e nos dois `docs/benchmark/<console>.md`.

## 3. Mesa do projeto nos consoles (D2)

- [x] 3.1 `aports/mesa` com `armv7` e `aarch64`: `lima` e `kmsro` no armv7; `panfrost`, `kmsro` e o PanVK no aarch64; sem LLVM; a `vm` mantém o conjunto dela; o patch de dispositivo KMS do `mesa-panvk-lume` entra como `lume-gpu-0001` e o aport `mesa-panvk-lume` sai (com a 2.15 da `psp-n64-portmaster` apontando para o pacote novo); `pkgrel` acima do Alpine; `rootfs/packages.txt`, `board/*/hw-packages.txt` e `rootfs/slots.toml` com os pacotes novos; a base glibc (`glibc_base.py`) compila a mesma árvore com a mesma série. Verificação: `tests/unit/test_aports.py` (arch, opções por arquitetura, sem LLVM, série de patches na ordem, sha512) e testes das listas de pacotes e dos slots.
- [ ] 3.2 Build do GA36 e do R36S com o Mesa do projeto (vigia de temperatura) e a base glibc. Verificação: builds sem erro, nenhum `libLLVM` nos slots dos consoles, tamanhos dos slots anotados aqui contra o teto.
  - Pontos de atenção deixados pela 3.1 (2026-12-04): primeira compilação da etapa CLC no aarch64 (qemu/distcc, alvos `mesa_clc`, `vtn_bindgen2`, `panfrost_compile` achados pelo PATH); o `mesa-dev` continua vindo do Alpine (r0) como dependência de build do RetroArch, do PPSSPP e dos cores N64, e pode conflitar com o nosso `pkgrel=100` dentro do container; esperado sair da imagem dos consoles o `llvm22-libs`, o `spirv-tools` e as bibliotecas X11/xcb, e entrar o `libdisplay-info` no R36S; a base glibc precisa ser refeita (manifesto ganha a linha `mesa_patches=`); o `lume-games` muda por um comentário do `ppsspp-run`.
  - **Resultado (2026-12-04, builds de fragmento `mesa` na worktree, antes dos merges da onda 2):** GA36 `20261204-021053` em 37 min e R36S `20261204-024828` em 1h03, sem erro, pico de 75 °C e nenhuma pausa por calor; a etapa CLC do aarch64 passou e gerou o `mesa-vulkan-panfrost`; o `mesa-dev` do Alpine não conflitou. Manifestos: `llvm22-libs` e `spirv-tools` saíram dos dois consoles; Mesa `26.1.6-r100`; R36S com `mesa-vulkan-panfrost`, `vulkan-loader` e `libdisplay-info`; `libx11`/`libxcb` continuam (vêm de outro pacote). Slots contra o build anterior da árvore principal: GA36 `runtime` 335,2 → 267,4 MB (−67,8 MB), `base` 30,3 → 32,1 MB; R36S `runtime` 345,8 → 272,4 MB (−73,4 MB), `base` 33,7 → 35,4 MB; todos dentro do teto. **Falta:** a base glibc (`lume build-glibc --arch armhf|arm64`), que grava no `.cache/glibc/` compartilhado com a árvore principal; espera a decisão do usuário sobre quando refazer.
- [ ] 3.3 Prova sem o usuário, R36S e GA36 no cabo: boot, `lume-ui`, RetroArch, PPSSPP em GLES e em Vulkan (R36S), `vulkaninfo --summary`, RSS do `lume-ui` e do RetroArch sem `libLLVM` (P-59), tempo de boot igual ao anterior. Verificação: eventos e números anotados aqui.
  - **Primeira tentativa (2026-12-06, GA36, imagem `20261206-124118`):** boot 316 em 19,76 s, mas o `lume-ui` morre com SIGBUS ("interface ended with sig7"): `Alignment trap` num `ldrex` (`simple_mtx_lock` inline) na libgallium, offset `0x22143c`, ponteiro ímpar; antes, `EGL_BAD_PARAMETER` em `eglBindAPI` e `GL_INVALID_OPERATION Inside glBegin/glEnd`. `SDL_OPENGL_ES_DRIVER=1` não muda. O push também mostrou `libdrm-dev`, `linux-headers`, `pkgconf` e `libpciaccess-dev` no slot `base` (falta um subpacote `-dev` no `aports/mesa`). GA36 voltou para `20261203-132631` (boot 317, 19,43 s). Refazer depois da 3.5.
  - Decisão do usuário (2026-12-06): rodar a linha de base do `tuning_ab.py` no GA36 logo depois desta prova.
  - **GA36 aprovado (2026-12-06, build `20261206-212001`: kernel da 1.7 + Mesa r101):** boots 319 a 321 sem erro; `lume-ui` de pé, RSS 52 MB, nenhum mapa de LLVM (antes, 26,5 MB do `libLLVM`, P-59), `libgallium`/EGL/GLES do r101; PPSSPP (GLES) com o primeiro jogo de PSP, RetroArch com o primeiro de N64 e o primeiro de GBA, abertos e fechados com `game OK`; nenhum `Alignment trap` nem `sig7`. Tempo até o frontend: 20,26 s e 19,75 s (boots 320 e 321; o 319, primeiro depois do push, 22,01 s) contra 19,76, 19,43 e 21,70 s do build anterior (boots 316 a 318): dentro do ruído. Slots: `runtime` 254,6 MiB, `base` 28,5 MiB, `lume` 3,3 MiB. Imagem conferida por captura (2026-12-06, capturas apagadas): GBA e o 2º jogo de PC Engine desenham normal; o 1º jogo de PC Engine fica numa tela branca parada quando aberto sem entrada (é o jogo: o mesmo com o RetroArch r121, e o 2º jogo, mesmo core e formato XRGB8888, normal), o que o usuário viu durante a linha de base. **Falta:** o R36S (GLES, Vulkan, `vulkaninfo --summary`, RSS, boot), com o build do R36S.
- [x] 3.5 Corrigir o Mesa do projeto no armv7 e separar o `mesa-dev`: achar a causa do SIGBUS da 3.3 (comparar as opções do `aports/mesa` no armv7 com as do Alpine: `-Dplatforms=` vazio, sem LLVM, sem libGL e sem glvnd; o caminho EGL/glapi que o SDL do `lume-ui` usa), provar a correção no GA36 sem regravar o cartão (bibliotecas novas em `/run` com `LD_LIBRARY_PATH`), e criar o subpacote `mesa-dev` para tirar os pacotes de desenvolvimento do slot `base`. Verificação: `lume-ui` de pé no GA36 com o pacote corrigido; `tests/unit/test_aports.py` cobre a opção corrigida e o subpacote; slot `base` sem `-dev`, `linux-headers` e `pkgconf`.
  - **Causa achada e provada (2026-12-06, GA36 no cabo, imagem `20261203-132631`, boot 318):** o build do Mesa escolhia sozinho `-mtls-dialect=gnu2` no armv7. O `libgallium` r100 tinha 3 relocações `R_ARM_TLS_DESC`, e o ponteiro do contexto GL saía inválido. Correção: `-mtls-dialect=gnu` no armv7 (como o Alpine faz), `mesa-dev` como subpacote, `pkgrel=101`. O `libgallium` r101 passou a ter só `R_ARM_TLS_DTPMOD32`. Prova sem regravar o cartão (bibliotecas em `/run` por `LD_LIBRARY_PATH`, `lume-run` como o usuário `game` no tty1): com o r101, `lume-ui` de pé (KMSDRM, opengles2, 640x480), `libgallium`, EGL, GLES e GBM vindos de `/run/mesa-test`, nenhum mapa de LLVM, RSS de 51 MB; controle negativo com o r100 pelo mesmo método: `interface ended with sig7` e o mesmo `Alignment trap` (`ldrex`, endereço ímpar) da 3.3; controle com o Mesa do Alpine (r0) de pé. O pacote `mesa` r101 não declara mais `pkgconfig` nem `pc:libdrm`, que no r100 puxavam o `libdrm-dev`, o `pkgconf` e o `linux-headers`. Suítes verdes depois do merge. **Slot conferido** no build de fragmento `20261206-212001` (GA36, kernel + Mesa): `base` 28,5 MiB (era 32,1 MB), o manifesto sem nenhum `-dev`, `linux-headers` ou `pkgconf`, Mesa `26.1.6-r101`. Efeito colateral corrigido: o PPSSPP declara o `libx11-dev` (o `SDL_syswm.h` do Alpine o inclui, e era o `mesa-dev` do Alpine que o trazia).
- [ ] 3.4 J1 e J2: placar do Mesa do projeto sem patch contra o Mesa do Alpine nas mesmas classes (plano de migração). Verificação: nenhuma classe pior além do ruído; resultado agregado no `docs/benchmark/<console>.md`.

## 4. Driver aberto: compilador de shader e conformidade

- [x] 4.1 Shader-db no PC (D3): container do `lume_tool` com o Mesa da 3.1 em x86_64 (`-Dtools=drm-shim`, só `lima` e `panfrost`), o shader-db do Mesa e o `fossilize-replay`; o identificador da G31 no shim e se o PanVK sobe nele (questão em aberto), com o compilador da Bifrost em linha de comando como plano B. `lume gpu shaderdb <corpus>` grava as estatísticas por shader no formato da 1.1. Verificação: testes de unidade do comando (montagem do container, leitura das estatísticas) e um shader de exemplo do próprio Mesa compilado para a G31 e para a Mali-400.
  - Código e 22 testes no branch (2026-12-05: `gpu_shaderdb.py`, `containers/shaderdb.Containerfile`, `docs/gpu/shaderdb.md`). Respostas lidas no Mesa 26.1.6: G31 no shim com `PAN_GPU_ID=7093`; o shim do `lima` é uma Mali-450 sem troca, com estatísticas iguais às da Mali-400; o PanVK provavelmente sobe (precisa de `PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1` na v7), por provar. O plano B do D3 não existe (o `bifrost_compiler` só desmonta); ver o D3. Só o corpus GLES até a 4.11. **Prova no PC (2026-12-05):** imagem `lume-shaderdb:e3018ba19140` e Mesa x86 com o shim montados sem erro (pico 67 °C, nenhuma pausa); os shaders `glmark` do shader-db compilados para a G31 (instrs, tuples, clauses, cycles, threads, registradores, spills) e para a Mali-400 (inst, loops, spills, fills; o de fragmento mais pesado já mostra 48 spills e 137 fills no `ppir`); `--vulkan-probe`: o PanVK sobe no shim como "Mali-G31 MC4", Vulkan 1.0.354, Mesa 26.1.6 (questão do D3 respondida: o caminho do `fossilize-replay` existe).
- [x] 4.2 Corpus de shaders (D4): no aparelho, `MESA_SHADER_CAPTURE_PATH` para o GLES e a camada do Fossilize para o Vulkan, ligados só pelo `lume bench run`; `lume gpu corpus import` nomeia por hash, anota origem e classe, guarda em `var/lume-gpu/` e grava no repositório só o manifesto de hashes. Verificação: testes de unidade da importação (hash, duplicados, manifesto sem nome de jogo); a captura real acontece na J1 e na J2.
- [ ] 4.3 Saída do compilador da ARM (D6): o usuário baixa o Mali Offline Compiler e aceita a licença; o binário fica em `cache/`, fora do git. `lume gpu malioc <corpus>` lê as estatísticas por shader (ciclos por unidade, registradores, spills, texturas, load/store) no formato da 1.1; conferir a versão que ainda suporta a Utgard (questão em aberto) e, se nenhuma, marcar o GA36 para o caminho (b). Verificação: testes de unidade do leitor com saídas de exemplo escritas à mão (nenhuma saída da ARM no git).
- [ ] 4.4 Comparação por shader (D7): diff Mesa contra ARM, ordenado pelo peso da classe no placar, e o registro de hipóteses no formato da 1.1 (`docs/gpu/hipoteses.md`, sem saída da ARM). Verificação: testes de unidade com estatísticas fictícias (ordem pelo peso, shader sem par, hipótese repetida recusada).
- [x] 4.5 Conformidade (D8): aport do VK-GL-CTS (dEQP) e do `deqp-runner` para armv7 e aarch64, fora da imagem (pacote de teste empurrado só para a prova); `lume gpu conformance` roda a fração por patch ou a suíte inteira e compara com a base do mesmo aparelho, usando as listas de falhas esperadas do CI do Mesa como referência. Verificação: `test_aports.py` e testes de unidade da comparação (falha nova, falha que sumiu, travamento).
  - Feita em 2026-12-05: aports `deqp-runner` 0.23.2, `deqp-gles` (opengl-es-cts-3.2.14.0) e `deqp-vk` (vulkan-cts-1.4.4.2, só aarch64), versões do CI do Mesa 26.1.6; marca nova `_lume_test_only=1` mantém pacotes de teste fora de toda imagem e de todo build de fragmento (só `lume pkg`). `lume gpu conformance install|run|fetch|compare`, com as listas do CI (G52 para o R36S, Mali-450 para o GA36). Build na 5.6: `lume pkg r36s deqp-runner deqp-gles deqp-vk` e `lume pkg ga36 deqp-runner deqp-gles` (C++ ainda não provado no musl).
- [ ] 4.6 Conformidade base do Mesa sem patch: dEQP-GLES2/3 e dEQP-VK no R36S, dEQP-GLES2 no GA36, gravada como base. Verificação: base gravada e anotada aqui (contagens de aprovado, falha e travamento).
- [ ] 4.7 Primeira volta do ciclo no R36S (D7): as hipóteses do topo da 4.4 viram patches `lume-gpu-NNNN` sobre o compilador da Bifrost ou o PanVK, cada um pelo portão do shader-db (etapa 1) e registrado. Verificação: shader-db com ganho e nenhum shader pior além da tolerância, por patch; registro de cada hipótese aceita ou recusada.
- [ ] 4.8 J3, portão da série no R36S (etapas 2 e 3): build, conformidade sem regressão contra a base (4.6), placar das classes afetadas com ganho acima do ruído e a energia registrada (não bloqueia; a mais vai para a P-137), comparação visual dos trechos contra o Mesa sem patch, PPSSPP em Vulkan 30 min sem travar. Verificação: resultado agregado no `docs/benchmark/r36s.md`; patches recusados saem da série.
- [ ] 4.9 GA36, compilador de fragmento do `lima` (`ppir`), começando pelo P-89: o mesmo ciclo da 4.7 com a referência que a 4.3 conseguir (o `malioc` com Utgard, o caminho (b) com binários capturados na J2 ou só o shader-db e o perfil). Verificação: shader-db com ganho por patch e registro das hipóteses.
- [ ] 4.10 J4, portão da série do GA36: build, dEQP-GLES2 sem regressão, placar das classes afetadas e o shader do P-89. Verificação: resultado agregado no `docs/benchmark/ga36.md`.
- [ ] 4.11 Fossilize (aprovada em 2026-12-06 com a 4.12): aport da camada `VK_LAYER_fossilize` (aarch64, `_lume_test_only=1`, fora da imagem) e o `fossilize-replay`/`fossilize-convert-db` no container do shader-db da 4.1; a captura da 4.2 passa a pegar os pipelines Vulkan do R36S, e os `.foz` são limpos do nome do programa antes de entrar no corpus. Verificação: `test_aports.py`, testes da importação do `.foz` (nome do programa removido) e um pipeline reexecutado no PanVK do shim.
  - Código no branch (merge de 2026-12-06): aport `fossilize` (aarch64, `_lume_test_only=1`), `gpu_foz.py` (leitor e limpeza por lista do que é permitido: nome do app e do engine trocados, links e buckets descartados, SPIR-V sem debug, qualquer outro texto recusa o arquivo), `lume gpu corpus layer-install` (camada no cartão, ligada pelo `lume-run` só com a chave de captura) e `lume gpu shaderdb --vulkan-replay`. Suítes verdes. **Aberto:** o build do pacote (`lume pkg r36s fossilize`), a imagem do container refeita com `fossilize-convert-db`/`fossilize-list` e um pipeline reexecutado no PanVK do shim (precisa de um `.foz` real, da J1 ou de uma captura no R36S).
- [ ] 4.12 Cache de shaders persistente (D14, pedido do usuário em 2026-12-06): `MESA_SHADER_CACHE_DIR=/storage/.cache/mesa` e `MESA_SHADER_CACHE_MAX_SIZE` no ambiente comum dos processos gráficos dos dois consoles, sem nada novo no boot; conferir que o cache do PPSSPP fica no cartão e sobrevive às atualizações. Verificação: teste do ambiente (variáveis presentes para a interface, o RetroArch, o PPSSPP e os ports); no aparelho, depois da 3.3, a pasta enche no primeiro jogo, nenhum shader recompilado no segundo lançamento depois do reboot, e o tempo até o primeiro quadro frio contra quente anotado aqui.
  - **GA36 (build `20261207-000747`, 2026-12-07):** as quatro variáveis no ambiente do `lume-ui`; `/storage/.cache/mesa/mesa_shader_cache_db` criado no primeiro jogo (00:18, pelo `lume-run`, nada no boot); o banco ficou com 7293 bytes desde então, e depois de um reboot e de um jogo de GBA continuou com 7293 bytes (só o índice foi lido e atualizado): os shaders vieram do cartão, nenhum recompilado. **Falta:** o tempo até o primeiro quadro frio contra quente (com os shaders do RetroArch, 7 KB, o efeito é pequeno; medir com o PPSSPP e o N64, que compilam mais) e a prova no R36S.
  - Código e testes prontos (worktree `gpu-4.12`), falta a prova no aparelho: as variáveis saem de um só lugar, o `lume-session` (ancestral da interface, do `lume-run` e de todo jogo, ports glibc incluídos), só com `export`, sem nada no caminho do boot; modo banco com 1 parte e teto de 64M (justificativas em `docs/gpu/shader-cache.md`); o `lume-run` cria `/storage/.cache/mesa` no primeiro jogo (o Mesa só cria o último componente); o cache do PPSSPP já fica no cartão (`ROMS/saves/psp/ppsspp/PSP/SYSTEM/CACHE`), nada a corrigir. Teste: `tests/unit/test_shader_cache_env.py` e `gameenv` do `lume-run`. Aberto no aparelho: o banco no exFAT (recuo: voltar ao modo de vários arquivos) e o custo da compactação ao encher.
- [ ] 4.13 Pré-compilação sob demanda (D14, no estilo Steam Deck): reexecutar no aparelho o corpus GLES da 4.2 e os pipelines da 4.11 (R36S) pelo driver real para encher o cache da 4.12; disparo sob demanda (pelo menu do sistema, depois de trocar o Mesa ou o core) ou com o console parado e carregando, nunca no boot, com progresso e cancelamento; o reexecutor fica fora da imagem até o placar mostrar ganho. Verificação: testes de unidade do disparo e do cancelamento; no aparelho, percentil 99 do tempo de quadro no primeiro minuto e tempo até o primeiro quadro, cache frio contra pré-compilado, pelo placar.
- [ ] 4.14 Quadro sem cópia (D15, aprovada em 2026-12-06): medir quanto custa hoje, por quadro, o envio do quadro desenhado na CPU para a GPU (`glTexSubImage` e o tiling do `lima`/`panfrost`) nos cores que desenham em software; depois, como variantes A/B: (a) o quadro direto numa camada (plane) do controlador de tela, com a escala do DE2 (A33) ou do VOP (RK3326), sem a GPU, nos cores 2D; (b) o quadro escrito num buffer que a GPU lê sem cópia (dma-buf importado ou buffer mapeado). Só entra o que passar pelo portão da spec `system-performance` (ganho acima do ruído e energia sem piora), sem leitura da GPU pela CPU no caminho. Verificação: custo do envio medido e anotado aqui por console e classe; resultado de cada variante no `docs/benchmark/<console>.md`.
- [ ] 4.15 Trabalho na GPU dentro dos emuladores, só no R36S (D15, aprovada em 2026-12-06): medir as opções do PPSSPP em Vulkan que levam trabalho da CPU para a GPU (decodificação e escala de texturas por compute) e testar o vídeo do N64 por compute (parallel-RDP) no PanVK, com a conformidade da 4.6 como referência; entra por perfil de sistema só o que ganhar no placar sem gastar mais energia. O GA36 fica de fora (a Mali-400 não tem compute). Verificação: resultado por opção no `docs/benchmark/r36s.md` e, se aceito, a opção no perfil do sistema.

## 5. CPU e sistema (spec `system-performance`, D11)

- [x] 5.1 Dynarec e JIT: `lume bench dynarec` confere, para cada core pesado e o PPSSPP, a opção ativa, o símbolo do recompilador no binário e a linha do log do core. Verificação: testes de unidade com logs e binários falsos; a conferência real na J1 e na J2.
- [ ] 5.2 Builds `_lume` com as flags do processador para os cores pesados que ainda não têm (P-10, P-114), mais a variante com LTO de cada `_lume`, medida contra a sem LTO. Verificação: `test_aports.py` (flags por arquitetura, sufixo `_lume`, LTO só na variante), `tests/cores/load_cores.sh`.
  - Código no branch (2026-12-05): nenhum core pesado estava sem `_lume`; entraram as 19 variantes `libretro-<core>-lto-lume` (`-flto=auto`, só armv7 e aarch64, build falha se não houver bytecode LTO), com testes no `test_aports.py` e no `test_cores_lume.py` e a lista `LTO_CORES` no `load_cores.sh`. **Aberto:** o `load_cores.sh` depende do build (5.6); o PPSSPP standalone sem nome `_lume` e sem build sem flags para comparar (decisão do usuário); o build completo compilaria as 19 variantes (proposta: marcar `_lume_test_only=1`, como na 4.5, para só a 5.6 compilar).
- [x] 5.3 `mimalloc` para A/B: aport de teste fora da imagem e a opção do runner que o pré-carrega só durante o `lume bench run`. Verificação: `test_aports.py`, teste do shell do runner (pré-carrega só com a opção, nunca no uso normal).
  - 2026-12-07: o mesmo pré-carregamento no frontend do RetroArch (`frontends/retroarch`, teste em `test_retroarch_cfg.py`) e a variante `preload` do `tuning_ab.py` (`67cf70e`, `63ca742`). **A/B no GA36 (arcade, o 1º jogo da família que ainda bate no teto da CPU):** jogo #2 `fbneo` 79,5% / 80,1% sem e 79,5% com; jogo #5 `mame2003_plus` 95,4% / 95,4% sem e 95,3% com: **recusado** nos dois, sem ganho acima do ruído (o pré-carregamento confirmado no log do frontend). Leitura: esses cores alocam na carga do jogo, não por quadro.
- [x] 5.4 Escalonamento pelo `lume-powerctl`: campos novos nos perfis (afinidade da thread do emulador, afinidade dos IRQs, serviços de fundo fora do núcleo do jogo, `uclamp`, ajustes do `schedutil`), aplicados ao entrar no jogo e desfeitos ao sair; o controlador continua sendo o único a mudar clocks. Verificação: testes do `lume-powerctl` (aplica, desfaz, perfil sem os campos igual a antes) e `docs/` dos perfis.
- [x] 5.5 Kernel: fragmentos de configuração numerados para A/B (modo de preempção, `HZ`, algoritmo e tamanho do zram, mitigações), cada um como variante separada. Verificação: testes do `lume_tool` de fragmentos (variante aplicada só quando pedida) e o tempo de boot medido junto na 5.10.
  - Feita em 2026-12-05 sobre as variantes de kernel que já existiam (`kernel/variants/<board>/NN-*/kernel.config`, `lume build --console X kernel --variant NN-nome`): GA36 7 variantes, R36S 8 (preempção, HZ, backend zstd/lzo-rle do zram, sem mitigações); build padrão inalterado (teste), compilação em `.cache/kbuild-variant/<arch>/` com módulos próprios. Linha de comando não serve (`CMDLINE_FORCE=y`). O algoritmo e o tamanho do zram vêm de um arquivo opcional no cartão, `ROMS/system/lume/zram.conf`; sem ele, lz4 e 50%. Pendente fora do nó: `lume clean` não limpa `.cache/kbuild-variant/`.
- [ ] 5.11 Recompiladores desligados no build (aprovada em 2026-12-06): o `libretro-picodrive` no armv7 (o `ARCH=armv7` do APKBUILD não liga o `use_sh2drc`; 32X e Sega CD do GA36 sem o dynarec do SH-2) e o `libretro-gpsp` nos dois consoles (o Makefile `unix` só liga o `HAVE_DYNAREC` no x86; GBA no interpretador). Builds `_lume` com o recompilador, conferidos pelo `lume bench dynarec` (5.1) e medidos pelo portão da spec `system-performance` (5.10). Verificação: `test_aports.py` (opção do recompilador por arquitetura), símbolo do recompilador no `.so` e, no aparelho, a linha do log do core.
  - **GA36 (2026-12-06):** builds `armv7` feitos (`picodrive_lume`/`_lto_lume` r2, `gpsp_lume`/`_lto_lume` r1), copiados para a camada em RAM do console; `lume bench dynarec` com tudo `ok` (a tabela do `gpsp` e do `pcsx_rearmed` passou a usar a opção do recompilador, `gpsp_drc`/`pcsx_rearmed_drc`, que no fonte só existe com o recompilador compilado; os nomes de função somem no strip, `a0643bf`). **`gpsp_lume` e `gpsp_lto_lume` caem ao abrir o jogo (exit 139, SIGSEGV)**, logo depois de o vídeo subir; o build tem `-DHAVE_DYNAREC -DMMAP_JIT_CACHE -DARM_ARCH -marm` (C e o `arm_stub.S`), as flags do `platform=rpi2` oficial, e não tem TEXTREL. Investigação aberta: rodar o core com `gdb` no GA36 (ou no `lume vm` não serve: x86) para achar a instrução; suspeitas: o cache JIT mapeado longe do `.so` (o ARM só salta ±32 MB e o `validate_addr_offset` aceita 2 GB), o `-fstack-clash-protection`/PIE do Alpine, ou o musl. O `gpsp` da imagem segue (GBA a 100% no interpretador, 873 MHz): o ganho do recompilador no GBA seria de energia.
  - **Mesmo resultado no `picodrive_lume`/`_lto_lume` r2 (32X, exit 139).** O isolamento, com o RetroArch rodado direto no console pelo `core-try.sh` (caminho do jogo só no console): o `picodrive` da imagem roda; o `picodrive_lume` r1 **sem** recompilador também cai, no 32X e no Mega Drive; o `gpsp_lume` r0, sem recompilador, também cai no GBA. **Correção:** esses `_lume` **rodavam** em 2026-11-20 (comparação de cores do `docs/tuning/ga36.md`: `picodrive_lume` no Mega Drive e `gpsp_lume` no GBA, 1 de 1 a 100%), e o `picodrive_lume` r1 testado hoje é o mesmo arquivo de 20/11. Logo é **regressão do sistema**, e **anterior a esta change**: o `picodrive_lume` r1 também cai com o RetroArch r121 e na imagem `20261203-132631` (kernel de 2026-11-06, Mesa do Alpine; GA36 voltado pelo `lume push` e devolvido depois), ou seja, algo entre 2026-11-20 e 2026-12-03 derruba esses dois cores, enquanto os `_lume` da imagem (snes9x2005_plus, genesis_plus_gx, pcsx_rearmed) rodam; as dependências do `.so` são só a libc. Nota: o `tuning_ab.py` com comparação de cores regrava a seção de cores a partir do `out/tuning/<console>-cores.jsonl` da árvore em que roda; numa worktree ele apagou as linhas antigas (restauradas, não entraram no commit). **Causa achada (2026-12-07, `gdbserver` do Alpine no GA36 + `gdb` armv7 no container do build):** a falha é no RetroArch, num `strlcpy` com origem nula chamado pelo `command_get_status` (`GET_STATUS`): ele copia o `core_info->system_id` sem testar, e um core sem o `.info` em `libretro_info_path` (`/usr/share/lume/libretro-info`, que só tem os cores da imagem; os pacotes de teste instalam o deles em `/usr/share/libretro/info`) tem `system_id` nulo. O `lume-logd` pede o status a cada amostra (patch 0004), por isso o jogo caía segundos depois de abrir; em novembro esses cores rodavam porque o pedido ainda não existia durante o jogo. Nada a ver com o recompilador nem com o build `_lume`. Correção: patch `0019-status-without-system-id` do RetroArch (cai para o nome da biblioteca do core), testado na série inteira e em `test_retroarch_patches.py` (`7f1300d`). Falta: build do RetroArch, push e o A/B da 5.11 de novo.
  - **A/B no GA36 com o 0019 (build `20261207-000747`, 2026-12-07, 1º jogo, A,B,A):** **32X** `picodrive` 23,2 FPS, 38,7% a 1200 MHz → `picodrive_lume` e `_lto_lume` **55,1 FPS, 100,4% a 912 MHz** (o 32X passa a rodar no GA36, P-118); **GBA** `gpsp` 55,1 FPS, 100,4% a 874 MHz → `gpsp_lume` 100,4% a **600 MHz**, `_lto_lume` a 602 MHz (a mesma velocidade com 31% menos clock). Linhas em `docs/tuning/ga36.md`. **Decisão (portão da spec):** o `picodrive_lume` e o `gpsp_lume` viram o core padrão do 32X e do GBA nos dois consoles (`systems.json`, `rootfs/packages.txt`, `ADOPTED`), com os upstream como alternativos; o LTO não mostrou ganho além do `_lume` e fica fora. **Imagem do GA36 com eles (`20261207-004934`, boot 326):** o roteiro `tests/device/scripts/open-close-32x-gba-lume.toml` abre o 1º jogo de 32X e de GBA pelo launcher, confere o core carregado (`picodrive_lume`, `gpsp_lume`) e o `game OK ... exit=0`: passou. O cartão tinha uma escolha de core do sistema GBA (`ROMS/system/lume/systems/gba.toml`, `core = "gpsp"`), que vale mais que o padrão do catálogo; trocada para `gpsp_lume` a pedido do usuário. **Falta:** a prova no R36S (aarch64 já compilado) e a linha do log (o upstream não imprime nada sobre o recompilador; a prova fica no símbolo e no A/B).
- [ ] 5.6 Build das 5.2 a 5.5 e dos pacotes de teste da 4.5 (vigia de temperatura). Verificação: builds sem erro, `load_cores.sh` passando, slots dentro do teto.
- [ ] 5.7 Clocks (D12): com o inventário da J0, o ponto de 408 MHz da GPU do GA36 com o regulador declarado e o `CONFIG_DEVFREQ_THERMAL`, o devfreq de DRAM do RK3326 (DMC) e o P-23 no A33, só com tensões da tabela validada pela fábrica. A CPU fica no máximo seguro de hoje (1200 MHz no GA36, 1296 MHz no R36S): o overclock (P-130) saiu da change em 2026-12-07, por decisão do usuário, e volta numa change própria. Verificação: testes do DTS e da configuração (pontos, tensões, zonas térmicas ligadas) e a prova de 30 min de carga na 5.10.
- [ ] 5.8 PGO: perfis gravados nos trechos do placar e builds `_lume` com PGO dos cores pesados. Verificação: `test_aports.py` (perfil fixado por hash, build reproduzível).
  - **Experimento no GA36 (2026-12-07, `fbneo`):** build instrumentado (`-fprofile-generate`, flags `_lume`, -O2) no container armv7, treinado nos jogos de arcade #1 a #3 pela ferramenta de A/B (o perfil gravado no cartão: 1142 `.gcda`, 1,3 MB comprimido), e o build com `-fprofile-use -fprofile-partial-training -fprofile-correction`. **A/B (A,B,A, 120 s):** jogo #1 `fbneo` 72,7% / 72,8% → `fbneo_lume` (controle, mesmas flags sem perfil) 71,1% → **PGO 78,6%**; jogo #2 79,6% / 80,3% → 78,5% → **PGO 82,5%**. Ganho acima do ruído e vindo do perfil (o controle não ganha). **Ressalva:** os dois jogos estavam no treino; nenhum jogo de `fbneo` fora do treino no conjunto de teste para confirmar. As outras otimizações no mesmo arcade (flags, LTO, `mimalloc`) não ganharam nada. **Falta:** a variante `-pgo-lume` no gerador `cores-lume` com o perfil fixado por hash, a confirmação fora do treino e o `mame2003_plus`.
  - **Fluxo reproduzível (2026-12-07):** o perfil daquele experimento foi recusado pelo build oficial (`coverage-mismatch`: as CFLAGS do `abuild`, `-Os` e as proteções, mudam o código medido). O treino agora sai do gerador: `libretro-<core>-pgogen-lume` (pacote de teste, as flags de todo `_lume` mais os contadores, perfil gravado no cartão em `/storage/.lume-test/pgo/<core>` com nomes relativos), `lume cores-lume --pack-profile` (empacota em `aports/_pgo`, reproduzível) e `libretro-<core>-pgo-lume` (o build com o perfil, aceito sem divergência). **A/B do build oficial (`fbneo`, GA36, 120 s, A,B,A):** jogo #1 73,7% / 73,8% → controle `fbneo_lume` 71,4% → **PGO 78,9% (+7%)**; jogo #2 79,7% / 78,3% → controle 78,3% → **PGO 80,9% (+2%, perto do ruído de 1,4 p.p.)**. Os dois jogos estiveram no treino. Falta: o `mame2003_plus` (pacote de treino pronto) e a decisão de adoção.
- [ ] 5.9 Emulação em várias threads (P-131 no arcade, threads do PPSSPP), conferida pelo replay de entrada do `lume-evrec` (mesmo resultado com e sem threads). Verificação: testes de unidade da opção e o replay sem diferença.
- [ ] 5.12 Libc dos cores pesados (D11 passo 9): A/B de duas saídas contra o `_lume` atual: (1) as rotinas otimizadas da ARM (`optimized-routines`, MIT/Apache, com crédito) ligadas estaticamente numa variante `_lume`; (2) o core sobre a base glibc (`lume-glibc`). Soma ao `mimalloc` da 5.3. Verificação: `test_aports.py` (variante e licença), símbolos das rotinas no `.so`, e o A/B pelo portão na 5.10.
- [ ] 5.13 Ritmo de quadros e latência por sistema (D11 passo 10, P-93), para as classes com gargalo `sync` da 2.6: tamanho da swapchain, hard GPU sync, frame delay automático, vídeo em thread, resampler de áudio mais leve que o `sinc` e latência de áudio; entra no `lume-retroarch-cfg` por sistema só o que passar. Verificação: testes do `lume-retroarch-cfg` (chaves por sistema) e, no placar, quadro perdido e percentil 99 do tempo de quadro com e sem.
  - **FBNeo standalone contra o core libretro (GA36, 2026-12-07, experimento):** o frontend SDL2 do mesmo fonte (fork libretro, `-O2` e as flags `_lume`, sem a saída OpenGL; o `%hs` dos `printf`, que a musl recusa e deixava vazio o caminho das ROMs, trocado por `%s`), medido por contadores no próprio laço (quadros emulados e desenhados por segundo), sessão parada. **Jogo #2:** 46,4 quadros emulados/s de 57,44 (**80,9%**, o libretro faz 79,6-80,3%) desenhando só **17-19 quadros/s** (o libretro desenha todos). **Jogo #1:** **100%** (60/60) desenhando **26-38 quadros/s** (o libretro: 72,7%, desenhando todos). **Leitura:** o RetroArch não custa nada mensurável; a diferença é o pulo de quadros automático do standalone (guiado pelo áudio): no jogo #1, cujo desenho é caro, pular metade dos desenhos dá a velocidade cheia; no #2 o gargalo é a CPU emulada e nem pulando dois terços ele ganha. O mesmo efeito existe no core libretro (opção de pulo de quadros do `fbneo`), a medir como variante por sistema, com a escolha do usuário (velocidade certa com menos quadros contra câmera lenta com todos). Sem ganho de desempenho, o standalone não entra.
- [x] 5.14 `lume bench threads` (D16): durante o trecho, carga por núcleo e por thread (`/proc/<pid>/task/*/stat`), no formato da 1.1; e o inventário das opções de thread de cada core pesado e do PPSSPP (vídeo, áudio, renderização, decodificação), em `docs/benchmark/threads.md`, sem nome de jogo. Verificação: testes de unidade com um `/proc` falso (thread que some, núcleo parado) e o inventário conferido contra o fonte dos cores.
  - Feita (2026-12-06, `cf8d7ea`): `src/lume_tool/bench_threads.py`, 10 testes (`/proc` falso: thread que some, que nasce, núcleo parado, nome com parênteses; registro sem nomes; o inventário confere com o que a imagem configura), `docs/benchmark/threads.md` gerado de `THREAD_OPTIONS` (lidos nos fontes fixados: pcsx_rearmed, mupen64plus_next, parallel_n64, PPSSPP 1.20.4; fbneo e mame2003_plus sem opção de thread). **No GA36** (PPSSPP, primeiro jogo de PSP, 10 s): núcleos 44,5 / 28,8 / 38,5 / 25,8%; `EmuThread` 74,9% de um núcleo, a thread principal (vídeo) 41,3%, áudio do SDL 9,7%, SAS 0,5%, os 8 trabalhadores do PPSSPP parados. Leitura: a emulação ocupa ~3/4 de um núcleo e o resto fica livre, o ponto de partida da 5.15 e da 5.16.
- [ ] 5.15 Ligar as opções de thread que já existem (D16): vídeo, áudio e IO fora da thread do emulador e as opções da 5.14, por sistema no `lume-retroarch-cfg` e nas opções dos cores, com a afinidade da 5.4 separando a thread do emulador. Verificação: testes da configuração por sistema; no aparelho, carga por núcleo antes e depois (5.14) e o replay do `lume-evrec` sem diferença; o A/B na 5.10.
- [ ] 5.16 CPU e GPU emuladas em threads separadas (D16, como o modo de dois núcleos do Dolphin): nos cores de PSP e N64 em que o upstream já tem o caminho ou em que um patch `_lume` pequeno o abre, a GPU emulada numa thread própria com fila de comandos. Verificação: `test_aports.py` (patch numerado, sufixo `_lume`), replay do `lume-evrec` sem diferença de imagem e som, e o A/B na 5.10.
- [ ] 5.17 Núcleos ociosos em sono profundo (D16): com o jogo em um ou dois núcleos, os outros no estado ocioso mais fundo (cpuidle) ou fora do ar (hotplug), por um campo novo dos perfis do `lume-powerctl`, aplicado ao entrar no jogo e desfeito ao sair, para dar folga térmica ao núcleo ocupado manter o clock máximo seguro sem baixar. Verificação: testes do `lume-powerctl` (aplica, desfaz, perfil sem o campo igual a antes); no aparelho, os núcleos voltam ao sair do jogo e o evento fica no `events.log`; o A/B na 5.10.
- [ ] 5.10 J3 e J4, A/B de cada item das 5.2 a 5.9, das 5.12 a 5.17 e da carga de fundo (`logd` ligado e desligado) pelo portão da spec `system-performance`: ganho acima do ruído, energia medida e registrada (não bloqueia; a mais vai para a P-137), 30 min sem travar nos pontos de clock; o que passa entra na imagem pelos perfis ou pelos pacotes. Verificação: resultado e decisão de cada item no `docs/benchmark/<console>.md` e em `docs/tuning/<console>.md`.

## 6. Integração

- [ ] 6.1 J5, placar final dos dois consoles com tudo o que foi aceito: cada classe com média geométrica original/Lume acima do ruído, clocks justos, as linhas à parte e os fatores explicados; ver se o critério (b) foi atingido e registrar o que falta como pendência nova. Verificação: `docs/benchmark/ga36.md` e `docs/benchmark/r36s.md` com o veredito por classe; validado com ROMs de teste do usuário.

## Propostas da onda 2 (esperam a aprovação do usuário)

Achados dos subagentes de 2026-12-04; nada disso foi feito. Cada uma vira nó do grafo só com o
ok do usuário (modelo incluído).

- **1.7 (aprovada em 2026-12-06, virou a tarefa 1.7; texto original):** ligar o tracefs nos kernels dos consoles para o
  coletor da 1.2: `CONFIG_FTRACE=y` e `CONFIG_ENABLE_DEFAULT_TRACERS=y` (eventos de trace, sem o
  traçador de funções) em `board/ga36/kernel.config` e `board/r36s/kernel.config`; build do
  kernel e prova de que o tempo de boot e o tamanho do kernel não sobem além do ruído (P-58).
  Bloqueia a J1 e a J2. Pode ir junto o `CONFIG_UCLAMP_TASK=y` que a 5.4 pede (hoje fica para a
  5.5).
- **4.11 (aprovada em 2026-12-06, virou a tarefa 4.11; texto original):** aport do Fossilize (camada `VK_LAYER_fossilize` fora da imagem, e
  `fossilize-replay`/`fossilize-convert-db` no container do PC). Sem ele, o corpus da 4.2 só pega
  GLES no R36S, a 4.1 não reexecuta pipelines Vulkan, e os `.foz` (que guardam o nome do
  programa) não podem ser limpos para entrar no corpus.
- **5.11 (aprovada em 2026-12-06, virou a tarefa 5.11; texto original):** recompilador desligado no build: o `libretro-picodrive` no armv7
  (o `ARCH=armv7` do APKBUILD não liga o `use_sh2drc` do Makefile; 32X e Sega CD do GA36 sem o
  dynarec do SH-2) e o `libretro-gpsp` nos dois consoles (o Makefile `unix` só liga o
  `HAVE_DYNAREC` no x86; GBA no interpretador). Build `_lume` com o recompilador, medido pelo
  portão da spec `system-performance`. Entra na fila de prioridades da 2.6.
- **5.12 (aprovada em 2026-12-06, virou a tarefa 5.12; texto original):**
  biblioteca C nos cores pesados. O `memcpy`/`memset`/`memmove`/`strlen` do musl no ARM são
  genéricos (sem NEON) e o `malloc` é lento; emuladores copiam memória o tempo todo (framebuffer,
  áudio, DMA). A/B de duas saídas contra o `_lume` atual: (1) as rotinas otimizadas da ARM
  (`optimized-routines`, licença MIT/Apache) ligadas estaticamente nos builds `_lume`, como
  variante; (2) o core rodando sobre a base glibc que já existe (`lume-glibc`). Soma ao mimalloc
  da 5.3 (que só cobre o `malloc`). Medida pelo portão da spec `system-performance` (5.10).
- **5.13 (aprovada em 2026-12-06, virou a tarefa 5.13; texto original):** frame
  pacing e latência por sistema (P-93), para as classes com gargalo `sync` da 2.6: tamanho da
  swapchain, hard GPU sync, frame delay automático, vídeo em thread (os 4 núcleos do A7),
  resampler de áudio mais leve que o `sinc` e latência de áudio; cada ajuste pelo placar (quadro
  perdido e percentil 99 do tempo de quadro) e pela energia, entrando no `lume-retroarch-cfg` por
  sistema só o que passar.
- **Direção do usuário (2026-12-06):** extrair o máximo de desempenho em jogo pelo caminho (b):
  cada jogo sobe clock só onde falta (perfis e aprendizado por jogo no cartão), bateria continua
  prioridade fora disso; o que faz o mesmo trabalho com menos ciclos (recompiladores, biblioteca
  C, driver da GPU, LTO/PGO) entra sem essa restrição. Prioridade recomendada (espera o ok): 1.7
  (sem tracefs não há placar) e 5.11 (recompiladores do gpsp e do picodrive).
- **Notas para a 5.5:** `CONFIG_UCLAMP_TASK=y` nos dois fragmentos (a 5.4 já tem as chaves
  `uclamp_min`/`uclamp_max`); o armv7 não tem `CGROUP_SCHED` nem `CPUSETS` (a afinidade da 5.4
  usa `sched_setaffinity` e funciona sem eles).
- **Notas para a 5.10:** a chave `game_cpus` da 5.4 fixa a thread principal do processo raiz do
  jogo: certo no RetroArch, errado no PPSSPP (thread de emulação separada) e nos ports por
  script; conferir o `taskset -p` do busybox da imagem.

## Workflow follow-up

- Arquivar a change depois do veredito da 6.1 e das revisões do usuário.
- Remover a worktree `out/worktrees/lume-gpu` depois do merge do branch, com o ok do usuário.
