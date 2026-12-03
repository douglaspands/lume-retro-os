# Proposal

## Why

O Lume roda hoje 17 sistemas, todos de 2D ou do PlayStation; o usuário quer os dois sistemas 3D
que o R36S aguenta (PSP e Nintendo 64, decisão de 2026-12-02 na P-18) e o catálogo do PortMaster
(P-56), que é feito de binários glibc e por isso não roda no Alpine (musl). As duas pendências
estão decididas e conferidas (versões, kernels, ports de prova), e são independentes do console
na fase de código: dá para implementar e testar tudo no PC e deixar as medições para uma janela
de aparelho.

## What Changes

- **PSP e Nintendo 64 no catálogo** dos dois consoles, com o **R36S como alvo oficial**: os
  cores vão para os dois (a regra "mesmos cores nos três alvos" continua) e ficam no GA36 mesmo
  com desempenho baixo. Sem marca de experimental no catálogo nem na tela (decisões do
  usuário, 2026-12-02).
  - PSP: **PPSSPP standalone** (PPSSPPSDL, SDL2 com KMSDRM, como o dArkOS) nos dois consoles,
    aberto por um runner declarativo, com um `ppsspp.ini` de fábrica de desempenho máximo para
    todos os jogos (decisões do usuário, 2026-12-02). O core libretro do PSP chegou a ser feito
    e saiu: no GA36 ele cai ou trava nos jogos de teste, e o standalone roda.
  - Nintendo 64, **um core por console** (decisão do usuário, 2026-12-02): `mupen64plus_next` (GLideN64, visual melhor) no R36S e `parallel_n64` com o renderizador **Glide64** no GA36 (o mupen ficou em ~15 fps no Mali-400; o Glide64 medido mais leve que o Rice, GLES2, sem
    ParaLLEl-RDP), dynarec por arquitetura; opções de fábrica 320x240, RSP HLE. O
    `mupen64plus_next` (GLideN64) saiu (decisão do usuário, 2026-12-02).
  - Só o build `_lume` de cada core (decisão do usuário, 2026-12-02), com os mesmos argumentos
    de otimização dos outros cores `_lume` (as flags da CPU de cada console); sem o build
    upstream na imagem nem a comparação da P-114 para esses dois cores.
- **Ambiente glibc para os ports do PortMaster**, pela forma de menor custo de hardware
  (decisão do usuário de 2026-12-02): o **carregador glibc no lugar**, escolhido
  automaticamente pelo carregador do binário. Uma base só de bibliotecas (glibc ≥ 2.35,
  `libstdc++`, SDL2 com KMSDRM, Mesa com `lima`/`panfrost` sem LLVM, ALSA) num squashfs por
  arquitetura, montada só enquanto um port glibc roda, por um ajudante privilegiado de
  comportamento fixo (`lume-glibc`) num namespace de montagem só do port; os scripts continuam
  usando o shell e as ferramentas do Lume; os runtimes do PortMaster (Godot `frt_*`, Mono,
  Weston) montados sob demanda; o port roda como `game`, no mesmo cgroup do jogo, e o Fn+Start
  continua encerrando tudo. Nada no boot, nada parado.
- **`port-run` passa a abrir ports glibc** pela base (hoje sai com o código 3 e um aviso);
  o aviso fica só quando a base falta ou a arquitetura do port não serve ao console.
- **`device_info.txt` declara a glibc da base** (`CFW_GLIBC`), para o app do PortMaster mostrar
  os ports que pedem `min_glibc`.
- **Ports de prova**: Apotris (base mínima, os dois consoles) e Starcatcher (runtime Godot, só
  R36S).
- Fora desta change: o mupen64plus standalone (o N64 fica nos cores do RetroArch), o core
  libretro do PSP, ParaLLEl-RDP (exige Vulkan), RetroArch glibc para ports que trazem core libretro
  glibc (o `2048`), os perfis de energia do R36S (P-108), a imagem com a ROMS dentro (P-135).

## Capabilities

### New Capabilities
- `glibc-ports`: o ambiente glibc dos ports do PortMaster: a base fixada por arquitetura, onde
  ela fica, como o ajudante entra no namespace e monta a base e os runtimes, as garantias de
  isolamento (somente leitura, mesmo cgroup, usuário `game`) e o que acontece sem base ou com a
  arquitetura errada.

### Modified Capabilities
- `game-library`: os sistemas PSP e Nintendo 64 entram na lista de pastas e nos sistemas
  incluídos.
- `game-runners`: o runner de ports passa a abrir ports glibc pela base do `glibc-ports`, com o
  mesmo encerramento pelo Fn+Start; o runner do PPSSPP standalone entra nos runners incluídos.
- `system-image`: o slot da base glibc de cada console fica na `BOOT` sem ser montado no boot,
  fora da soma de 448 MiB do sistema, com teto próprio de 128 MiB.

## Impact

- **Aports novos ou mudados:** `ppsspp-standalone` (novo, com o FFmpeg estático próprio e as
  flags da CPU), `libretro-parallel-n64` e `libretro-mupen64plus-next` com os `-lume` (só estes
  vão para a imagem), `lume-glibc` (ajudante e base), `lume-saves`/`port-run`, `lume-games`
  (runner `ppsspp` e o `ppsspp-run`). Saem `libretro-ppsspp`, `libretro-ppsspp-lume`, o
  `PPSSPP.opt` de fábrica e a semeadura de `bios/PPSSPP`.
- **Catálogo e ferramentas:** `aports/lume-games/files/usr/share/lume/systems.json`,
  `src/lume_tool/catalog.py`, `docs/CATALOG.md`, `test_catalog.py`, `test_playlists.sh`,
  `tests/cores/load_cores.sh`.
- **Launcher:** nada muda; N64 e PSP entram no Dock pelo catálogo, como os outros sistemas.
- **Imagem:** os cores novos e o PPSSPP standalone entram no slot `runtime`; a base glibc vai num slot próprio da
  `BOOT`, fora do limite de 448 MiB; RetroArch já tem GLES/EGL/KMS (`--enable-opengles`).
- **Energia:** a classe `heavy` do `ga36.conf` já cobre `n64` e `psp`.
- **Aparelho:** nada provado nesta fase; as medições (R36S oficial, GA36 só para as opções de fábrica) e os
  ports de prova ficam numa janela J1/J2 no fim.
