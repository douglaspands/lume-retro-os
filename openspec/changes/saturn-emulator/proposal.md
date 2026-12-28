# Proposal

## Why

O usuário pediu (2026-12-27) o Sega Saturn: há jogos que só existem bem nele. A prioridade é um grupo de
jogos-alvo (Panzer Dragoon, Daytona USA, NiGHTS into Dreams, Saturn Bomberman e semelhantes), e não o
catálogo inteiro. O pedido vale para os dois consoles, GA36 e R36S.

Agora é viável no R36S: existe um emulador livre (`yabasanshiro-pirry`, GPLv2) ajustado para o mesmo chip,
com uma lista pública em que os jogos-alvo ficam perto da velocidade cheia. No GA36 ninguém mostrou isso
ainda, e as medidas do projeto indicam que será difícil (ver `design.md`).

## What Changes

- **Prova antes de integrar, em cada console.** Primeiro o emulador roda sem integração nenhuma e os
  jogos-alvo são medidos. O resultado decide o que vem depois; os dois consoles andam separados, e um não
  segura o outro.
- **R36S:** emulador standalone `yabasanshiro-pirry`, com desenho pela GPU, aberto por um runner próprio,
  como o PPSSPP no PSP.
- **GA36:** emulador com desenho pela CPU e tradução do processador do Saturn para ARM de 32 bits (JIT),
  porque a GPU dele só tem GLES 2. Dois candidatos medidos, um escolhido.
- **Sistema novo `saturn`** no catálogo: pasta `roms/saturn/`, extensões `chd`, `cue`, `ccd`, `mds` e `m3u`
  (jogos de vários discos).
- **BIOS opcional e escolhida pelo jogo:** há jogos que precisam da original e jogos que não abrem com ela.
  O console decide sozinho.
- **Controle completo:** os seis botões, L e R, e o analógico esquerdo como o controle 3D do Saturn.
- **Atalhos do sistema:** save state, menu do Fn, volume, brilho e saída, como nos outros sistemas.
- **Transparência por pontos do Saturn** entregue como transparência de verdade, ligada de fábrica e com
  opção para desligar (regra "Integridade dos games").
- **Otimização** só do que faltar nos jogos-alvo, sempre com medição antes e depois.

Fora do escopo: velocidade cheia no catálogo inteiro do Saturn, partida entre dois consoles pelo
`lume-link`, RetroAchievements, resolução acima da original e clock de CPU acima do que cada console já
sustenta.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisitos novos do sistema Saturn (pasta, discos, BIOS, controle, saves, desempenho e
  transparência). Entram como ADDED.
- `game-runners`: requisito novo do runner do emulador standalone do Saturn. Entra como ADDED.

## Impact

- **Pacotes:** `aports/yabasanshiro-standalone/` (aarch64) e o pacote do candidato escolhido para o GA36
  (armv7); `rootfs/packages.txt`.
- **Catálogo e dados:** `systems.json`, `runners.d/`, um arquivo de dados com a BIOS por jogo,
  `src/lume_tool/leiame.py`.
- **Launcher:** só a cor do sistema nos temas; nenhuma tela nova.
- **Testes e documentos:** testes de catálogo, runner, pacote e patches; roteiro em `tests/device/`;
  `docs/CATALOG.md`, `docs/tuning/` e `docs/PENDENCIAS.md` (P-24, P-118).
- **Tamanho da imagem:** um emulador a mais em cada console, medido no build.
- **Relação com o 32X:** ele usa os mesmos dois processadores SH-2 e não roda no GA36 (P-118). O que for
  aprendido aqui pode servir para ele, em change própria.
