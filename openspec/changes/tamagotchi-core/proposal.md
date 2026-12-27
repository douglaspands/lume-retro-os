# Proposal

## Why

O usuário pediu (2026-12-26) o Tamagotchi com o core TamaLIBretro, que emula o aparelho original (P1). O core é
simples e conhecido, mas não grava o progresso: ao fechar o jogo sem um save state, o bichinho se perde.

As outras gerações, com o core `tamagotchi-libretro`, chegaram a entrar no plano e saíram: **só a primeira geração**
(decisão do usuário, 2026-12-27). Esse core não foi baixado nem medido.

## What Changes

- Sistema novo `tamagotchi`: pasta `roms/tamagotchi/`, nos dois consoles, com controle, cor nos temas,
  `LEIA-ME.txt` e catálogo.
- Core TamaLIBretro (GPLv2), que abre o P1, nos dois consoles.
- **O bichinho não se perde:** o progresso é gravado sozinho, e o jogo volta de onde parou.
- **O bichinho vive pelo relógio do console** (usuário, 2026-12-27): ao voltar, ele passou pelo tempo em que o
  jogo ficou fechado. Com a hora do console perdida, o jogo avisa e não abre até alguém acertá-la.

Fora do escopo: as gerações depois da primeira e a visita entre dois consoles pelo `lume-link`.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisitos novos do Tamagotchi (pasta, core, controle, progresso e tempo), como ADDED.

## Impact

- **Pacotes:** `aports/libretro-tamalibretro/`, em `rootfs/packages.txt`.
- **Catálogo e dados:** `systems.json`, `leiame.py`, `testdata.py`, cor nos temas; nenhuma tela nova.
- **Testes e documentos:** roteiro em `tests/device/`, `docs/CATALOG.md`, `docs/tuning/` e a P-24.
- **Ordem:** depois da `neogeo-pocket-core`, que usa os mesmos arquivos e consoles.
