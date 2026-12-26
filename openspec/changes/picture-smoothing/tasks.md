# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `game-integrity-effects`, `msx-core`,
`wonderswan-core`, `neogeo-pocket-core`, `usb-link-stability`, `tamagotchi-core`, `lume-link`,
`release-pipeline`, `lume-tennis`, `r36s-gpu-wake`, `lume-integration`, `launcher-adjustments` e
`battery-tracking`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | USUARIO | PR | — | 1 |
| 1.2 | — | — | AG | opus | 1 |
| 1.3 | — | USUARIO | PR | — | 1 |
| 2.1 | 1.1 | — | AG | sonnet | 2 |
| 2.2 | 1.2, 1.3, 2.1 | — | AG | sonnet | 3 |
| 2.3 | 2.1, 2.2 | — | PR | — | 3 |
| 3.1 | 2.3 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 4 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 5 |
| 3.3 | 3.2 | GA36, R36S, USUARIO | PR | — | 6 |

Modelos aprovados pelo usuário em 2026-12-26.

```
1.1 (fotos e padrões) ─> 2.1 (opção e catálogo) ─┐
1.2 (shader Nítido) ─────────────────────────────┼─> 2.2 (menu e abertura) ─> 3.1 (build) ─> 3.2 (medição) ─> 3.3 (usuário)
1.3 (protótipo da linha) ────────────────────────┘
```

Caminho crítico: 1.1 → 2.1 → 2.2 → 3.1 → 3.2 → 3.3.

Ondas:
- 1: 1.1, 1.2 e 1.3; só a 1.2 gasta o PC.
- 2 a 6: um nó de cada vez.

Janelas de aparelho:
- **Sem o usuário, os dois consoles no cabo:** 3.2.
- **Com o usuário:** 3.3. A 1.1 e a 1.3 são só respostas, com imagens no PC.

## 1. Escolha e shader

- [x] 1.1 Fotos dos três modos em CPS2, GBA, SNES e WonderSwan, na ampliação real da tela, e a escolha do usuário dos padrões por sistema. Verificação: a escolha está na D5 e as fotos foram apagadas.
- [ ] 1.2 Shader Nítido nas duas formas da D3, em GLSL ES 2.0, com crédito e licença se partir de um existente. Verificação: teste no PC compara a saída com a imagem calculada (erro de no máximo 2 níveis por cor), a ampliação de 2x sai igual à do Desligado, e as duas formas compilam no compilador das duas GPUs que o projeto já usa.
- [x] 1.3 Linha Suavizar no protótipo, em 640x480, nas opções do console e do jogo, em inglês, português e espanhol. Verificação: o usuário aprovou a imagem do protótipo.

## 2. Launcher

- [ ] 2.1 Campo `smooth` nas camadas de opções e no catálogo, com o padrão por sistema da 1.1, e a regra do Doom fora do core (D6). Verificação: testes das três camadas, de um arquivo antigo sem o campo e de um com valor desconhecido; `docs/CATALOG.md` atualizado.
- [ ] 2.2 Linha no menu e abertura do jogo com o valor efetivo (D2 a D4). Verificação: testes da linha, dos argumentos nos três valores e com um shader escolhido; teste de régua contra o protótipo; página do menu do jogo da wiki atualizada.
- [ ] 2.3 O Nítido desligado de fábrica até a medição (D7, usuário 2026-12-26): os cinco sistemas saem do `systems.json`; ficam com valor o Doom e, em Suave, o Neo Geo Pocket e o Color. Verificação: testes em Rust e em Python ajustados e passando, antes do build da 3.1.

## 3. Build e prova

- [ ] 3.1 Merge e build dos dois consoles. Verificação: suíte de unidade e testes em Rust inteiros passam, build sem erro.
- [ ] 3.2 Medição curta nos dois consoles, só com os jogos mais pesados de cada sistema com padrão ligado, nos três modos: FPS, clock da CPU e da GPU, falhas de som. Verificação: velocidade cheia, captura do Nítido igual à calculada (precisão da D3) e números agregados em `docs/tuning/`; os critérios da D7, com o filtro de efeito do jogo ligado junto; só o que passar vira padrão, e por console (o catálogo ainda não separa o padrão por console: criar isso aqui se um passar e o outro não).
- [ ] 3.3 O usuário confere os três modos nos dois consoles. Verificação: padrões confirmados ou trocados no catálogo.
