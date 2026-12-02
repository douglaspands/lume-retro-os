# Proposal

## Why

O Lume roda hoje 17 sistemas, todos de 2D ou do PlayStation; o usuário quer os dois sistemas 3D
que o R36S aguenta (PSP e Nintendo 64, decisão de 2026-12-02 na P-18) e o catálogo do PortMaster
(P-56), que é feito de binários glibc e por isso não roda no Alpine (musl). As duas pendências
estão decididas e conferidas (versões, kernels, ports de prova), e são independentes do console
na fase de código: dá para implementar e testar tudo no PC e deixar as medições para uma janela
de aparelho.

## What Changes

- **PSP e Nintendo 64 no catálogo**, com o **R36S como alvo oficial** e o **GA36 como
  experimental**: os cores vão para os dois consoles (a regra "mesmos cores nos três alvos"
  continua), mas o sistema aparece marcado como experimental no GA36 até a medição decidir se
  fica.
  - PSP: `ppsspp` (libretro, build GLES2), com os assets do PPSSPP em `ROMS/bios/PPSSPP/` e
    opções de fábrica leves (1x, frameskip automático, `lazy texture caching`).
  - Nintendo 64: `mupen64plus_next` (GLideN64; GLES3 e dynarec aarch64 no R36S, GLES2 e dynarec
    ARM no GA36) como padrão, `parallel_n64` (renderizador GLES2, sem ParaLLEl-RDP) como
    alternativo; opções de fábrica 320x240, RSP HLE.
  - Cada core segue a regra do `_lume` (P-114): build do upstream e build com as flags da CPU,
    medidos antes de adotar.
- **Marca "experimental" por arquitetura no catálogo** (campo novo no `systems.json`), validada
  pelo `lume_tool` e mostrada pelo launcher no Dock e na lista de jogos.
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
- Fora desta change: PPSSPP e mupen64plus standalone (só se o core ficar claramente abaixo na
  medição), ParaLLEl-RDP (exige Vulkan), RetroArch glibc para ports que trazem core libretro
  glibc (o `2048`), os perfis de energia do R36S (P-108), a imagem com a ROMS dentro (P-135).

## Capabilities

### New Capabilities
- `glibc-ports`: o ambiente glibc dos ports do PortMaster: a base fixada por arquitetura, onde
  ela fica, como o ajudante entra no namespace e monta a base e os runtimes, as garantias de
  isolamento (somente leitura, mesmo cgroup, usuário `game`) e o que acontece sem base ou com a
  arquitetura errada.

### Modified Capabilities
- `game-library`: os sistemas PSP e Nintendo 64 entram na lista de pastas e nos sistemas
  incluídos; o catálogo ganha a marca de sistema experimental por arquitetura.
- `game-runners`: o runner de ports passa a abrir ports glibc pela base do `glibc-ports`, com o
  mesmo encerramento pelo Fn+Start.
- `game-launcher`: o Dock e a lista de jogos mostram a marca de experimental de um sistema no
  console onde ele é experimental.
- `system-image`: o slot da base glibc de cada console fica na `BOOT` sem ser montado no boot,
  fora da soma de 448 MiB do sistema, com teto próprio de 128 MiB.

## Impact

- **Aports novos ou mudados:** `libretro-ppsspp` (já existe com `arch=""`; versão nova e
  `arch` liberado), `libretro-mupen64plus-next`, `libretro-parallel-n64`, os pares `_lume`,
  `lume-glibc` (ajudante e base), `lume-saves`/`port-run`.
- **Catálogo e ferramentas:** `aports/lume-games/files/usr/share/lume/systems.json`,
  `src/lume_tool/catalog.py`, `docs/CATALOG.md`, `test_catalog.py`, `test_playlists.sh`,
  `tests/cores/load_cores.sh`.
- **Launcher:** `lume-core::catalog` (campo experimental), `lume-ui` (marca no Dock e na lista),
  textos en/pt/es.
- **Imagem:** os cores novos entram no slot `runtime`; a base glibc vai num slot próprio da
  `BOOT`, fora do limite de 448 MiB; RetroArch já tem GLES/EGL/KMS (`--enable-opengles`).
- **Energia:** a classe `heavy` do `ga36.conf` já cobre `n64` e `psp`.
- **Aparelho:** nada provado nesta fase; as medições (R36S oficial, GA36 experimental) e os
  ports de prova ficam numa janela J1/J2 no fim.
