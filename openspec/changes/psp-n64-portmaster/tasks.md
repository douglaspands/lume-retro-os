# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor e o vigia
`cache/tmp/tempwatch.py 300 85`), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Outras changes ativas no branch `feature/launcher-adjustments`: `launcher-adjustments` (pausada
pelo usuário em 2026-12-02; nenhum nó dela roda junto).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 2.1 | — | — | AG | opus | 1 |
| 2.2 | — | — | AG | opus | 1 |
| 2.3 | — | — | AG | opus | 1 |
| 3.1 | — | — | AG | opus | 1 |
| 3.2 | — | — | AG | opus | 1 |
| 3.3 | — | — | AG | opus | 1 |
| 2.4 | — | — | AG | opus | 2 |
| 2.5 | 2.1 | — | AG | opus | 2 |
| 3.4 | 3.2, 3.3 | — | AG | opus | 2 |
| 2.6 | 2.1, 2.2, 2.3, 2.4, 2.5 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 3 |
| 3.5 | 3.1, 3.2, 3.3, 3.4, 2.6 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 4 |
| 4.1 | 2.6, 3.5 | GA36, CPU | PR | — | 5 |
| 2.7 | 2.6 | CPU, ARCH:armv7, ARCH:aarch64 | AG | opus (aprovado 2026-12-02) | 5 |
| 2.8 | 2.4 | USUARIO (aprovação do protótipo) | AG | opus (aprovado 2026-12-02) | 5 |
| 2.9 | — | — | PR | — | 8 |
| 2.10 | 2.9 | — | PR | — | 8 |
| 2.11 | 2.10 | — | PR | — | 8 |
| 2.12 | 2.11 | CPU, ARCH:armv7, ARCH:aarch64, GA36 | PR | — | 9 |
| 2.13 | 2.10 | — | PR | — | 9 |
| 2.14 | — | — | AG | opus (a aprovar) | 10 |
| 2.15 | 2.14 | CPU, ARCH:aarch64 | PR | — | 11 |
| 2.16 | 2.13 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 12 |
| 4.2 | 4.1, 2.12 | GA36, USUARIO | PR | — | 10 |
| 4.3 | 4.1, 2.12, 2.15 | R36S, USUARIO | PR | — | 12 |

PSP no PPSSPP standalone (design D9, decisão do usuário de 2026-12-02): os nós 2.9 a 2.12 entram,
feitos pelo agente principal em sequência, sem subagentes; a 2.7 fica absorvida pela 2.9 (o
mesmo FFmpeg vai no aport do standalone) e a 4.2/4.3 passam a depender da 2.12.

Modelos aprovados pelo usuário em 2026-12-02: todos os nós AG em opus ("opus aprovado"), com subagentes em paralelo por onda. A onda 1 (2.1, 2.2, 2.3, 3.1, 3.2, 3.3) está liberada. Onda 2 (2.4, 2.5, 3.4) aprovada pelo usuário em 2026-12-02, opus, em paralelo; as ondas seguintes ainda são mostradas antes de começar, como manda a regra.

Os nós 1.1 (campo `experimental_archs`), 1.2 (protótipo da marca) e 1.3 (marca no `lume-ui`)
saíram em 2026-12-02 por decisão do usuário ("tirar tudo, inclusive o campo"): sem marca de
experimental. 1.1 e 1.2 já estavam feitos e foram revertidos (design D2).

```
cores      2.4 ──────────────────────┐
           2.1 ── 2.5 ───────────────┤
           2.2 ──────────────────────┤
           2.3 ──────────────────────┴─ 2.6 (build) ──┐
glibc      3.1 ───────────────────────────────────────┤
           3.2 ──┬── 3.4 ─────────────────────────────┴─ 3.5 (base + prova qemu) ── 4.1 (GA36) ── 4.2 / 4.3
           3.3 ──┘
caminho crítico: 3.3 → 3.4 → 3.5 → 4.1 → 4.2
```

**Ondas:** 1 = 2.1, 2.2, 2.3, 3.1, 3.2, 3.3 (subagentes em paralelo, cada um na sua worktree
`out/worktrees/<nó>`); 2 = 2.4, 2.5, 3.4; 3 = 2.6 (build); 4 = 3.5 (build); 5 = 4.1; 6 = 2.7
(FFmpeg enxuto do PPSSPP, com o build); 7 = 4.2 e 4.3. Merges um por vez, cada um
seguido da suíte de unidade e das suítes de shell.

