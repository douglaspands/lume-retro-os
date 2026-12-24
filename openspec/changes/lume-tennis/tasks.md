# Tasks

## Grafo de execução

**Recursos exclusivos:** `GA36`, `R36S`, `USUARIO`, `MERGE`. Esta change não usa `CPU`, `ARCH` nem `TREE`: não há build. Outras changes ativas no branch que dividem os consoles: `lume-link`, `launcher-adjustments`, `battery-tracking`, `lume-integration`, `r36s-gpu-wake`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | 1.1 | USUARIO | PR | — | 1 |
| 2.1 | 1.2 | — | AG | opus | 2 |
| 2.2 | 2.1 | — | AG | opus | 3 |
| 2.3 | 2.2 | — | AG | opus | 4 |
| 2.4 | 2.3 | MERGE | PR | — | 4 |
| 3.1 | 2.4 | GA36, R36S | PR | — | 5 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 5 |
| 3.3 | 3.2 | GA36, R36S, USUARIO | PR | — | 6 |

Modelos aprovados pelo usuário em 2026-12-24 (opus nos quatro nós AG). Cada nó AG é um agente novo, sem o contexto da conversa (D10), um por vez.

```
1.1 revisão ─ 1.2 visual ─ 2.1 jogo ─ 2.2 testes ─ 2.3 revisão ─ 2.4 merge ─ 3.1 boa ─ 3.2 defeitos ─ 3.3 usuário
```

O caminho crítico é a linha inteira: as etapas dependem uma da outra.

**Ondas:** 1 documentos e visual; 2 jogo; 3 testes; 4 revisão e merge; 5 consoles sem o usuário; 6 usuário.

**Janela de aparelho:** uma só (3.3), que pode juntar as provas do `lume-link` com o cabo direto.

## 1. Documentos e visual

- [x] 1.1 (2026-12-24, agente `opus` sem contexto: 14 achados e 5 menores, aceitos; os principais conferidos no código. Recusado: tirar o teste do convite, que ganhou um julgamento próprio. As telas que faltam no protótipo, final, versão e aberto sem partida, usam a mesma faixa de aviso das outras) Revisão da proposta, da spec e do design por um agente novo, contra o código que eles citam. Verificação: cada achado corrigido nos documentos ou recusado com o motivo; `openspec validate lume-tennis --strict` passa.
- [x] 1.2 (2026-12-24: aprovado pelo usuário, sem ajustes) O usuário aprova o visual do protótipo (`prototype/index.html`). Verificação: a aprovação e os ajustes pedidos anotados aqui.

## 2. Jogo e testes

- [x] 2.1 (2026-12-24, agente `opus` sem contexto; 1.205 linhas, acima do alvo de 900. No `luajit`: 24 partidas entre robôs, com pontos e vitórias dos dois lados; duas partidas em memória com atraso, 417 conferências sem diferença, `mark` 870746643. A tela só foi exercitada com um LÖVE simulado) O jogo em `tests/device/love/tennis/` (D1 a D7), com a tabela de ajustes no topo de `sim.lua` a entrada do jogo em `GAMES` do `link_love.py` e a seção em `docs/LUME-LINK.md`. Verificação: no `luajit` do PC, dois robôs jogam uma partida inteira só com `sim.lua` e `bot.lua`, com pontos dos dois lados e um vencedor; o `.love` é montado por `link_love.build`.
- [x] 2.2 (2026-12-24, agente `opus` sem contexto: 211 testes passam, nenhum defeito achado no jogo; de 56 estragos feitos de propósito numa cópia, 54 pegos, e os 2 restantes são proteções que se cobrem uma à outra) Testes escritos por outro agente a partir da spec: regras e placar, golpes, simetria da câmera e do direcional, repetição (as mesmas entradas dão o mesmo hash), duas partidas ligadas pelo transporte em memória (atraso, 1 s de silêncio, mais de 4 s de silêncio, fechamento antes e depois do `HELLO`, versão diferente, jogar de novo, toque durante uma parada), o `mark` de referência; os cenários em `link_love.py` (D8) e o tênis em `link_love_invite.py` (`peer=playing`, conferências, 0 diferença), com teste de unidade dos julgamentos. Verificação: os testes novos e os de `test_link_love.py` passam; cada defeito achado no jogo é corrigido com o teste que o mostrou.
- [x] 2.3 (2026-12-24, agente `opus` sem contexto: um defeito importante, mirar curto fazia o jogador recuar e errar a bola, e 7 menores; todos corrigidos, os do jogo com teste. As regras passaram à versão 2 e o `mark` a 932084663) Revisão do código por um agente novo, com a spec na mão. Verificação: achados confirmados corrigidos com teste; os recusados com o motivo.
- [x] 2.4 (2026-12-24: suíte com 4014 aprovados e 1 falha fora desta change, `test_flash.py::test_progress_line`, um arredondamento de tempo no próprio teste, que passa ao repetir) Merge no branch ativo. Verificação: a suíte de unidade completa passa depois do merge.

## 3. Consoles

- [x] 3.1 (2026-12-24: 60 s com o R36S centro e 300 s com o GA36 centro, este com uma partida até o fim e a revanche; 0 diferença, velocidade cheia. Select conferido nos dois e X no R36S, por botões mandados pelo PC) Cenário `good` nos dois consoles pelo proxy do PC, R36S como centro e depois GA36 como centro. Verificação: os nomes de X e Select no LÖVE conferidos nos dois; `link_love.py --game tennis --scenario good --seconds 60` passa nos dois sentidos, e uma vez com `--seconds 300`, que inclui uma partida até o fim; as medidas anotadas em `docs/LUME-LINK.md`.
- [x] 3.2 (2026-12-24: `delay`, `loss`, `cut` e a partida pelo convite passaram; o mesmo `mark` com e sem defeito) Cenários `delay`, `loss` e `cut` pelo proxy, e uma partida pelo convite do launcher (`link_love_invite.py`). Verificação: os quatro passam; as medidas anotadas.
- [ ] 3.3 O usuário joga uma partida inteira pelo cabo direto, com `lume-tennis.love`, a capa e a ficha nos dois cartões (`love_card.py`). Verificação: uma partida de 3 games sem queda e sem diferença, o cabo tirado mostra o aviso em até 5 s, e os ajustes de velocidade e alcance pedidos por ele aplicados.
