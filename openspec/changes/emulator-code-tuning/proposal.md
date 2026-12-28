# Otimização no código dos emuladores de PSP, Super Nintendo (Super FX) e N64

## Why

As opções desses emuladores já foram medidas uma a uma (`docs/tuning/`, change arquivada `psp-n64-portmaster`) e os jogos pesados continuam abaixo da velocidade cheia. O próximo ganho só pode vir do código do emulador. O usuário pediu (2026-12-28) uma análise exploratória para "ganhar frames", com jogos de referência para avaliar o ganho.

## What Changes

- Perfil de cada emulador nos consoles, com os jogos de referência, para saber onde o tempo é gasto.
- Patches numerados no PPSSPP, no `snes9x2005_plus_lume` e no `parallel_n64_lume`, cada um com o ganho medido e a imagem e o som conferidos.
- Um patch que não ganha acima do ruído, ou que muda o resultado do jogo, fica fora, com o motivo no relatório.
- Nenhuma opção de fábrica muda, e nenhum emulador é trocado.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `core-tuning`: passa a cobrir a otimização no código do emulador, com a prova de que o jogo continua igual.

## Impact

- `aports/ppsspp-standalone`, `aports/_lume_patches/libretro-snes9x2005-plus`, `aports/_lume_patches/libretro-parallel-n64` e os aports `_lume` gerados deles.
- `docs/tuning/r36s.md`, `docs/tuning/ga36.md`, e em `docs/PENDENCIAS.md` o P-147 (PSP no R36S) e o P-114.
- As partidas entre consoles do N64 dependem de o core dar o mesmo resultado nas duas arquiteturas, e os save states existentes precisam continuar abrindo.