**Janelas de aparelho:** 4.1 (GA36 no cabo, sem o usuário: build, push, provas automáticas por
`lume dev`); J1 = 4.2 (GA36 com o usuário: medir N64 e PSP e o Apotris); J2 = 4.3
(R36S com o usuário: medições oficiais de N64 e PSP, Apotris e Starcatcher).

## 1. Catálogo e marca de experimental

Seção removida em 2026-12-02 por decisão do usuário (sem marca de experimental; ver o grafo).

## 2. Cores de PSP e N64

- [x] 2.1 `aports/libretro-ppsspp`: subir para a tag estável mais nova que compila com o `ffmpeg6` do Alpine, `arch="armv7 aarch64 x86_64"` (`-marm` no armv7), assets (fontes e `flash0`) instalados em `/usr/share/lume/bios-seed/PPSSPP/`; par `libretro-ppsspp-lume` com as flags da CPU (P-114); `.opt` de fábrica em `lume-retroarch-cfg` (1x, frameskip automático, `skip buffer effects`, `lazy texture caching`, spline/bezier baixa). Verificação: `tests/unit/test_aports.py` (arch, flags, sha512, `.opt` válido).
- [x] 2.2 `aports/libretro-mupen64plus-next` e `-lume`: feita, retirada e **trazida de volta** no mesmo dia (2026-12-02) a pedido do usuário para comparar: visual melhor, mas ~15 fps no GA36 (GPU no máximo) contra 60 do `parallel_n64` + Glide64; decisão do usuário: **um core por console**, o `mupen64plus_next` no R36S pelo `core_by_arch` (aarch64), o `parallel_n64` no GA36; o `.opt` de fábrica leve dele voltou; medir no R36S na J2.
- [x] 2.3 `aports/libretro-parallel-n64` e `-lume`: sem ParaLLEl-RDP, dynarec por arquitetura e `-marm` no armv7; `.opt` de fábrica com o renderizador Rice (decisão do usuário, 2026-12-02), **trocado pelo Glide64** no mesmo dia, a pedido do usuário depois da medição no GA36 (D1: Rice ~53 fps e 161 faltas de áudio em 10 s, Glide64 e glN64 em 60 fps com 16; gargalo sempre na CPU, nunca na GPU; Mario "metalizado" no Rice). Verificação: `test_aports.py`.
- [x] 2.4 Sistemas `n64` e `psp` no catálogo: nomes, pastas, extensões (`z64 n64 v64 zip`; `iso cso pbp chd`), cores `ppsspp_lume` e `parallel_n64_lume` (só o build `_lume`, D1; sem alternativo), `screen_aspect` `4:3` no N64, sem marca de experimental; pastas novas no initramfs/boot (`make_folders` pelo catálogo), `LEIA-ME.txt` (en/pt/es), `rootfs/packages.txt` só com os pacotes `-lume` desses dois (o upstream fica fora da imagem e dos builds dos consoles), a classe `heavy` conferida no `ga36.conf`, `tests/cores/load_cores.sh` e `tests/playlists/test_playlists.sh` com os dois sistemas. Verificação: `test_catalog.py`, `test_playlists.sh`, `test_same_cores_on_both_consoles_for_now`.
- [x] 2.5 Semear os assets do PPSSPP (depende da 2.1): copiar de `/usr/share/lume/bios-seed/PPSSPP/` para `ROMS/bios/PPSSPP/` só o que falta, sem sobrescrever, pelo mecanismo de semeadura de fábrica que já existe. Verificação: teste do shell com uma pasta falsa (cria, não sobrescreve, idempotente).
- [x] 2.6 Build dos cores nas duas arquiteturas (`lume build --console ga36` e `--console r36s` dos aports das 2.1 a 2.4; RetroArch não muda), com o vigia de temperatura; `tests/cores/load_cores.sh` carrega cada `.so` novo; medir o slot `runtime` contra o teto de 448 MiB (se passar, os cores novos vão para slots `core-*`, P-80). Verificação: builds sem erro, `load_cores.sh` passando, tamanhos anotados aqui.
  - 2026-12-02: builds `20261202-112753` (GA36) e `20261202-113506` (R36S), sem erro depois do `!fhs` do `lume-glibc` (o abuild recusa `/opt`). PPSSPP 37 min no armv7 (sem cache) e 21 min no aarch64 (com ccache); `parallel_n64` 9 e 7 min. Slots GA36: base 47,9, runtime 311,1, lume 3,3 = 362,3 MiB; R36S: base 56,7, runtime 319,2, lume 3,5 = 379,4 MiB (teto 448). O `base` cresceu ~19 MiB pelas bibliotecas do `ffmpeg6` que o PPSSPP puxa (codecs que ele não usa: x264, x265, aom, rav1e, libvpx...). `load_cores.sh` por qemu: 14/14 no armv7 e 14/14 no aarch64, `ppsspp_lume` e `parallel_n64_lume` inclusive. GA36 recebeu o build pelo `lume push` (boot 293, frontend em 22 s) e os jogos de teste de N64 e PSP pelo `lume dev roms push`.

