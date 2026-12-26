# Estabilidade da ligação USB com o PC

## Why

A ligação USB dos consoles com o PC está caindo, e o usuário percebe isso desde a `fast-boot`. Em 2026-12-26 o
PC registrou 243 desconexões do GA36 numa porta de um hub, e o USB do R36S parou de responder e só voltou com um
reinício. Sem uma ligação confiável não dá para instalar builds, copiar jogos nem jogar a dois pelo cabo.

As medições mostram **dois problemas diferentes**, que a change trata separados:

- **R36S:** o controlador USB travou com o resto do sistema funcionando. Trocar de porta e de cabo não resolveu;
  reiniciar, sim. É um defeito do sistema (kernel ou serviço), não do cabo.
- **GA36:** quedas repetidas com erro de sinal no PC. Pode ser cabo, porta, hub ou o próprio console; ainda não
  foi separado.

## What Changes

- Uma ferramenta de teste que junta numa linha do tempo só o que o PC e o console registram do USB, com o estado
  do controlador no momento da falha.
- Procura da causa em cada console, com testes curtos que mudam uma coisa por vez.
- Revisão do que a `fast-boot` e a `lume-link` mudaram e que chega ao USB, com comparação de builds só se a falha
  se repetir no build atual.
- Correção na origem: patch de kernel ou mudança no `lume-usb`, conforme a causa.
- O console passa a se recuperar sozinho de um USB travado, sem reiniciar, e registra o que aconteceu.
- `docs/` ganha uma página curta de diagnóstico: como saber se é o cabo, a porta ou o console.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `usb-otg`: a ligação com o PC se mantém parada e com tráfego, volta sozinha depois de travar, e cada falha fica
  registrada.

## Impact

- `aports/lume-usb` (o `usb-gadget`), `kernel/patches/` (dwc2, musb ou os PHYs, se a causa estiver lá),
  `tests/device/`, `tests/unit/` e `docs/`.
- Divide o `usb-gadget` com a `lume-link`: a recuperação não pode interromper uma partida pelo cabo nem a troca de
  papel da porta.
- Nada novo no caminho do boot.
- Fora do escopo: a falta de 5 V da OTG do GA36 (P-54) e o despertar pelo cabo (P-134).
