# Proposal

## Why

As partidas do `lume-link` são provadas hoje com o Link Pong, que só tem duas teclas e não mostra como o atraso é sentido, ou com jogos de terceiros adaptados. Falta um jogo nosso, pequeno, gostoso de jogar de dois e que sirva de caso de teste multiplayer repetível: mesma partida, mesmas medidas, com e sem defeitos na ligação.

Pedido do usuário (2026-12-24): um tênis em LÖVE só para dois consoles, com a câmera sempre atrás do próprio jogador, "simples para ficar pronto rápido, mas que virasse um case de teste multiplayer". A busca não achou um pronto que servisse.

## What Changes

- Jogo novo **Lume Tennis** (LÖVE 11.5, 640x480), 1 contra 1, um jogador por console, aberto pelo convite do launcher como qualquer jogo LÖVE. Não muda o launcher, o `lume-run` nem o `lume-link`.
- Cada console desenha a quadra de trás do próprio jogador.
- Três golpes (forte, efeito e lob), mira pelo direcional, saque, regras de tênis simplificadas e partida curta de 3 games ganhos.
- Os dois consoles simulam a mesma partida e conferem o estado um do outro; uma linha na tela mostra as medidas da ligação.
- Modo automático e arquivo de resultado, para o teste rodar sem ninguém nos consoles.
- O tênis entra em `tests/device/link_love.py` como jogo de teste, com cenários de ligação boa, atraso, perda e corte pelo proxy do PC, que já simula os três.
- Desenhos próprios, feitos por código: nenhuma imagem, som ou nome de terceiros.

**Fora do escopo:** jogar sozinho contra a máquina, duplas, 3 ou 4 consoles, escolha de personagem ou de quadra, música, voltar a uma partida depois de a ligação cair, e levar o jogo dentro da imagem do sistema (ele vai para o cartão, em `roms/love`).

## Capabilities

### New Capabilities

- `lume-tennis`: o jogo de tênis de dois consoles: câmera, golpes, regras, comportamento da partida em rede e as medidas que ele dá como caso de teste multiplayer.

### Modified Capabilities

Nenhuma.

## Impact

- **Código novo:** `tests/device/love/tennis/` (o jogo), testes em `tests/unit/`.
- **Código alterado:** `tests/device/link_love.py` (jogo novo e cenários com defeitos na ligação), `tests/device/link_love_invite.py` (o tênis numa partida pelo convite) e os testes de unidade deles.
- **Documentação:** `docs/LUME-LINK.md`, "Partida de jogos LÖVE".
- **Dependências:** nenhuma nova. O LÖVE 11.5 e o LuaSocket já estão na imagem; no PC, a lógica é testada com o `luajit` instalado.
- **Consoles:** nenhum build nem instalação de sistema; só a cópia de um arquivo `.love` para cada cartão.