- [ ] 2.7 (**absorvida pela 2.9** em 2026-12-02: o core libretro do PSP saiu pela D9 e o mesmo FFmpeg vai no aport do standalone; a cena de vídeo com som continua na J1) FFmpeg enxuto do PPSSPP (pedido do usuário, 2026-12-02; **adiantada** pelo usuário no mesmo dia, porque a 4.1 achou o PSP quebrado com o `ffmpeg6` do sistema: o GTA para no primeiro quadro de MPEG decodificado pelo FFmpeg, tela preta e saída só à força; o God of War cai com SIGSEGV logo depois de carregar os módulos de áudio e vídeo; nem o interpretador IR, nem os buffer effects, nem pilha de 8 MiB mudaram isso): o `ffmpeg6` do Alpine põe ~19 MiB no slot `base` (x264, x265, aom, rav1e, libvpx, dav1d e outros que o PPSSPP não usa). Compilar no aport `libretro-ppsspp` (e, pelo gerador, no `-lume`) um FFmpeg estático só com os decodificadores e demuxers que o PPSSPP usa (vídeo H.264 e MPEG-4 dos PMF/MPEG, áudio AAC, MP3, ATRAC3 e ATRAC3+; sem codificadores, rede, dispositivos nem filtros), por um patch ou pela opção de FFmpeg próprio do upstream; tirar o `ffmpeg6-dev` das dependências. Verificação: `test_aports.py` (sem `ffmpeg6` em depends/makedepends, lista de decodificadores), build das duas arquiteturas, `load_cores.sh`, o slot `base` de volta perto dos 28,9 MiB (GA36) e, na J1, uma cena de vídeo com som de cada jogo de PSP do conjunto de teste.

- [ ] 2.8 N64 e PSP na interface e nos temas (pedido do usuário, 2026-12-02): os temas `lume`, `lume-marcas`, `material-dark` e `material-light` (e o `theme-template`) ganham `n64` e `psp` como os outros sistemas (cores do bloco `[systems.*]` e ícone próprio ou livre, sem logotipo de fabricante no tema `lume`; no `lume-marcas` o logo só pela pasta de ícones do usuário, como os outros), textos do launcher en/pt/es se faltarem; protótipo (`docs/lume-launcher/prototipo/`) com o Dock e a lista dos dois sistemas e a régua a 640x480 numa seção do `docs/lume-launcher/design-das-telas.md` antes do código; depois o `lume-ui`/`lume-launcher-data`. Verificação: testes do `lume-ui` e dos temas (todo sistema do catálogo tem entrada em cada tema), régua igual à do protótipo, aprovação do usuário no navegador (anotar a data); J1.
  - 2026-12-02: protótipo **aprovado pelo usuário** (cores como propostas: N64 com o vermelho do NES/GB, PSP com o azul do PS1); `[systems.n64]`/`[systems.psp]` nos temas Lume e Lume Marcas (Material e o modelo usam as cores gerais), teste `test_lume_theme_system_colors.py` (todo sistema do catálogo em cada tema), régua de 192 telas; `lume-ui` sem mudança (não tem lista fixa de sistemas). Falta só conferir no aparelho (J1).

