# Proposal

## Why

O usuário pediu (2026-12-26) o WonderSwan, da Bandai. O Lume não tem esse portátil hoje; ele está entre
os candidatos da P-24. O core do libretro (`beetle-wswan`, GPLv2) abre o WonderSwan e o WonderSwan
Color, e não pede nenhum arquivo de BIOS.

O WonderSwan se joga deitado ou em pé, conforme o jogo. O core como vem do upstream abre tudo deitado:
num jogo em pé, a imagem aparece de lado até o usuário apertar Select.

## What Changes

- Aport local `libretro-mednafen-wswan` (commit fixo do `libretro/beetle-wswan-libretro`, com patch
  numerado) e os builds `_lume` e `_lto_lume` com as flags de CPU de cada console. O A/B escolhe **um**
  build, e só ele entra na imagem.
- Sistema novo `wonderswan` no catálogo, um só para o WonderSwan e o WonderSwan Color: pasta
  `roms/wonderswan/`, extensões `ws`, `wsc`, `zip` e `7z`, nos dois consoles.
- **A tela gira sozinha:** o jogo em pé já abre em pé, com os botões no lugar certo. O Select continua
  girando à mão.
- **Controle completo:** o WonderSwan tem dois direcionais e dois botões. O segundo direcional fica nos
  botões L e R, como no upstream, e também no analógico direito.
- **Save state, saves do cartucho e atalhos** como nos outros sistemas.
- Opções de fábrica escolhidas por medição, cor do sistema nos temas, `LEIA-ME.txt` e `docs/CATALOG.md`.

Fora do escopo: o Pocket Challenge V2 (`.pc2`, outro aparelho, que o mesmo core abre), o WonderWitch, e a
partida entre dois consoles pelo `lume-link` (o core já tem o cabo do WonderSwan; fica para depois).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisitos novos do sistema WonderSwan (pasta, extensões, core, rotação, controle,
  desempenho e saves). Entram como ADDED, como na `msx-core`.

## Impact

- **Pacotes:** `aports/libretro-mednafen-wswan/` (novo) e os gerados `-lume` e `-lto-lume`;
  `src/lume_tool/cores_lume.py`; `rootfs/packages.txt`.
- **Catálogo e dados:** `systems.json`, `src/lume_tool/leiame.py`, `src/lume_tool/testdata.py`.
- **RetroArch:** opções de fábrica do `Beetle WonderSwan` em `aports/lume-retroarch-cfg/`.
- **Launcher:** só a cor nos temas `lume` e `lume-marcas` e nas tabelas do protótipo; nenhuma tela nova.
- **Testes e documentos:** testes de catálogo, de imagem e do patch; roteiro em `tests/device/`;
  `docs/CATALOG.md` e `docs/PENDENCIAS.md` (P-24).
- **Ordem:** depois do build da `msx-core`, que usa os mesmos consoles e arquivos.
