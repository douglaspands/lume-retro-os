# Proposal

## Why

O usuário pediu (2026-12-13) o Doom no RetroArch nos dois consoles. Hoje o Lume só abre Doom
pelo port Doom Engines (GZDoom glibc), que é só aarch64 e não existe no GA36. O core libretro
`prboom` roda Doom, Doom II, Final Doom e o Freedoom em software, é leve (o EmuELEC de fábrica
do GA36 já o trazia como alternativo do Doom, `docs/referencia/ga36-emuelec/cores-fabrica.md`)
e deixa os WADs do usuário com o mesmo launcher, saves e atalhos dos outros sistemas. O Alpine
não empacota o `prboom`, então ele precisa de um aport do projeto.

## What Changes

- Aport local `libretro-prboom` (commit fixo do `libretro/libretro-prboom`, build padrão do
  upstream) e o build `libretro-prboom-lume` com as flags de CPU de cada console, gerado pelo
  `lume cores-lume` como os outros cores; a variante LTO nasce junto, fora da imagem.
- Sistema novo `doom` no catálogo (`systems.json`): pasta `roms/doom/`, extensão `.wad`, core
  padrão `prboom_lume` e alternativo `prboom`, sem BIOS do usuário. Os dois pacotes entram na
  imagem dos três alvos.
- O arquivo de dados do motor, `prboom.wad` (do próprio repositório do core, GPL), entra como
  arquivo de fábrica em `bios/` pelo `bios-seed` do `persist`, sem o usuário copiar nada.
- Cor do sistema nos temas (o vermelho do logo do DOOM; o logo só no cartão), `LEIA-ME.txt` e `docs/CATALOG.md`.
- Freedoom (Phase 1 e Phase 2, licença BSD) no conjunto local de jogos livres
  (`var/roms_default/doom/`, fora do git) para as provas e para o `release --roms`.
- Provas nos dois consoles: abre pelo launcher, roda em velocidade cheia, Fn+Start fecha.

Fora do escopo: PWADs com dependências (arquivos `.deh`, listas de carga), outros motores
(`dsda-doom`, P-124), Heretic/Hexen, música MIDI de alta qualidade (soundfont) e o GZDoom, que
continua como port.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisito novo do sistema Doom (pasta, extensão, core padrão e alternativo,
  arquivo de dados do motor semeado em `bios/`). Entra como requisito ADDED para não disputar
  os requisitos "Estrutura de pastas" e "Sistemas e cores incluídos", que a change
  `psp-n64-portmaster`, ainda aberta, modifica.

## Impact

- `aports/libretro-prboom/` (novo), `aports/libretro-prboom-lume/` e
  `aports/libretro-prboom-lto-lume/` (gerados), `src/lume_tool/cores_lume.py` (CORES, ADOPTED,
  UPSTREAM_ALSO_IN_IMAGE), `rootfs/packages.txt`.
- `aports/lume-games/files/usr/share/lume/systems.json`, o semeador de `bios/`
  (`/usr/share/lume/bios-seed/`), temas em `aports/lume-launcher-data/`, `LEIA-ME.txt`.
- Testes: `tests/unit/test_catalog.py`, um teste de imagem como o `test_stella_in_image.py`,
  `src/lume_tool/testdata.py` (sistema sem ROM gerada), testes do `cores_lume`, um roteiro
  `tests/device/scripts/open-close-doom.toml`.
- Builds de pacotes armv7 e aarch64 (CPU) e fragmentos dos dois consoles; o slot de jogos
  cresce pouco (o core tem ~1 MB e o `prboom.wad` ~0,1 MB).
- Docs: `docs/CATALOG.md`, `docs/PENDENCIAS.md` (P-24 cita o `prboom` como candidato).
