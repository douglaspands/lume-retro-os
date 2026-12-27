# Proposal

## Why

O usuário pediu (2026-12-26) o Tamagotchi com o core TamaLIBretro, que emula o aparelho original (P1), e
quer também as outras gerações, se for possível.

É possível: o `tamagotchi-libretro` abre do P1 aos modelos coloridos atuais. Mas é um core novo e, em parte,
experimental, sem nenhuma medição em consoles como os nossos. O TamaLIBretro é simples e conhecido, mas não
grava o progresso: ao fechar o jogo sem um save state, o bichinho se perde.

## What Changes

- Sistema novo `tamagotchi`: pasta `roms/tamagotchi/`, nos dois consoles, com controle, cor nos temas,
  `LEIA-ME.txt` e catálogo.
- **Dois candidatos, um core na imagem:**

| Core | Abre | Situação |
|---|---|---|
| TamaLIBretro (GPLv2) | P1 | ponto de partida, escolhido pelo usuário |
| `tamagotchi-libretro` (GPLv3) | P1, P2, Angel e outros clássicos, Tama-Go, Connection V3, iD, iD L, P's, 4U, m!x, Meets/On, Smart, Pix, Paradise e My Lab | avaliado nesta change; o autor chama vários de experimentais |

- Os dois são compilados e medidos nos dois consoles. Se o segundo passar no P1 e nos clássicos, ele entra no
  lugar do primeiro, com a lista dos modelos aprovados. Se não, entra o TamaLIBretro. **O usuário decide** com
  a tabela na mão.
- **O bichinho não se perde:** o progresso é gravado sozinho, e o jogo volta de onde parou.
- **O bichinho vive pelo relógio do console** (usuário, 2026-12-27): ao voltar, ele passou pelo tempo em que o
  jogo ficou fechado. Com a hora do console perdida, o jogo avisa e não abre até alguém acertá-la.

Fora do escopo: o Tamagotchi Uni (o firmware é cifrado por aparelho), a visita entre dois consoles pelo
`lume-link`, câmera, NFC de cartões e o aplicativo de celular.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `game-library`: requisitos novos do Tamagotchi (pasta, core, controle, progresso e tempo), como ADDED.

## Impact

- **Pacotes:** `aports/libretro-tamalibretro/` e `aports/libretro-tamagotchi/` (o segundo tem uma parte em
  Rust); só o escolhido em `rootfs/packages.txt`.
- **Catálogo e dados:** `systems.json`, `leiame.py`, `testdata.py`, cor nos temas; nenhuma tela nova.
- **Testes e documentos:** roteiro em `tests/device/`, `docs/CATALOG.md`, `docs/tuning/` e a P-24.
- **Ordem:** depois da `neogeo-pocket-core`, que usa os mesmos arquivos e consoles.
