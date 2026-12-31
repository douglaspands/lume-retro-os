# Proposal

## Why

O usuário definiu a regra em 2026-12-26: o objetivo não é um visual retrô, e sim a experiência completa do
jogo, e os efeitos que o jogo tirava da tela da época fazem parte dele (`CLAUDE.md`, "Integridade dos
games"). O GBA, o Neo Geo Pocket, o WonderSwan, o MSX e o ColecoVision já têm a mistura de quadros. Outros
sistemas da lista também contavam com a tela: sem ela, o que era transparência aparece como pisca-pisca ou
como uma grade de pontos.

## What Changes

- **Game Gear:** a tela lenta do portátil, ligada de fábrica. A opção do core existe, mas vale para todos os
  sistemas dele (Mega Drive, Master System, SG-1000, Sega CD); ela passa a valer só no Game Gear.
- **Atari 2600:** o core já liga o fósforo da TV nos jogos que a tabela dele conhece. Nos outros, o core
  passa a perceber sozinho o jogo que alterna quadros e liga o efeito.
- **Mega Drive, Sega CD e 32X:** os pontos ou as colunas alternadas que faziam transparência no cabo de
  vídeo da época são juntados. Só esse padrão muda; o resto da imagem continua nítido.
- **Game Boy e Game Boy Color:** a tela lenta do portátil, ligada de fábrica (`gambatte_mix_frames`).
  Em 2026-12-30 o usuário trocou o valor `mix` (metade do quadro anterior, como no GBA) por `lcd_ghosting`
  (D16), com a velocidade medida nos dois consoles (2.10). Estava fora do escopo a pedido do usuário; ele pediu a inclusão em
  2026-12-28: "no emulador de gb e gbc ative o efeito de simulação do ghosting da tela como default".
- **Medição do NES e do Super Nintendo:** quanto os jogos alternam quadros (NES) e quantos usam o modo de
  vídeo de 512 colunas para transparência (Super Nintendo). O número e as fotos decidem com o usuário se
  cada um ganha o efeito; a implementação deles só entra depois dessa decisão.
- Cada efeito tem opção para desligar no menu do core.

Fora do escopo:
- PlayStation, N64, PSP e Doom, que fazem a transparência no próprio aparelho.
- Neo Geo, CPS, PC Engine e Master System: sem fonte confirmada; ficam para outra medição.
- Linhas de varredura, grade de LCD, borrão e cor envelhecida.

## Capabilities

### New Capabilities

- `screen-effects`: os efeitos da tela original que os jogos usavam, quando entram ligados de fábrica, em
  que sistemas, e como são provados.

### Modified Capabilities

(nenhuma)

## Impact

- **Pacotes:** patches numerados em `aports/libretro-genesis-plus-gx/`, `aports/libretro-picodrive/` e
  `aports/libretro-stella/`, com os builds `_lume` e `_lto_lume` regerados. O PGO do `picodrive_lume` precisa
  ser conferido.
- **RetroArch:** opções de fábrica do `Genesis Plus GX`, do `PicoDrive` e do `Stella`.
- **Partida a dois e save state:** o efeito só muda a imagem mostrada; estados e partidas ficam iguais.
- **Testes e documentos:** testes de imagem em C, medidor de quadros no PC, `docs/CATALOG.md`,
  `docs/tuning/`.
- **Ordem:** depois do build com o MSX, o Neo Geo Pocket e o WonderSwan que o usuário vai jogar.