- [x] 2.9 Aport `ppsspp-standalone` (D9): release 1.20.4, o FFmpeg estático da 2.7, as flags da CPU do `_lume`, `USING_EGL=OFF`, sem Vulkan, `arch="armv7 aarch64 x86_64"`, o patch `0001-sdl-opaque-alpha-before-swap`, binário e `assets/` em `/usr/lib/ppsspp-standalone/`; o aport de teste (sem patch, só armv7/aarch64) vira o definitivo. Verificação: `test_aports.py` (arch, flags, FFmpeg próprio sem `ffmpeg6`, patch e sha512 na ordem), `test_aports` do abuild.
- [x] 2.10 Runner e integração (D9): `runners.d/ppsspp.toml` (`kind native`, `quit sigterm`), `/usr/libexec/lume/ppsspp-run` (persona arkos, `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1`, memory stick na ROMS com os saves de PSP do cartão, semeadura do `ppsspp.ini` de fábrica só se faltar, `exec` em tela cheia), o `ppsspp.ini` de fábrica de desempenho máximo, o sistema `psp` com `core` nulo e `emulators` `[{"runner": "ppsspp"}]`, `rootfs/packages.txt` com o `ppsspp-standalone`. Verificação: testes do shell do `ppsspp-run` com um binário falso (semeia, não sobrescreve, ambiente, argumentos), `test_catalog.py`, testes dos runners.
- [x] 2.11 Tirar o core libretro do PSP (D9): os aports `libretro-ppsspp` e `libretro-ppsspp-lume`, o `PPSSPP.opt` de fábrica, a semeadura de `bios/PPSSPP` (2.5), as entradas do `cores_lume`, `load_cores.sh` e dos testes. Verificação: a suíte de unidade e as de shell passando, nenhum `ppsspp_lume` no repositório fora do histórico.
- [x] 2.12 Build do `ppsspp-standalone` e dos pacotes mudados nas duas arquiteturas (vigia de temperatura), `lume push` no GA36 e prova automática: um jogo de PSP abre pelo launcher, a imagem aparece (captura apagada em seguida), Fn+Start encerra. Verificação: eventos anotados aqui, sem nome de jogo.
  - 2026-12-02/03: GA36 (boots 301 a 304) e R36S (boots 306 a 309): os jogos de PSP abrem pelo launcher no standalone, a imagem aparece, os botões seguem a posição (confirmado pelo usuário), o perfil `heavy` entra pelo sistema `psp`. Padrão de fábrica final: buffer effects ligados, pulo automático até 2, filtro automático, leituras de volta da GPU ligadas (o patch de vídeo `0002` antigo saiu a pedido do usuário).
