# Proposal

## Why

O usuário pediu (2026-12-26) o Neo Geo Pocket e o Neo Geo Pocket Color, com o core Beetle NeoPop, e a
possibilidade de ligar dois consoles pelo `lume-link` nele e nos sistemas recém-incluídos: WonderSwan, MSX
e ColecoVision, onde for possível.

O core abre os dois modelos e não pede BIOS. Nenhum dos quatro sistemas faz partida entre consoles hoje.

## What Changes

- Aport local `libretro-mednafen-ngp` (commit fixo do `libretro/beetle-ngp-libretro`, patches numerados) e os
  builds `_lume` e `_lto_lume`. O A/B escolhe **um** build, e só ele entra na imagem.
- Dois sistemas novos, nos dois consoles, com controle, saves, cor nos temas, `LEIA-ME.txt` e catálogo: `ngp`
  (Neo Geo Pocket; `ngp`, `zip` e `7z`) e `ngpc` (Neo Geo Pocket Color; `ngc`, `ngpc`, `npc`, `zip` e `7z`).
- **Partida entre dois consoles pelo `lume-link`**, por sistema:

| Sistema | Como | Cada console tem |
|---|---|---|
| Neo Geo Pocket | cabo link, feito por patch (o core só tem funções vazias) | o seu jogo, a sua tela e o seu save |
| WonderSwan | cabo link; o core já o emula, falta ligá-lo ao RetroArch do Lume | o seu jogo, a sua tela e o seu save |
| MSX e ColecoVision | dois controles, com os dois consoles rodando o mesmo jogo em passo | a mesma tela; jogador 1 e jogador 2 |

- Cada modo só entra no catálogo depois de provado nos dois consoles. Um que não chegue à velocidade cheia
  fica desligado e vira pendência; o resto da change segue.

Fora do escopo: o cabo entre o Neo Geo Pocket Color e o Dreamcast, o core RACE (só se o Beetle não chegar à
velocidade cheia), mais de dois consoles, cabo serial do MSX e telas novas no launcher.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisitos novos do Neo Geo Pocket e da partida entre dois consoles nos quatro sistemas.
  Entram como ADDED. A spec `lume-link` ainda está na change dela, então a partida fica aqui.

## Impact

- **Pacotes:** `aports/libretro-mednafen-ngp/` e os gerados; patches novos em `libretro-mednafen-wswan` e
  `libretro-bluemsx`; `src/lume_tool/cores_lume.py`; `rootfs/packages.txt`.
- **Catálogo e dados:** `systems.json` (sistema e modos `link`), `leiame.py`, `testdata.py`.
- **RetroArch e launcher:** opções de fábrica do `Beetle NeoPop`; cor nos temas. O convite usa as telas
  que já existem.
- **Testes e documentos:** testes em C dos patches, roteiros em `tests/device/`, `docs/LUME-LINK.md`,
  `docs/CATALOG.md` e `docs/PENDENCIAS.md` (P-24).
- **Ordem:** o sistema novo vem primeiro. As partidas do WonderSwan, do MSX e do ColecoVision esperam o
  build escolhido na `wonderswan-core` e o fim das provas da `msx-core`.
