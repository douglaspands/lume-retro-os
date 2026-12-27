# Proposal

## Why

A tela dos consoles tem 640x480, e a maioria dos sistemas não cabe nela com uma ampliação exata: alguns pontos
saem mais largos que outros, e o pontilhado de alguns jogos vira manchas em grade. O usuário pediu (2026-12-26)
uma opção no launcher para suavizar os pontos e uma avaliação de onde ela deve sair ligada.

## What Changes

- Linha nova **Suavizar** nas opções do console e do jogo no launcher, com dois valores: **Desligado** e
  **Suave** (o bilinear comum da GPU). O **Nítido**, um terceiro modo, foi medido e removido.
- Valor de fábrica por sistema no catálogo: Suave nos consoles de imagem pequena, Desligado no resto.
- O Doom, que hoje liga o bilinear por uma regra do core, passa a usar a mesma opção, com o mesmo resultado.
- A opção só aparece nos emuladores do RetroArch.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `game-launcher`: a suavização entra nas opções em três camadas.
- `game-runners`: o RetroArch abre o jogo com a suavização efetiva, só naquela execução.

## Impact

- `lume/lume-core` (opções e catálogo), `lume/lume-ui` (linha do menu, textos em inglês, português e espanhol),
  `aports/lume-games` (padrão por sistema), `aports/lume-retroarch-cfg` (a regra do Doom).
- Documentos: `docs/CATALOG.md` e a página do menu do jogo na wiki.
- Não muda os efeitos da `game-integrity-effects`: eles agem na imagem original, antes da ampliação.
- Fora do escopo: N64, que filtra as próprias texturas, e PSP, que não usa o RetroArch.