- [ ] 2.13 Fn+B abre o menu do PPSSPP (D9, pedido do usuário, 2026-12-02): forma de ação nova `pad:<BTN_*>` (o botão do controle virtual, tocado pelo `lume-input` também com a persona ligada) no validador do catálogo (`catalog.action_error`), no `lume-core` (`ActionForm::parse`) e no protocolo do `lume-input` (`tap` de um botão da persona, hoje recusado); o runner `ppsspp` declara `app_menu = "pad:BTN_MODE"` (o guide do console, pelo código da placa: o `emit()` do `lume-input` o entrega como o guide da persona, `BTN_TRIGGER_HAPPY5`, que o PPSSPP lê como `NKCODE_HOME`, a pausa). Verificação: testes do catálogo, do `lume-core` e do `lume-input` (o toque do guide com a persona ligada, a recusa de teclas do teclado continua), e no GA36 o Fn+B abre e fecha o menu do PPSSPP.
- [x] 2.14 Vulkan no R36S para o PPSSPP (pedido do usuário, 2026-12-02; trazido da P-136): o R36S ganha o `vulkan-loader` e o `mesa-vulkan-panfrost` do Alpine (PanVK, Mali-G31 Bifrost v7) no `board/r36s/hw-packages.txt` e nomeados no `rootfs/slots.toml` (slot `runtime`); o GA36 não muda (Mali-400 sem Vulkan). O `ppsspp-standalone` compila com `VULKAN=ON` no aarch64 (e no x86_64, se não custar nada), com o OpenGL ES como padrão de fábrica: o usuário troca o backend pelo menu do PPSSPP (Fn+B, Configurações > Gráficos > Backend) e volta pelo mesmo caminho; o armv7 fica sem Vulkan. Se o PanVK exigir a variável de ambiente que libera arquiteturas não conformes, o `ppsspp-run` a exporta só no R36S. Verificação: `test_aports.py` (flags por arquitetura), testes das listas de pacotes e dos slots, `ppsspp-run` com os testes de shell.
- [ ] 2.15 Build do R36S (Mesa do projeto da `lume-gpu` 3.1: o PanVK no `mesa-vulkan-panfrost` do `aports/mesa`, com o patch `lume-gpu-0001` da tela; `ppsspp-standalone` com Vulkan) e prova na J2 (4.3): `vulkaninfo --summary` no R36S, o PPSSPP abre o jogo em Vulkan e em GLES, e o A/B dos dois backends nos jogos de PSP de teste (FPS pelo HUD do Lume, velocidade, estabilidade de 30 min).
  - **Prova (2026-12-12/13, R36S, build `20261212-151733`, Mesa `26.1.6-r101`):** `vulkaninfo --summary`: `Mali-G31 MC1`, `DRIVER_ID_MESA_PANVK`, Mesa 26.1.6 (ver `lume-gpu` 3.3); o PPSSPP abre em Vulkan (`libvulkan_panfrost` mapeado) e em GLES (backend forçado por um boot, sem threads de render do Vulkan), `exit=0` nos dois. **A/B** (`python -m lume_tool.ppsspp_bench --games 1,2,3 --backends gl,vulkan --rounds 2`, aquecimento 60 s, janela 30 s, CPU 1296 MHz): PSP #1 26,2/25,9 contra 25,6/25,5 fps, PSP #2 59,0, PSP #3 29,9/30,0. **Esse A/B não vale (achado em 2026-12-13):** o `ppsspp-run` grava o `GraphicsBackend` da placa a cada abertura (Vulkan no R36S), por cima do que o banco escreveu, e o `libvulkan` mapeado não prova o backend (o PPSSPP o abre sempre para testar): os dois lados rodaram Vulkan. O `ppsspp_bench` foi corrigido (cópia do `ppsspp-run` sem a linha, montada na RAM durante o banco; o backend que desenhou vem da thread `VulkanRenderMan`) e o A/B será refeito. **Estabilidade:** PSP #1 em Vulkan por 30 min (`cache/tmp/r36s-psp-30min.toml`), vivo a cada minuto, `exit=0`, nenhuma falha nem reset da GPU no `dmesg`.
  - 2026-12-03: o PanVK do Alpine só aceita a Mali-G31 com `PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1` e não achava a tela ("Vulkan couldn't find any displays": `wsi_device_init` recebia -1); um aport só do PanVK (a versão do Mesa da imagem, o patch que entrega o dispositivo KMS da tela, como o v3dv; na `lume-gpu` 3.1 o patch virou o `lume-gpu-0001` do `aports/mesa` e o aport saiu) resolve: o `vulkaninfo` mostra o painel 640x480. A/B pelo `lume_tool.ppsspp_bench` (sem pular quadros, 90 s de aquecimento, 30 s de medida): jogo pesado de teste, GLES 15,1 fps (desenho 77% de um núcleo) contra Vulkan 25,1 fps (8%); jogo leve 51,1 contra 52,5. Sem queda nem volta ao GLES. Vulkan virou o padrão do R36S (o `ppsspp-run` grava o backend de cada console a cada abertura). Falta o usuário conferir a imagem em Vulkan e a estabilidade longa.
- [ ] 2.16 Save state do Lume no PPSSPP standalone, com o comportamento dos cores do RetroArch (pedido do usuário, 2026-12-03): Fn+R1, Fn+L1, Fn+◀▶, a linha de slot e os itens de estado do menu do Lume, os avisos com data e imagem. (a) `lume-input`: o teclado "Lume Keys", criado e removido com a persona, recebe os toques de tecla dos runners enquanto ela está ligada (a persona não tem teclas); (b) PPSSPP, patch `0002-lume-state-slots`: no boot grava em `LUME_STATE_INFO` os caminhos do estado e da imagem do jogo (`{slot}`) e o número de slots, e antes de salvar ou carregar lê o slot de `LUME_STATE_SLOT`; (c) `lume-run`: slots "externos" para um runner que salva e carrega por tecla ou botão, com os dois arquivos na pasta de execução, o slot escrito no lugar dos passos do RetroArch, o salvar e o carregar pela ação do runner; (d) runner `ppsspp`: `save_state = key:KEY_F2`, `load_state = key:KEY_F4`, o `controls.ini` de fábrica com F2 e F4 do teclado, e o `ppsspp-run` completando um `controls.ini` antigo. Verificação: testes do `lume-input` (o toque vai para o teclado com a persona), do `lume-run` (slots externos), do catálogo, do aport e do `ppsspp-run`; no console, Fn+R1 salva no slot atual com o aviso e a imagem, Fn+◀▶ troca o slot, Fn+L1 carrega.
  - 2026-12-03, R36S boot 309, sem o usuário: `tests/device/scripts/psp-save-state.toml` passa nos 11 passos (o PPSSPP anuncia os arquivos, Fn+R1 grava o slot 1 com a miniatura, Fn+▶ e Fn+R1 gravam o slot 2 e o arquivo de slot diz 2, Fn+◀ e Fn+L1 carregam o slot 1 e o jogo segue rodando); o `evlog` do kernel mostra F2 e F4 no "Lume Keys". Falta o usuário ver os avisos e a linha de slot do menu do Lume.

## 3. Ambiente glibc dos ports (forma 2, D0)

- [x] 3.1 Construtor da base (`src/lume_tool/glibc_base.py`, D4): `mmdebstrap` do Debian 12 por snapshot numa data fixa, só bibliotecas (`libc6`, `libstdc++6`, `libsdl2-2.0-0`, `libasound2`, `libdrm2`, `libglvnd`), o Mesa compilado na versão do `aports/mesa` só com `lima` (armhf) ou `panfrost` (arm64) e `kmsro`, sem LLVM; `ld.so.cache` gerado para as pastas da base montada em `/opt/lume-glibc`; `VERSION` com a glibc; manifesto de pacotes; squashfs reproduzível (`-mkfs-time 0 -all-time 0`, zstd). Verificação: testes de unidade do construtor (lista de pacotes, sem `libLLVM`, sem shell/Python, `VERSION`, comandos montados) sem rodar o build.
- [x] 3.2 Slot opcional `glibc` (D5): o manifesto `SLOTS` ganha o slot sem montagem no boot, o build o empacota por console (armhf no GA36, aarch64 no R36S), teto de 128 MiB fora dos 448 MiB, o `lume push` o envia como os outros, o init o ignora; `docs/` do formato dos slots. Verificação: testes do `lume_tool` (manifesto, teto, push), `tests/initramfs/test_storage.sh` (o init não monta o slot).
- [x] 3.3 `lume-glibc` (D6): C estático setuid root no aport `lume-glibc`; `run <pasta do port> -- <comando>`: confere a pasta sob `/storage/roms/ports/`, `unshare(CLONE_NEWNS)` privado, monta o slot (loop, somente leitura) em `/opt/lume-glibc`, liga o carregador em `/lib/ld-linux-*`, o `ld.so.cache` em `/etc/ld.so.cache` e as pastas da base em `/lib/<triplet>` e `/usr/lib/<triplet>`, larga os privilégios para `game` (`setgroups`, `setgid`, `setuid`, `NO_NEW_PRIVS`) e faz `exec`; `runtime <nome>`: monta um runtime da lista fixa só dentro de um namespace aberto por ele; recusas registradas. Verificação: testes no PC com `unshare -rm` (montagens, recusas, queda de privilégios, nada vaza para fora) e `-Wall -Wextra` sem aviso.
- [x] 3.4 `port-run` e a pasta de controle (depende das 3.2 e 3.3): decisão automática pelo carregador do binário; glibc com a arquitetura certa e o slot presente abre por `lume-glibc run`; sem base ou arquitetura errada, o aviso (textos en/pt/es) e a volta ao launcher; `funcs.txt` troca o `$ESUDO mount` dos runtimes pela chamada `lume-glibc runtime`; `device_info.txt` gerado com `CFW_GLIBC` da `VERSION` da base. Verificação: testes do shell do `port-run` com binários falsos (glibc aarch64/armhf, musl, script) e ajudante falso.
- [x] 3.5 Build das bases armhf e arm64 (CPU, vigia de temperatura) e do conjunto de slots; prova sem o console: num container Alpine armv7 e aarch64 por qemu-user, com o slot montado como o ajudante monta, o binário do Apotris resolve todas as bibliotecas na base (`LD_TRACE_LOADED_OBJECTS=1`) e o `bash` musl do mesmo namespace roda; tamanhos medidos contra a meta (~25 a 45 MiB) e o teto. Verificação: saída da prova e tamanhos anotados aqui.
  - 2026-12-02: bases armhf **8,1 MiB** e arm64 **10,4 MiB** (glibc 2.36, Mesa 26.1.6 sem LLVM e sem glvnd, SDL2 2.32.10), bem abaixo da meta e do teto de 128 MiB; manifestos em `rootfs/glibc/`. Corrigido no caminho: os `.deb` apagados pelo `mmdebstrap` (`--skip=cleanup/apt/cache`); o `libegl1` do Debian puxava o Mesa dele com X11/xcb/Wayland (Mesa nosso com `-Dglvnd=disabled`); a base vinha com `lib/` separada e o `lume-glibc` liga tudo de `usr/lib/<triplet>` (base em `/usr` unificado, `check_tree` recusa `lib/` e links quebrados); a etapa de ferramentas do arm64 precisava do `libclc-19`. Prova por qemu (`tests/glibc/base_proof.sh`): `Apotris.armhf` e `Apotris.aarch64` resolvem SDL2, zlib, libc, libm, libdl e libpthread na base, nada faltando nem de fora, `bash` e `busybox` musl rodam: PROOF PASS nos dois. Slots: `glibc-149c77ac6162` (GA36) e `glibc-b5ae971f19b4` (R36S) no build `20261202-122720`; mudar o formato do `SLOTS` exige também o fragmento `kernel` (o initramfs do cartão recusou o slot `glibc` até o `lume build kernel`, voltando ao `SLOTS.old` sem dano). O `lume-glibc` perdia o setuid no `strip` do abuild (`!strip`, commit e82ab44).

## 4. Provas no aparelho

- [ ] 4.1 GA36 no cabo, sem o usuário: build e `lume push`; provas automáticas por `lume dev`: os cores novos carregam no RetroArch do console, o jogo de PSP de exemplo e os de N64 do conjunto de teste privado do usuário (`var/roms_test`, um só jogo de PSP, escolhido pelo usuário) (copiados para o cartão e apagados das capturas, sem nome nem caminho em nenhum registro) abrem e o FPS vai para as métricas, o Apotris abre pela base armhf (captura de tela sem nome de jogo do usuário), Fn+Start encerra cada um, nenhuma montagem da base sobra depois e o boot não mudou de tempo. Verificação: eventos e capturas anotados aqui.
- [ ] 4.2 J1 no GA36 com o usuário: medir N64 e PSP no GA36 (5 minutos por jogo do conjunto de teste, CPU, temperatura e `slow` pelas métricas; no PSP, uma cena de vídeo com som por jogo, que prova o FFmpeg da 2.7) e o Apotris; os dois sistemas ficam no GA36 mesmo com desempenho baixo (decisão do usuário, 2026-12-02), a medição só serve para as opções de fábrica. Verificação: medições anotadas.
- [ ] 4.3 J2 no R36S com o usuário (2026-12-03, sem o usuário: N64 pelo `tuning_ab` — `n64-cores`, 4 jogos, parallel_n64 com Glide64 a 63/10/55/81% contra mupen64plus_next a 51/13/17/45%, o parallel_n64 virou o padrão do R36S a pedido do usuário; `n64-renderers`, 3 jogos, GLideN64 dentro do parallel_n64 empata com o Glide64 no ruído, Rice igual ou pior, glN64 pior; a escolha visual entre Glide64 e GLideN64 fica com o usuário): as mesmas medições como alvo oficial, o Apotris pela base aarch64 e o Starcatcher com o runtime Godot (os cores já vão só no build `_lume`, D1). Verificação: medições e decisões anotadas.

## Workflow follow-up

- Abrir uma P-NN no `docs/PENDENCIAS.md` para conferir o sha256 de cada runtime do PortMaster contra uma lista fixa no `lume-glibc` (os squashfs vêm do cartão, graváveis por `game`, e o kernel os lê como root; aceito por ora, decisão do usuário, 2026-12-02).
- Abrir uma P-NN no `docs/PENDENCIAS.md` (pedido do usuário, 2026-12-02): um aport upstream que não vai para a imagem (só o `-lume` dele, como `libretro-ppsspp` e `libretro-parallel-n64`, e os já adotados snes9x2005-plus, genesis-plus-gx e pcsx-rearmed) continua sendo compilado pelo `build_layer`; falta uma opção do gerador `cores_lume` para tirar o upstream dos builds dos consoles mantendo o `-lume` (o PPSSPP é um build pesado).
- `CFW_GLIBC` para o app do PortMaster (fora do namespace ele vê `0.0.0`): um subcomando `lume-glibc version` quando o app entrar no escopo (3.4).

- Mover a P-18, a P-56 e a parte da P-88 para "Concluídas" no `docs/PENDENCIAS.md` com o nome da change, ao arquivar.
- Arquivar a change depois das janelas J1 e J2.
