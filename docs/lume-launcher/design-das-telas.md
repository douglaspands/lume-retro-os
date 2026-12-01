# Design das telas

> Requisitos do usuário, 2026-11-14.

## Regra de toda confirmação (usuário, 2026-11-17)
- Em todo pedido de confirmação do sistema (launcher, menu do Lume, e o que vier), a opção
  afirmativa (Sim, Desligar, ...) fica **em cima**, ou **à esquerda** quando as opções ficam lado
  a lado. A opção segura (Não, Cancelar) fica embaixo ou à direita e **começa com o foco**.

## Tela principal: Dock de consoles
- Ícones **quadrados** com o logo de cada console.
- **Rotação infinita**: depois do último volta ao primeiro, e vice-versa.
- O **último item do anel é Configurações** do aparelho.
- **Favoritos** também é um item do Dock, funcionando como um "console" que reúne os jogos favoritos de todos os sistemas.
- Navegação: D-pad esquerda/direita gira o Dock, A entra no item.

## Tela de jogos
- Grade de **quadrados semitransparentes** com a **imagem da caixa** do jogo.
- A grade deixa o fundo (do tema) aparecer por trás.
- Navegação pelo D-pad, B volta ao Dock.
- **Contador de jogos "n / N" (mudança pendente de aprovação do usuário, change `launcher-adjustments`, pedido de 2026-11-18):** passa para o **canto inferior direito, logo acima das dicas do rodapé**, numa linha própria entre o nome do jogo em foco e as dicas; vale para a grade e para o resultado da busca (a mesma tela), em todos os temas e idiomas. Posição antiga: no `lume-ui`, no meio do rodapé (teste `footer_centered_and_counter_in_the_middle`); no protótipo, no cabeçalho, à direita, antes do relógio e da bateria. Medido no protótipo a 640x480 (`index.html?res=640x480&tela=clk-grid`), pt-BR, 1 / 24: linha do contador x 0, y 418,7, 640 x 23,0 (texto alinhado à direita, borda direita do texto em x 620,8, largura 54,5, 19,2 px `muted`, números tabulares); nome em foco x 0, y 385,0, 640 x 33,7 (sem mudança de posição em relação à grade menor); dicas x 0, y 441,7, 640 x 38,3. As três linhas se tocam sem sobreposição (contador termina em y 441,7, onde as dicas começam; nome termina em y 418,7). A grade perde 23 px de altura (331,8 em vez de 354,8; y 53,2 até 385,0); as capas continuam em 2 linhas. Conflito com a linha do nome em foco: nenhum, desde que a linha do contador fique entre o nome e as dicas (o nome continua centralizado); com o contador na mesma linha do nome ele cobriria nomes longos, por isso a linha própria. Aprovação do usuário: pendente.

## Ao selecionar um jogo (A)
Menu sobre o jogo, com:
1. **Iniciar**
2. **Iniciar a partir de um save state** (lista os slots existentes)
3. **Incluir em favoritos** (ou remover)

## Impactos de performance (ver [Orçamento de performance](orcamento-de-performance.md))
- **Transparência** exige mistura de pixels (alpha blending) em toda a grade, o que pesa em GPUs fracas. Mitigar: transparência só no fundo do quadrado, caixas pré-compostas em tamanho final, e opção de desligar no nível "lite" do tema.
- **Caixas de jogo**: miniaturas pré-escaladas para o tamanho do quadrado, geradas pela ferramenta de build/scraper. Só as visíveis ficam na RAM (cache LRU).
- **Rotação infinita**: só desenha os itens visíveis, sem criar elementos extras para o loop.

## Barra de status: marca de carga e aviso de bateria fraca (change `game-governor`, D9, P-78)

Medido no protótipo (`prototipo/index.html`) a 640x480, escala 1:1 (px da tela do aparelho), em 2026-11-17, pelos retângulos do DOM (`getBoundingClientRect` dividido pela escala do palco). Origem no canto superior esquerdo da tela. A régua da `lume-ui` (tarefa 3.2) usa estes valores.

**Como ver os estados** (servir a pasta `prototipo/` por HTTP local, por exemplo `python -m http.server --directory docs/lume-launcher/prototipo`, ou abrir o `index.html`): parâmetros da URL `?bat=<0-100>&carga=charging|discharging|full&idioma=pt-BR|en|es&tema=<id>&res=640x480`, ou os controles "Bateria" da barra de ferramentas (nível, estado e o botão "Aviso 5%", que força o aviso).

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Barra de status | 0 | 0 | 640 | 37,4 | 19,2 px (`--fs-s`), padding 6,7 / 17,3 px |
| Grupo da bateria (ícone + texto), 82% | 533,2 | 6,7 | 89,5 | 24,0 | cor `--fg` do tema, espaço entre os dois 6,7 px |
| Ícone da bateria | 533,2 | 9,6 | 39,1 | 18,2 | viewBox 30x14, 1 unidade = 1,3 px |
| Texto da porcentagem, 82% | 579,0 | 6,7 | 43,7 | 24,0 | 19,2 px, números tabulares |
| Marca de carga (raio) dentro do ícone | 546,8 | 13,0 | 9,5 | 11,5 | cor `--fg`, contorno de 1,1 unidade na cor `--bg` do tema |
| Aviso de bateria fraca (toast), en | 214,0 | 365,7 | 212,0 | 47,2 | 22,4 px (`--fs-m`), fundo `toast-bg` e texto `toast-fg` do tema, 4 s |
| Aviso, pt-BR ("Bateria fraca 5%") | centrado | 365,7 | 221,5 | 47,2 | idem |
| Aviso, es ("Batería baja 5%") | centrado | 365,7 | 211,2 | 47,2 | idem |

Regras desenhadas e conferidas:
- **A marca não desloca o texto:** o raio é desenhado dentro do corpo do ícone; a largura do texto e a do grupo são iguais carregando, descarregando e cheia (82%: 43,7 e 89,5 px; 100%: 56,2 e 102,0 px; 5%: 31,3 e 77,1 px).
- **Legível nos temas claro e escuro:** o raio usa a cor do texto e um contorno na cor do fundo do tema, então aparece sobre a parte cheia e sobre a vazia (escuro: raio `#E6E0E9` com contorno `#141218`; claro: raio `#1D1B20` com contorno `#FEF7FF`). O seletor do protótipo lista só os dois temas Material; o mecanismo usa `--fg` e `--bg`, que todo tema define.
- **Cheia (100% com `full`):** sem raio, só o ícone cheio; o protótipo e o tema não têm um desenho próprio para "cheia".
- **Aviso:** o toast curto que o tema já tem (posição, fonte e cores dos outros avisos), uma vez por descarga em 5% ou menos (`Descarregando`), de novo só depois de carregar ou subir acima de 5%. Textos: "Bateria fraca N%", "Low battery N%", "Batería baja N%".

| Aprovação do usuário no navegador a 640x480 | aprovado em 2026-11-17 (raio 9,5x11,5 px no ícone, cheia sem raio, temas Material, aviso de 4 s) |
| :--- | :--- |

## Sobre o jogo: menu do Lume, dica dos acordes e barra de status (change `lume-hud-actions`, D6, D10, D13)

Protótipo: `prototipo/jogo.html` (telas do sistema sobre um jogo de exemplo desenhado com blocos, sem arte de terceiros). Parâmetros: `?tema=lume|material-escuro|material-claro&idioma=pt|en|es&tela=menu|confirm|confirm-reset|silent|native|hint|hud|hud-charging|game&barra&foco=N&limpo` (`limpo` deixa só a tela de 640x480, para a captura). No navegador: F1 tocado abre e fecha o menu, F1 segurado 500 ms mostra a dica, setas, Enter = A, Esc = B, como a máquina de estados do `lume-run` (`menu.rs`). O tema `lume` é o da imagem (`themes/base.toml`, os `DEFAULTS` de `src/themes.js`).

Medido nas capturas de 640x480 (Chromium headless, `?limpo`), em 2026-11-17, origem no canto superior esquerdo; 1em = 16 px. O widget do RetroArch (patch 0012) usa as cores dos tokens e estas proporções; os tamanhos de fonte dele vêm das fontes de widget do RetroArch e são comparados com esta tabela pela captura (`lume dev shot`), na VM e depois no aparelho.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Fundo do menu (jogo pausado) | 0 | 0 | 640 | 480 | `overlay` (`#000000aa`) |
| Painel do menu, 4 itens (pt) | 163 | 102 | 313 | 276 | `panel-bg-opaque`, raio `radius-panel`, largura mínima 300 px, padding 0 / 8 / 20 px |
| Título (nome do jogo ou pergunta) | 175 | 102 | 290 | 58 | 22,4 px (`--fs-m`) peso 600, `fg`; linha de 1 px `muted` a 35% embaixo |
| Item em foco | 171 | 170 | 298 | 46 | 20 px, fundo `sel-bg`, texto `sel-fg`, raio `radius-item` |
| Demais itens (passo) | 171 | +47,6 | 298 | 46 | 20 px, `fg` |
| "Forçar fechamento" | idem | idem | idem | idem | texto `#ff8a80` fora do foco |
| Dicas A/B no rodapé | centrado | 443 | — | 24 | 19,2 px, como o rodapé do launcher |
| Painel da dica, 6 acordes (pt) | 176 | 104 | 287 | 272 | `panel-bg` (transparente: o jogo continua), borda de cima 3 px `accent`, padding 16 px |
| Linha da dica | 192 | +39,6 | — | 39,6 | botão 17,6 px negrito `accent`, ação 17,6 px `fg`, 20 px entre as colunas |
| Barra de status | 0 | 0 | 640 | 28 | 16 px, fundo preto a 60%, padding 8 px; por grupo (`CPU`, `GPU`, `MEM`, `BAT`): rótulo em negrito na cor `accent`, valores em `fg`, divisória de 1 px `muted` a 60% entre os grupos (escolha do usuário, 2026-11-17) |

Regras desenhadas:
- **Menu:** confirmação com Sim em cima e Não embaixo, com o foco no Não; o título vira a pergunta. App sem resposta: o título diz "RetroArch não responde" e "Forçar fechamento" entra por último, já em foco. Port: só Voltar ao jogo e Encerrar jogo.
- **Dica:** uma linha por acorde que o runner declara, mais Fn+Start; some ao soltar o Fn. O jogo segue rodando por baixo, por isso o painel é transparente e não há fundo escurecido.
- **Barra:** só texto, sem ícones, em uma linha; com o menu aberto ela continua visível por cima do fundo escurecido.

| Aprovação do usuário no navegador a 640x480 | aprovado em 2026-11-17 (capturas do protótipo e da vm; ordem do menu: Voltar ao jogo, Encerrar jogo, Reiniciar, Menu do RetroArch) |
| :--- | :--- |

## Cartão, menu do sistema pelo Fn, brilho e relato da falha (change `device-fixes`, tarefa 4.1; D5, D8, D11, D12, D19)

Protótipo: `prototipo/index.html`. Parâmetros da URL (somados aos de cima): `&tela=sys|sys-grid|sys-sheet|sys-reboot|sys-power|hold|set|set-games|card|card-act|card-running|card-ok|card-fail|card-check|bri|bri-act|reset|edge|report` e `&cartao=idle|running|ok|fail`. Na barra de ferramentas: "Cartão" (estado do Otimizar), Fn toque, Fn segurar (segure o botão do mouse), Fn+Vol ▲▼ e Fn+Select. Teclas: F1 (toque curto = menu do sistema; segurar 500 ms = dica), F2/F3 = Fn+Volume, F4 = Fn+Select.
- **Menu do sistema (D19):** um toque no Fn abre, por cima de qualquer tela ou folha (Dock, grade, Configurações, folha de jogo aberta); outro toque no Fn ou B fecha e volta exatamente onde estava. Itens: Configurações, Suspender, Reiniciar, Desligar, foco inicial em Configurações. Configurações abre as Configurações e B volta à tela de origem (com a folha, se havia uma); Suspender suspende sem confirmação (qualquer tecla acorda no mesmo lugar); Reiniciar e Desligar abrem a confirmação vertical (a ação em cima, Cancelar embaixo com o foco; só ▲▼ mudam a escolha, ◀▶ não fazem nada, D8).
- **Configurações (D19):** Wi-Fi e Bluetooth (com adaptador), Idioma, Tema, Tela, Volume, Brilho, Sistema, Cartão e Games ("Atualizar listas"), dando a volta em Games; sem Desligar, Suspender e RetroArch. Cartão: A (ou ▶) entra nas duas ações, ▲▼ movem, A executa, B volta; "Verificar no próximo boot" é um pedido, e A de novo o cancela. Brilho: A entra na linha "Recomeçar o aprendizado" e A abre a confirmação (Sim em cima, Cancelar com o foco).
- **Brilho (D12, usuário 2026-11-18):** sem pontinho vermelho; o limite aprendido não aparece na tela, só no registro. Brilho acima do antigo limite continua permitido.

Medido no protótipo a 640x480, escala 1:1, em 2026-11-18, pelos retângulos do DOM (origem no canto superior esquerdo da tela; 1em = 16 px). Quando não diz o idioma, vale para os três.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Item da lista das Configurações em foco (Cartão y 270,6; Brilho y 214; Games y 299) | 16 | 270,6 | 255,4 | 26,7 | 16,8 px (`1.05em`), `sel-bg` / `sel-fg`; a lista tem 10 itens com Wi-Fi e Bluetooth, passo de 28,5 px |
| Ação "Atualizar listas" (painel Games) | 298,5 | 81,6 | 311,1 | 23,8 | 16 px |
| Menu do sistema: folha (4 itens, pt) | 190,2 | 129,7 | 259,6 | 220,5 | `panel-bg`, raio `radius-panel`, largura mínima 16em, máxima 20em; fundo `overlay` |
| Menu do sistema: título "Menu do sistema" | 204,6 | 144,1 | 230,8 | 32,2 | 22,4 px peso 600 |
| Menu do sistema: item em foco (Configurações) | 204,6 | 179,1 | 230,8 | 39,2 | 20 px, `sel-bg` / `sel-fg`; os demais (Suspender, Reiniciar, Desligar) em y 218,3, 257,5 e 296,7 (passo 39,2) |
| Confirmação de Reiniciar ou Desligar (folha) | 32 | 151,2 | 576 | 177,7 | como a de Desligar de antes: título 22,4 px, pergunta 19,2 px |
| Confirmação: título | 46,4 | 165,6 | 547,2 | 32,2 | "Reiniciar o aparelho" / "Desligar o aparelho" |
| Confirmação: pergunta | 46,4 | 200,5 | 547,2 | 24 | `muted`, 19,2 px |
| Confirmação: a ação ("Reiniciar" ou "Desligar") em cima | 46,4 | 236,1 | 547,2 | 39,2 | 20 px, `fg` |
| Confirmação: "Cancelar" embaixo, com o foco | 46,4 | 275,3 | 547,2 | 39,2 | 20 px, `sel-bg` |
| Rodapé do Dock: dica "Fn Menu" (pt; es "Fn Menú", mesma largura) | 424,2 | 448,5 | 84,5 | 24,8 | 19,2 px `muted`; glifo "Fn" no círculo `hint-bg` / `hint-fg` como o A; terceira dica, depois de ◀▶ e A (rodapé 0 / 441,7, 640 x 38,3) |
| Dica ao segurar o Fn: painel (pt) | 130 | 193,4 | 380 | 93,2 | `panel-bg-opaque`, centrado na tela, 22,4 px; **largura pelo texto** com a fonte do launcher: a linha mais larga mais 2 × 1,1 em (49,28 px); es pela mesma regra (decisão do usuário, 2026-11-18; o navegador media 352,5 em pt e 358,3 em es com a fonte dele) |
| Dica: linha "Fn (toque): Menu do sistema" | 154,6 | 209,1 | 330,7 | 27 | "Fn" em `accent` negrito; x = painel + 1,1 em |
| Dica: linha "Fn+Vol: Brilho" | 154,6 | 243,9 | 330,7 | 27 | "Fn+Vol" em `accent` negrito |
| Painel Cartão | 284,2 | 44,1 | 339,8 | 391,2 | `panel-bg`, padding 9,6 / 14,4 px |
| Título "Cartão" | 298,5 | 53,7 | 311,1 | 22,1 | 19,2 px peso 600 |
| Linha "Espaço livre" (idem "Última otimização" +23,8, "Última verificação" +47,6) | 298,5 | 81,6 | 311,1 | 23,8 | 16 px; rótulo `muted`, valor `fg`; "boot N" ou "nunca" (en "boot N"/"never", es "arranque N"/"nunca") |
| Ação "Otimizar agora" | 298,5 | 155,4 | 311,1 | 23,8 | 16 px, em foco `sel-bg`; estado à direita: vazio (ocioso), "Otimizando…", "✓ 1,2 GB liberados", "Cartão sem suporte" (falha, `#ff8a80` fora do foco) |
| Ação "Verificar no próximo boot" (es "Verificar al arrancar") | 298,5 | 181,6 | 311,1 | 23,8 | 16 px; "✓ Agendada" (en "✓ Scheduled", es "✓ Pedida") depois de A; uma linha nos três idiomas |
| Painel Brilho: valor "80%" | 298,5 | 81,6 | 311,1 | 28,1 | 25,6 px negrito |
| Barra do Brilho | 298,5 | 112,1 | 311,1 | 8,8 | 8,8 px de altura, trilho `muted` a 30%, preenchimento `accent` |
| Linha "Recomeçar o aprendizado" (a barra não tem marca) | 298,5 | 126,5 | 311,1 | 23,8 | 16 px, em foco `sel-bg` |
| Confirmação de recomeçar (folha) | 32 | 151,2 | 576 | 177,7 | título 22,4 px, pergunta 19,2 px |
| "Sim" (em cima) | 46,4 | 236,1 | 547,2 | 39,2 | 20 px, `fg` |
| "Cancelar" (embaixo, com o foco) | 46,4 | 275,3 | 547,2 | 39,2 | 20 px, `sel-bg` |
| Linha de brilho da borda (Fn+Volume), nível 8: caixa | 11,2 | 120,8 | 31,6 | 238,4 | `panel-bg-opaque`, some depois de 1,6 s |
| Número do nível | 20,8 | 128,8 | 12,4 | 24 | 19,2 px negrito |
| Trilho da linha | 21,4 | 159,2 | 11,2 | 192 | `muted` a 30%; preenchimento `accent` de baixo para cima (nível 8 = 153,6 px) |
| Linha curta do relato (Fn+Select), pt "Falha registrada" | 212,5 | 365,7 | 215 | 47,2 | toast do tema (22,4 px, `toast-bg` / `toast-fg`), como o aviso de bateria fraca |
| Relato, es "Fallo registrado" | 215,3 | 365,7 | 209,3 | 47,2 | idem |

Regras desenhadas:
- **Menu do sistema:** a camada fica acima de tudo (menos do aviso curto), com a entrada antes do resto; ao fechar, a tela de baixo está como estava (a grade com o mesmo jogo, a folha do jogo aberta). A dica de segurar o Fn é ignorada com o menu aberto, some ao soltar o Fn e quando chega um evento de brilho.
- **Recomeçar:** confirmada, aparece o aviso "Aprendizado recomeçado"; o limite só mexe no registro (D12 sem pontinho). Se a revisão pós-E4 tirar o limite, a linha "Recomeçar o aprendizado" sai junto (`resetLearn`, `resetAsk`, `yesNo`, `resetDone` no `i18n.js` e `briPanel`/`askReset` no `engine.js`).
- **Suspender:** só no menu do sistema, sem confirmação.

| Aprovação do usuário no navegador a 640x480 | aprovado em 2026-11-18 (menu do sistema pelo Fn, dicas do Fn, Configurações sem Desligar, Suspender e RetroArch, Brilho sem pontinho, Cartão, relato) |
| :--- | :--- |

## Relógio e acerto da hora (change `launcher-adjustments`, tarefa 3.1; P-102)

Protótipo: `prototipo/index.html`. Parâmetros da URL (somados aos de cima): `&relogio=a|b|c|off` (posição, ver abaixo), `&hora=nunca` (hora nunca acertada: sem relógio, mesmo ligado) ou `&hora=HH:MM` (congela a hora, para a régua), e `&tela=clk-grid|clk-search|clock|clock-never|time|time-set|time-confirm`. Na barra de ferramentas: "Relógio" (A, B, C ou Desligado) e "Hora nunca acertada". Exemplos (servir a pasta `prototipo/` por HTTP): `index.html?res=640x480&hora=14:35&relogio=b` (Dock), `...&tela=clk-grid` (grade), `...&tela=clk-search` (busca), `...&tela=set` (Configurações).

**Posições para o usuário escolher** (24 h, `HH:MM`, 19,2 px negrito, `--fg`, números tabulares; desenhado no cabeçalho de todas as telas, no mesmo bloco da bateria):
- **A:** no canto superior direito, ao lado da bateria (à esquerda dela, 15,3 px de intervalo; nas telas com contador "n / N", o relógio vem depois dele).
- **B:** no canto superior esquerdo; na Dock vem antes dos ícones de Wi-Fi e Bluetooth e nas demais telas antes do título (o título se desloca à direita).
- **C:** centralizado no topo; o título à esquerda fica limitado a metade da tela menos 3,2 em.
- **Desligado:** a opção "Mostrar relógio" some com a hora em todas as telas. **Hora nunca acertada:** some também, ligado ou não.

Medido no protótipo a 640x480, escala 1:1, em 2026-11-18, pelos retângulos do DOM (`getBoundingClientRect` dividido pela escala; origem no canto superior esquerdo; "14:35"; pt-BR; tema Material escuro).

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Relógio A na Dock | 463,1 | 6,7 | 54,8 | 24,0 | 19,2 px; a bateria fica em x 533,2 (89,5 x 24,0) |
| Relógio A na grade, busca e Configurações | 452,2 | 16,0 | 54,8 | 21,1 | idem; a bateria nesses cabeçalhos fica em x 522,3, y 16,0 (89,7 x 21,1) |
| Relógio B na Dock | 17,3 | 6,7 | 54,8 | 24,0 | os ícones de Wi-Fi e Bluetooth passam a começar em x 87,4 |
| Relógio B na grade, busca e Configurações | 28,0 | 16,0 | 54,8 | 21,1 | o título passa a começar em x 99,6 |
| Relógio C na Dock | 292,6 | 6,7 | 54,8 | 24,0 | centro da tela (320) |
| Relógio C na grade, busca e Configurações | 292,6 | 16,0 | 54,8 | 21,1 | idem |
| Lista das Configurações: "Mostrar relógio" (depois de Tela; com Wi-Fi e Bluetooth ligados) | 16 | 185,7 | 255,4 | 26,7 | 16,8 px; "Acertar a hora" em y 214,0; passo 28,3; a lista tem 12 itens e termina em y 382,3 |
| Painel "Mostrar relógio": linhas Ligado / Desligado | 298,5 | 81,6 e 105,4 | 311,1 | 23,8 | 16 px, a escolhida em `sel-bg`; nota "A hora ainda não foi acertada…" quando nunca acertada |
| Painel "Acertar a hora": painel | 284,2 | 44,1 | 339,8 | 391,2 | como os outros painéis |
| Linha "Data" (ano-mês-dia) | 298,5 | 81,6 | 311,1 | 29,9 | rótulo `muted` 16 px; valores 24 px negrito |
| Linha "Hora" (hora:minuto) | 298,5 | 115,5 | 311,1 | 29,9 | idem |
| Campo de data: ano / mês / dia | 408,5 / 503,8 / 568,0 | 81,6 | 72,6 / 41,6 / 41,6 | 29,9 | em foco `sel-bg` / `sel-fg`, raio `radius-item` |
| Campo de hora: hora / minuto | 512,8 / 568,0 | 115,5 | 41,6 | 29,9 | idem |
| Nota das teclas | 298,5 | 152,6 | 311,1 | 34,0 | `muted` 14,4 px; rodapé "▲▼ Alterar, ◀▶ Campo, A Acertar, B Cancelar" |
| Confirmação (folha) | 32 | 151,2 | 576 | 177,7 | como as outras confirmações: título "Acertar a hora" 22,4 px, a data e a hora novas (`AAAA-MM-DD HH:MM`) em `muted` 19,2 px |
| "Acertar" (em cima) | 46,4 | 236,1 | 547,2 | 39,2 | 20 px, `fg` |
| "Cancelar" (embaixo, com o foco) | 46,4 | 275,3 | 547,2 | 39,2 | 20 px, `sel-bg` |

Regras desenhadas:
- **Campos:** ano-mês-dia e hora:minuto (24 h), na mesma ordem nos três idiomas (sem ambiguidade entre dia e mês). ▲▼ mudam o valor do campo em foco (mês, dia, hora e minuto dão a volta; o ano para em 2025 e 2099; o dia respeita o mês), ◀▶ trocam de campo, L1/R1 saltam (ano 10, mês 3, dia 7, hora 6, minuto 10), A abre a confirmação vertical (Acertar em cima, Cancelar embaixo com o foco, só ▲▼ movem o foco), B cancela e sai dos campos. Confirmado, o aviso curto "Hora acertada" e o relógio já mostra a hora nova.
- **A hora pode voltar para trás** (é uma fonte real, como o cabo e a rede); o protótipo só simula, no aparelho vai pelo `lume-clock set <epoch> manual`.
- O relógio redesenha uma vez por minuto, só com a tela acesa (no protótipo, só quando o texto muda).
- Textos nos três idiomas: "Mostrar relógio" / "Show clock" / "Mostrar reloj"; "Acertar a hora" / "Set the time" / "Ajustar la hora"; confirmação "Acertar" / "Set time" / "Ajustar".

| Aprovação do usuário no navegador a 640x480 | pendente |
| :--- | :--- |
| Posição escolhida pelo usuário (A, B ou C) | **B, canto superior esquerdo** (escolhida em 2026-11-18, vista no Dock e na grade) |

## Zona de risco do brilho (change `launcher-adjustments`, tarefa 2.4; P-95)

O GA36 ficou com os 10 níveis de brilho liberados (sem `backlight_max`, só `backlight_boot 7` no `ga36.conf`). Os níveis altos podem quebrar a imagem do painel (hardware, P-95), então as duas barras de brilho mostram os níveis **a partir de um limite do perfil** (proposta: `backlight_warn 8`) como zona de risco. O brilho na zona continua permitido; a barra só avisa. Duas variações para o usuário escolher, nas duas barras:

- **A · cor:** o trilho fica tingido na cor de risco (40%) do limite para cima; a parte preenchida acima do limite fica na cor de risco (abaixo dele, `accent`); o número do nível (linha da borda) e o valor "90%" (Configurações) ficam na cor de risco quando o nível está na zona.
- **B · ponto:** um ponto de 1 em (16 px) na cor de risco **sobre o trilho, no limite**, com anel de 0,18 em na cor `panel-bg-opaque`; o preenchimento e os textos não mudam.

A cor de risco é um token novo do tema: `caution` (âmbar, padrão) ou `warn` (vermelho, o mesmo `#ff8a80` do "Forçar fechamento"). Valores: Lume `caution #ffb74d`, `warn #ff8a80`; Material escuro `#FFB95C`, `#F2B8B5` (o `error` do M3); Material claro `#8B5000`, `#B3261E`. No Material escuro o vermelho do M3 (`#F2B8B5`, rosado) fica perto do `accent` lilás (`#D0BCFF`), por isso o âmbar é o padrão.

Onde começa a zona: na linha da borda cada nível é um décimo do trilho, então a zona começa na divisa entre os níveis 7 e 8, a 70% de baixo. Nas Configurações a barra é em porcentagem (passos de 5%) e o `lume-input` arredonda `pct × 10 / 100` para o nível bruto, então o nível 8 começa em 75%: a zona e o ponto ficam em 75% da barra.

**Como ver** (servir a pasta `prototipo/` por HTTP, por exemplo `.venv/bin/python -m http.server 8124 --directory docs/lume-launcher/prototipo`). Parâmetros novos (somados aos de cima, não salvos): `&brilho=cor|ponto|nenhum` (variação; sem o parâmetro, a barra aprovada na `device-fixes`, sem zona), `&cor=ambar|vermelho`, `&nivel=1-10` (nível atual), `&limite=1-10` (limite, padrão 8). Na barra de ferramentas das duas páginas: "Zona do brilho" (variação, cor, nível e limite). O tema `lume` (o da imagem) também abre no `index.html` com `&tema=lume`.
- Linha da borda sobre um jogo (desenhada pelo `lume-menu` no aparelho): `jogo.html?tela=edge&brilho=cor&nivel=9&tema=lume` (e `brilho=ponto`, `tema=material-escuro|material-claro`); F2/F3 = Fn+Volume ▼▲ em qualquer tela.
- Linha da borda sobre o launcher: `index.html?res=640x480&tela=edge&brilho=cor&nivel=9` (e `brilho=ponto`, `nivel=5`, `tema=...`).
- Barra das Configurações: `index.html?res=640x480&tela=bri&brilho=cor&nivel=9` (e `brilho=ponto`, `idioma=en|es`, `tema=lume|material-escuro|material-claro`).

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px), limite 8. Os retângulos são iguais nos três temas e nos três idiomas (a barra não tem texto novo); a linha da borda tem as mesmas medidas no `jogo.html` e no `index.html`.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Linha da borda: caixa (sem mudança) | 11,2 | 120,8 | 31,6 | 238,4 | `panel-bg-opaque` |
| Número do nível | 20,8 | 128,8 | 12,4 | 24 | 19,2 px negrito; A: na cor de risco com nível ≥ limite, `fg` abaixo; B: sempre `fg` |
| Trilho | 21,4 | 159,2 | 11,2 | 192 | A: `muted` a 30% de y 351,2 a 216,8 e cor de risco a 40% de 216,8 a 159,2 (70%); B: `muted` a 30% |
| Preenchimento, nível 9 | 21,4 | 178,4 | 11,2 | 172,8 | A: `accent` até y 216,8 e cor de risco acima (corte em 77,78% do preenchimento); B: `accent` |
| Preenchimento, nível 5 | 21,4 | 255,2 | 11,2 | 96 | `accent` nas duas |
| B: ponto do limite (linha da borda) | 19,0 | 208,8 | 16 | 16 | centro em (27, 216,8), a divisa 7/8; passa 2,4 px de cada lado do trilho, dentro da caixa |
| Configurações: valor "90%" | 298,5 | 81,6 | 311,1 | 28,1 | 25,6 px negrito; A: na cor de risco com 75% ou mais |
| Configurações: barra | 298,5 | 112,1 | 311,1 | 8,8 | A: trilho `muted` a 30% até x 531,8 (75%) e cor de risco a 40% depois; B: sem mudança |
| Configurações: preenchimento, 90% | 298,5 | 112,1 | 280 | 8,8 | A: `accent` até x 531,8 e cor de risco depois (corte em 83,33%); B: `accent` |
| B: ponto do limite (Configurações) | 523,8 | 108,5 | 16 | 16 | centro em (531,8, 116,5); passa 3,6 px acima e abaixo da barra, sem encostar no texto |
| Linha "Recomeçar o aprendizado" | 298,5 | 126,5 | 311,1 | 23,8 | não se desloca em A nem em B |

Regras desenhadas:
- **Nada se desloca:** as duas variações só pintam o trilho, o preenchimento e o texto que já existem, ou põem o ponto fora do fluxo; a caixa da linha da borda e as linhas do painel ficam onde estavam.
- **O limite vem do perfil:** `backlight_warn` no `ga36.conf` (o R36S, sem o problema, não declara e não tem zona). Sem o limite, a barra é a de antes. O aprendizado do limite por aparelho fica na change do P-95.
- **Sem texto novo:** nenhuma das duas variações escreve um aviso; se o usuário quiser uma frase (por exemplo na nota do painel Brilho), ela entra nos três idiomas.
- Código do protótipo: `src/bri-risk.js` (as duas variações e os controles), regras `.rz`, `.risk` e `.rdot` no fim do `base.css`, tokens `warn` e `caution` em `src/themes.js` e nos dois temas Material.

| Aprovação do usuário no navegador a 640x480 | pendente |
| :--- | :--- |
| Variação escolhida (A cor ou B ponto) e cor (âmbar ou vermelho) | pendente |

## Pontos técnicos a verificar
- **Save states**: dependem do emulador. No RetroArch os estados ficam em slots; é preciso confirmar como iniciar já carregando um slot (opção de linha de comando ou configuração) e como o dArkOS organiza os arquivos. Emuladores standalone podem não ter isso.
- **Capas**: vêm do `gamelist.xml` do ES (`<image>`), não do formato do RetroArch. Detalhes em [Gamelist e capas](gamelist-e-capas.md).
- **Configurações do aparelho**: o que existe no dArkOS (Wi-Fi, volume, brilho, bateria) e como o launcher chama essas funções.
- **Ícones de console**: pacote de logos quadrados, com licença livre ou criado por nós.

## Decisões em aberto
- Favoritos guardam o caminho da ROM. Se a ROM for movida, o favorito quebra; definir como tratar.
- A tela de Configurações é do launcher ou chama a do dArkOS?

## Telas de carregamento com barra de progresso (change `launcher-adjustments`, tarefa 5.1; P-100)

Protótipo: `prototipo/carregamento.html` (servir a pasta `prototipo/` por HTTP). Parâmetros da URL: `?tela=boot|load|exit|power|task&barra=etapas|bytes|indet&tarefa=fsck|trim|index|push|migrate&acao=off|reboot&tema=lume|material-escuro|material-claro&idioma=pt|en|es&res=640x480|854x480|720x720&progresso=0..100&limpo`. Sem `barra`, a tela abre com a barra recomendada; sem `progresso`, o progresso é simulado (cerca de 6 s até o fim, 1 s cheio e recomeça); com `progresso=N` a tela fica congelada nesse ponto (para a régua). `limpo` deixa só a tela, sem a barra de ferramentas. Na barra de ferramentas: Tela, Barra (só os tipos possíveis naquela tela, com "(recomendada)"), Tarefa, Ação, Tema, Idioma, Resolução, Animar e o controle de Progresso. No console do navegador, `ldMeasure()` devolve os retângulos da régua.

**Desenho comum das cinco telas:** fundo `bg` do tema, tudo centrado na vertical e na horizontal; a barra tem 24 em (384 px) x 0,75 em (12 px), trilho `muted` a 30% e preenchimento `accent`, cantos redondos (como a barra do Brilho, mais grossa). Embaixo da barra, uma linha de 19,2 px (`--fs-s`): à esquerda o texto da etapa em `muted` (com reticências se não couber), à direita o número em `fg` (`2/3` nas etapas com nome, `50%` nos bytes, vazio na indeterminada). Embaixo, a linha dos bytes (`270 MB de 540 MB`, com a vírgula ou o ponto do idioma), que guarda a altura mesmo vazia para a barra ficar no mesmo lugar em qualquer tipo. A barra indeterminada é um trecho de 30% que corre da esquerda para a direita em 1,6 s.

**Os três tipos de barra:**
- **Por etapas:** a barra enche pela fração das etapas **concluídas** (na etapa 2 de 3 ela está em 1/3), o texto diz a etapa atual. Redesenha só quando a etapa muda: é o tipo mais barato.
- **Por bytes:** a barra enche pela fração dos bytes, com a porcentagem e "X MB de Y MB". Precisa de um total conhecido antes e de uma leitura periódica (a tela redesenha algumas vezes por segundo).
- **Indeterminada:** não mede nada; o trecho corre sem parar enquanto a espera dura. Precisa de animação contínua (custo de CPU e bateria a cada quadro) e não diz quanto falta.

### As cinco telas e a recomendação

| Tela | URL de exemplo | Tipos oferecidos | Recomendação e motivo |
| :--- | :--- | :--- | :--- |
| 1. Inicialização do sistema | `carregamento.html?tela=boot` | etapas, indeterminada | **Por etapas:** o boot já registra as etapas (sistema, cartão montado, serviços, launcher), em número fixo; não há bytes para medir, e a animação da indeterminada gastaria CPU no caminho do boot (P-58). Marca: a palavra "lume" com o ponto `accent`, sem imagem para carregar. |
| 2. Carregamento do jogo | `carregamento.html?tela=load` | etapas, bytes, indeterminada | **Por etapas:** são as três que o `lume-run` sabe (emulador aberto, jogo carregado, primeiro quadro pelo contador de quadros, tarefa 5.2); a maioria dos jogos carrega em menos de 1 s. Por bytes seria possível só com a leitura do RetroArch no `/proc/<pid>/io` contra o tamanho do arquivo, e não é linear em `.zip`/`.chd`. Capa (no protótipo, blocos desenhados), nome do jogo e do console. |
| 3. Finalização do jogo | `carregamento.html?tela=exit` | etapas, bytes, indeterminada | **Por etapas:** salvar o jogo (SRAM), gravar no cartão (`sync`), voltar ao launcher. Por bytes seria a queda do `Dirty` + `Writeback` do `/proc/meminfo` durante o `sync`, mas a SRAM tem poucos KB e o `sync` costuma ser curto. |
| 4. Desligar e reiniciar | `carregamento.html?tela=power` e `...&acao=reboot` | etapas, indeterminada | **Por etapas:** fechar os apps, gravar no cartão, desmontar o cartão; o fim da sessão publica cada uma (5.2). Título "Desligando…" ou "Reiniciando…" (os mesmos textos do menu do sistema), ícone de energia em `accent`. |
| 5. Tarefa demorada | `carregamento.html?tela=task&tarefa=…` | depende da tarefa (abaixo) | Título = nome da tarefa (28 px); embaixo, "Não desligue o aparelho." em `muted`. |

Tipo recomendado para cada tarefa demorada (o que cada uma consegue medir):

| Tarefa | `tarefa=` | Tipos oferecidos | Recomendação e motivo |
| :--- | :--- | :--- | :--- |
| Verificação do cartão | `fsck` | etapas, indeterminada | **Por etapas, uma por partição** ("Partição 2 de 3"): o número de partições é conhecido; o `fsck.vfat`/`fsck.exfat` não publica fração (o `e2fsck -C` publica, só na ext4). |
| Otimização do cartão (TRIM) | `trim` | etapas, indeterminada | **Indeterminada, com a partição no texto:** o `fstrim` não publica nada, e quase todo o tempo fica na partição grande das ROMs, então a barra por partição ficaria parada em 2/3. |
| Indexação das listas | `index` | etapas, indeterminada | **Por etapas, uma por pasta de console** ("Pasta 5 de 18"): a lista de pastas é conhecida antes de começar. |
| `push` (atualização recebida) | `push` | etapas, bytes, indeterminada | **Por bytes:** o tamanho total vem antes da cópia; as etapas (receber, conferir, instalar) ficam como alternativa. |
| Migrações | `migrate` | etapas, indeterminada | **Por etapas, uma por migração** ("Etapa 2 de 4"): a lista de migrações pendentes é conhecida. |

### Régua a 640x480

Medido no protótipo a 640x480, escala 1:1 (`limpo`), em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px), tema `lume`, pt-BR, `progresso=50`. O tamanho de fonte é o computado. A barra fica no mesmo y para os três tipos de uma tela.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Barra (todas as telas) | 128 | ver abaixo | 384 | 12 | trilho `muted` a 30%, preenchimento `accent`, raio 1em |
| Texto da etapa (todas) | 128 | barra + 21,6 | até 384 − número − 19,2 | 24 | 19,2 px, `muted`, reticências |
| Número (`2/3`, `50%`) | 480,2 (`2/3`) / 468,3 (`50%`) | idem | 31,8 / 43,7 | 24 | 19,2 px, `fg`, números tabulares, alinhado à direita em x 512 |
| Linha dos bytes | 128 | barra + 45,6 | 384 | 24 | 19,2 px, `muted`; vazia nos outros tipos, mas com a altura guardada |
| **1. Boot:** marca "lume" | 226,9 | 162,4 | 186,3 | 61,6 | 56 px peso 800, `fg`; ponto `accent` de 0,42 em |
| 1. Boot: barra | 128 | 248 | 384 | 12 | texto em y 269,6 ("Iniciando os serviços", 190,9 px; es 200,6 px) |
| **2 e 3. Jogo:** capa | 268 | 88,7 | 104 | 136 | `tile-bg-opaque`, raio `radius-tile`, sombra |
| 2 e 3. Jogo: nome | 204,3 | 240,1 | 231,4 | 33,6 | 28 px (`--fs-l`) peso 600, `fg`, uma linha com reticências |
| 2 e 3. Jogo: console | 227,3 | 273,7 | 185,5 | 24 | 19,2 px, `muted` |
| 2 e 3. Jogo: barra | 128 | 321,7 | 384 | 12 | texto em y 343,3; bytes em y 367,3 |
| **4. Desligar:** ícone | 292 | 140,7 | 56 | 56 | traço `accent` |
| 4. Desligar: título | 230,1 | 212,1 | 179,8 | 33,6 | 28 px peso 600 ("Desligando…"; es "Reiniciando…" 184,4) |
| 4. Desligar: barra | 128 | 269,7 | 384 | 12 | texto em y 291,3 |
| **5. Tarefa:** título | 129 (`push`, 382 de largura) / 179,9 (`index`, 280,1) | 160,6 | até 576 | 33,6 | 28 px peso 600, centrado |
| 5. Tarefa: barra | 128 | 218,2 | 384 | 12 | texto em y 239,8; bytes em y 263,8 |
| 5. Tarefa: "Não desligue o aparelho." | 206,5 | 310,8 | 227 | 24 | 19,2 px, `muted` |

Larguras de texto conferidas nos três idiomas: o maior texto de etapa tem 269,3 px a 19,2 px (cabe ao lado do número nos 384 px); o maior título tem 403,4 px a 28 px (pt "Atualizando as configurações"; es "Recibiendo una actualización" 396,5 px), dentro dos 576 px úteis. A 854x480 (1em = 16 px) o bloco fica igual e centrado; a 720x720 (1em = 18 px) tudo cresce 1,125x e fica centrado na altura. Varredura no navegador (1008 combinações: as 5 telas, as 5 tarefas, os 3 tipos de barra, os 3 idiomas, as 3 resoluções, temas `lume` e Material escuro; o Material claro só troca as cores do escuro): nenhum texto cortado e nenhum conteúdo maior que a tela. Vistos na tela: boot (`lume`, pt), reiniciar (Material claro, es) e `push` por bytes (Material escuro, 720x720).

Regras desenhadas:
- **Nada novo no caminho do boot (P-58):** a tela 1 usa só as etapas que o boot já registra e só redesenha quando uma etapa muda.
- **Sem tela preta entre as telas:** o carregamento do jogo fica até o primeiro quadro, e a finalização fica até o launcher desenhar.
- **Bateria:** a barra por etapas é a recomendada sempre que há etapas, por redesenhar só na troca de etapa; a indeterminada fica para quando não há o que medir (TRIM).
- Textos novos no `src/i18n.js` com o prefixo `ld_` (en, pt, es); "Desligando…" e "Reiniciando…" reaproveitam `off1` e `reboot1`.

| Aprovação do usuário no navegador a 640x480 | pendente (tela a tela, com o tipo de barra de cada uma) |
| :--- | :--- |

## Bluetooth nas Configurações (change `launcher-adjustments`, tarefa 7.1; P-67)

Protótipo: `prototipo/index.html`; o painel fica em `prototipo/src/bluetooth.js` (o motor só encaminha as teclas e redesenha), o estilo em `prototipo/bluetooth.css`, a simulação do aparelho em `Lume.system.bt` (`src/system.js`; no aparelho, BlueZ sob demanda, sem processo residente) e os textos no bloco `bt_*` do `src/i18n.js`. O tema `lume` (os `DEFAULTS` de `src/themes.js`, como no `jogo.html`) passou a ser registrado também no `index.html`, se nenhum arquivo de tema o registrar.

**Parâmetros da URL** (somados aos de cima; estados congelados, sem temporizador, para a régua): `&tela=bt|bt-off|bt-panel|bt-actions|bt-forget|bt-scan|bt-found|bt-pairing|bt-connected|bt-failed|bt-pad|bt-pad-sheet`, com `&tema=lume|material-escuro|material-claro&idioma=pt-BR|en|es&res=640x480`.

| Estado | O que mostra |
| :--- | :--- |
| `bt` | lista das Configurações com Bluetooth em foco: prévia (Ligado/Desligado, quem está conectado, "A para abrir") |
| `bt-off` | painel aberto, Bluetooth desligado: só a chave e a nota "Ligue o Bluetooth para ver e parear aparelhos." |
| `bt-panel` | painel aberto: chave, "Pareados" (Fone sem fio conectado, Controle), "Procurar aparelhos" |
| `bt-actions` | folha de um pareado: Desconectar (ou Conectar) e Esquecer |
| `bt-forget` | confirmação de Esquecer: "Esquecer" em cima, "Cancelar" embaixo com o foco |
| `bt-scan` | busca em andamento: "Procurando… 9 s", barra em 40%, encontrados até ali (fone primeiro) |
| `bt-found` | busca terminada, 5 encontrados: fones, depois controles, depois o resto |
| `bt-pairing` | escolhido um fone: "Pareando…" na linha (depois "Conectando…") |
| `bt-connected` | o fone passou para Pareados, "Conectado"; o outro fone foi desconectado (uma saída de som por vez) |
| `bt-failed` | "Falhou" na linha (cor de erro fora do foco) e a nota do que fazer |
| `bt-pad` | um controle conectado: a nota "Um controle conectado vira o próximo jogador." e o aviso curto "Controle: próximo jogador" |
| `bt-pad-sheet` | folha do controle, com a mesma nota |

**Fluxo (só controle):** A no item Bluetooth entra no painel; ▲▼ movem (dão a volta), A age, B sai do painel (e para a busca). Linhas, de cima para baixo:
- **Bluetooth** Ligado/Desligado: A troca; desligar desconecta tudo e esconde as listas (sem confirmação: volta com um A).
- **Pareados:** ícone do tipo, nome, "Conectado" ou "Conectando…". A abre a folha: Conectar ou Desconectar, e Esquecer; Esquecer abre a confirmação vertical (Esquecer em cima, Cancelar com o foco; Cancelar e B voltam à folha). O foco acompanha o aparelho, não a posição.
- **Procurar aparelhos:** só a pedido; 15 s com contagem regressiva ("Procurando… N s") e barra de progresso logo abaixo; A de novo para a busca. Escolher um aparelho também para a busca (o BlueZ pareia melhor sem descoberta).
- **Encontrados:** fones (e caixas de som, A2DP) primeiro, depois controles, depois o resto; dentro do tipo, na ordem em que responderam. Sem nenhum: "Aguardando aparelhos…" durante a busca, "Nenhum aparelho encontrado" no fim. A = parear, confiar e conectar de uma vez: "Pareando…", "Conectando…", e o aparelho sobe para Pareados como "Conectado" (aviso "Conectado a <nome>", ou "Controle: próximo jogador"); se falhar, "Falhou" e a nota "Não pareou. Deixe o aparelho em modo de pareamento e tente de novo."; A tenta de novo.
- **Notas no pé do painel** conforme o foco: busca ("A busca dura 15 s; fones aparecem primeiro." / "A para parar a busca."), fone ("Conectado, o som vai para o fone."), controle ("Um controle conectado vira o próximo jogador."), falha.
- **Ícones** (SVG em `currentColor`, cor `accent`; na linha em foco, a cor do texto do foco): fone de ouvido, controle e "outro" (a runa do Bluetooth). Na folha, o ícone grande no lugar da capa.
- **Barra de status:** "BT" no topo do Dock enquanto houver um aparelho conectado (como antes).

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` dividido pela escala do `#stage`; origem no canto superior esquerdo da tela; 1em = 16 px), nos três temas e nos três idiomas (99 combinações dos 11 primeiros estados, 3 temas e 3 idiomas: nenhum texto cortado, nenhuma lista precisou rolar; `bt-pad-sheet` medido depois, nos três idiomas). Quando não diz o idioma, vale para os três (as medidas não mudam com o tema).

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Item "Bluetooth" da lista em foco | 16 | 72,5 | 255,4 | 26,7 | 16,8 px, `sel-bg` / `sel-fg` (segundo item, depois de Wi-Fi) |
| Painel | 284,2 | 44,1 | 339,8 | 391,2 | `panel-bg`, padding 9,6 / 14,4 px |
| Título "Bluetooth" | 298,5 | 53,7 | 311,1 | 22,1 | 19,2 px peso 600 |
| Linha "Bluetooth Ligado" (chave) | 298,5 | 81,6 | 311,1 | 23,8 | 16 px; valor à direita em `muted` (no foco, `sel-fg`) |
| Rótulo "PAREADOS" | 298,5 | 111,7 | 311,1 | 16 | 13,6 px peso 600, maiúsculas, `muted` |
| Aparelho pareado (1º; o 2º em y 154,7, passo 25,4) | 298,5 | 129,3 | 311,1 | 23,8 | 16 px; ícone 20 x 20 em x 303,3, `accent`; nome com reticências; estado à direita em `muted` |
| "Procurar aparelhos" (com 2 pareados) | 298,5 | 180,1 | 311,1 | 23,8 | 16 px; na busca "Procurando…" e "N s" à direita (números tabulares) |
| Barra da busca | 303,3 | 208,7 | 301,5 | 8,8 | trilho `muted` a 30%, preenchimento `accent` = tempo passado / 15 s |
| Rótulo "ENCONTRADOS" (durante a busca; 210,3 sem a barra) | 298,5 | 225,5 | 311,1 | 16 | como "PAREADOS" |
| Encontrados (busca terminada, 5 aparelhos) | 298,5 | 227,9 a 329,5 | 311,1 | 23,8 | passo 25,4; "Pareando…", "Conectando…" em `muted`; "Falhou" em `#ff8a80` fora do foco |
| Área da lista (pior caso: 3 pareados e 4 encontrados, `bt-pad`) | 298,5 | 81,6 | 311,1 | 303 | a última linha termina em y 353,3; a lista rola só o necessário para mostrar o foco se passar disso |
| Nota no pé do painel, 1 linha | 298,5 | 408,7 | 311,1 | 17 | 14,4 px `muted`; colada no pé do painel |
| Nota no pé do painel, 2 linhas (falha, controle, desligado) | 298,5 | 391,7 | 311,1 | 34 | idem; nos três idiomas cabem em 2 linhas |
| Folha de um pareado (fone) | 80 | 151,2 | 480 | 177,7 | `panel-bg`, largura máxima 30em; ícone grande no lugar da capa (96 x 148,9 em x 94,4, ícone 57,6 px `accent`) |
| Folha: nome (título) | 204,8 | 165,6 | 340,8 | 32,2 | 28 px (`--fs-l`) peso 600 |
| Folha: tipo · estado ("Fone de ouvido · Conectado") | 204,8 | 200,5 | 340,8 | 24 | 19,2 px `muted` |
| Folha: "Desconectar"/"Conectar" (foco inicial) e "Esquecer" | 204,8 | 236,1 e 275,2 | 340,8 | 39,2 | 20 px; foco `sel-bg` |
| Folha do controle (com a nota) | 80 | 122,4 | 480 | 235,2 | opções em y 207,3 e 246,5; nota em y 295,2, 340,8 x 48 (19,2 px `muted`, 2 linhas) |
| Confirmação de Esquecer (folha) | 80 | 151,2 | 480 | 177,7 | título "Esquecer: <nome>" 28 px em y 165,6; pergunta 19,2 px `muted` em y 200,5 |
| "Esquecer" (em cima) | 94,4 | 236,1 | 451,2 | 39,2 | 20 px, `fg` |
| "Cancelar" (embaixo, com o foco) | 94,4 | 275,2 | 451,2 | 39,2 | 20 px, `sel-bg` |
| Aviso "Controle: próximo jogador" (pt) | 159,7 | 365,7 | 320,6 | 47,2 | toast do tema, 22,4 px, uma linha; en "Controller: next player" 280,7; es "Mando: siguiente jugador" 313,6 |

Textos (pt / en / es): "Pareados" / "Paired" / "Vinculados"; "Procurar aparelhos" / "Search for devices" / "Buscar dispositivos"; "Pareando…" / "Pairing…" / "Vinculando…"; "Falhou" / "Failed" / "Falló"; "Esquecer" / "Forget" / "Olvidar"; tipos "Fone de ouvido" / "Headphones" / "Auriculares", "Controle" / "Controller" / "Mando", "Outro aparelho" / "Other device" / "Otro dispositivo".

Notas de implementação para a 7.3: o aviso curto (`#toast`) ganhou `width: max-content` (no `bluetooth.css`), porque, centrado com `left: 50%`, ele encolhia para a metade direita da tela e quebrava "Controle: próximo jogador" em duas linhas; os avisos de uma linha não mudam de largura. Um fone por vez (uma saída de som, `bluez-alsa`, 7.2): conectar outro desconecta o anterior. Os nomes dos aparelhos do protótipo são inventados.

| Aprovação do usuário no navegador a 640x480 | pendente |
| :--- | :--- |

## Wi-Fi nas Configurações e teclado da senha (change `launcher-adjustments`, tarefa 6.1; P-66)

Protótipo: `prototipo/index.html`, código em `prototipo/src/wifi.js` (painel e teclado), `prototipo/wifi.css` e o backend simulado em `prototipo/src/system.js` (`Lume.system.wifi`: `status`, `setOn`, `saved`, `scan`, `connect`, `disconnect`, `forget`, assíncronos como as chamadas reais numa thread com tempo limite). O tema `lume` (os `DEFAULTS` de `src/themes.js`, igual ao `jogo.html`) entrou no `index.html` por `temas/lume.js`.

**Parâmetros da URL** (somados aos de cima; servir a pasta `prototipo/` por HTTP): `index.html?res=640x480&tema=lume|material-escuro|material-claro&idioma=pt-BR|en|es&tela=<estado>`, com `<estado>`:

| `tela=` | Estado |
| :--- | :--- |
| `wifi` | Item Wi-Fi em foco na lista, painel só em prévia (conectado a "Casa") |
| `wifi-off` | Wi-Fi desligado |
| `wifi-scan` | Procurando redes (congelado; a primeira tecla termina a busca) |
| `wifi-list` | Lista: conectada, salvas e próximas, foco numa rede com cadeado |
| `wifi-kb`, `wifi-kb-upper`, `wifi-kb-sym`, `wifi-kb-show` | Teclado da senha: minúsculas, maiúsculas, símbolos, senha revelada (opcional) |
| `wifi-connecting` | Conectando (congelado; a primeira tecla conclui) |
| `wifi-wrong` | Senha incorreta (folha de confirmação) |
| `wifi-connected` | Conectado à rede nova, com o endereço IP e o aviso curto |
| `wifi-saved` | Folha de uma rede salva: Conectar, Esquecer |
| `wifi-forget` | Confirmação de Esquecer |
| `wifi-noadapter` | Sem adaptador (a caixa "Dongle Wi-Fi" da barra também liga e desliga) |

Redes inventadas: Casa (salva, conectada), Escritorio (salva, fora de alcance), Cafe_5G e Vizinho (com cadeado), Biblioteca (aberta). Senhas do simulado: Cafe_5G `cafe1234`, Vizinho `vizinho9`; qualquer outra dá "Senha incorreta".

**Telas e regras desenhadas:**
- **Lista das Configurações:** o item Wi-Fi fica sempre na lista (antes só aparecia com o adaptador); sem adaptador, o painel diz "Nenhum adaptador Wi-Fi" e A não entra.
- **Painel (à direita, como Cartão e Brilho):** título fixo e corpo que rola sozinho para manter o foco visível. Linhas: chave Wi-Fi (Ligado/Desligado, A ou ◀▶ mudam); seção "Conectado" com o nome em negrito, o sinal e, embaixo, `IP 192.168.0.42` (durante a conexão a seção diz "Conectando…" e o IP fica "—"); "Redes salvas" (nome, cadeado e sinal, ou "fora de alcance"); "Redes próximas" (nome, cadeado se protegida, sinal de 4 barras; "Procurando…" ou "Nenhuma rede encontrada." quando vazia); por último a ação "Procurar redes". ▲▼ movem e dão a volta, B volta à lista.
- **Busca só sob demanda:** uma ao entrar no painel e outra pela ação "Procurar redes"; nada no boot. Ao ligar o Wi-Fi, procura e conecta sozinho à rede salva em alcance de melhor sinal.
- **A numa rede:** próxima com cadeado abre o teclado da senha; próxima aberta conecta direto; salva abre a folha "Conectar / Esquecer"; a conectada abre "Desconectar / Esquecer". As folhas de ação são estreitas e começam no primeiro item; B fecha.
- **Confirmações (regra de 2026-11-17):** "Esquecer a rede X" (Esquecer em cima, Cancelar embaixo com o foco) e "Senha incorreta" ("Tentar de novo" em cima, Cancelar com o foco). Só ▲▼ mudam o foco. "Tentar de novo" reabre o teclado com a senha digitada (em pontos), para corrigir um erro de digitação.
- **Teclado da senha (tela cheia, as mesmas peças do teclado da busca):** cabeçalho "Senha de Cafe_5G" com cadeado; campo com a senha em pontos (os últimos 22 caracteres, com "…" antes), o cursor e a contagem "n / 63", mais "mín. 8" enquanto faltar; OK fica apagado abaixo de 8. Camadas: minúsculas (Y ou ⇧ liga as maiúsculas, fixas até desligar) e símbolos (X ou `#+=`; `ABC` volta), com os 95 caracteres ASCII imprimíveis. Linhas: números; qwertyuiop; asdfghjkl; zxcvbnm; ⇧, `#+=`, Espaço, ⌫, OK. Na camada de símbolos: `! @ # $ % ^ & * ( ) ~`, `- _ = + [ ] { } \ | `` ` ``, `; : ' " , . < > / ?`. Controle: d-pad move (◀▶ dão a volta; ▲▼ mantêm a posição relativa entre linhas de tamanhos diferentes), A digita, B apaga (com o campo vazio, volta ao painel), Y maiúsculas, X símbolos, Start conecta, Select revela ou esconde a senha (opcional, pendente da decisão do usuário). No protótipo: o teclado físico digita direto, F6 = Start, F7 = Select (e os botões 9 e 8 do gamepad).
- **Senha:** nunca aparece em texto (só em pontos, salvo o Select opcional), e o backend recebe a senha só por valor; no aparelho, nem em argumento de processo nem em log (tarefa 6.2).
- **Status do Dock:** o ícone de Wi-Fi acompanha o estado (some desligado, desconectado ou sem adaptador).

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` dividido pela escala do palco; origem no canto superior esquerdo; pt-BR, Material escuro; as posições são as mesmas nos três temas e nos três idiomas). Conferido nas 14 telas × 3 temas × 3 idiomas (126 combinações): nenhum texto cortado, nada fora dos 640 px, o corpo do painel não precisou rolar com as 5 redes do simulado.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Painel Wi-Fi | 284,2 | 44,1 | 339,8 | 391,2 | `panel-bg`, como os outros painéis |
| Título "Wi-Fi" | 298,5 | 53,7 | 311,1 | 22,1 | 19,2 px peso 600 |
| Corpo que rola | 298,5 | 81,6 | 311,1 | 344,2 | overflow escondido, rola pelo foco |
| Linha da chave Wi-Fi | 298,5 | 81,6 | 311,1 | 23,8 | 16 px; em foco `sel-bg` / `sel-fg` |
| Chave (interruptor) | 512,9 | 84,3 | 33,6 | 18,4 | ligado `accent` com bolinha `accent-fg`; desligado `muted` a 45% com bolinha `fg` |
| Rótulo de seção ("Conectado", "Redes salvas", "Redes próximas") | 302,9 | 111,8 / 177,6 / 226,3 | 302,4 | 17 | 14,4 px `muted` |
| Rede conectada (bloco de 2 linhas) | 298,5 | 130,3 | 311,1 | 40,8 | nome 16 px negrito + sinal; em foco `sel-bg` no bloco todo |
| Linha do IP | 298,5 | 152,2 | 311,1 | 17 | 14,4 px `muted`, números tabulares |
| Rede salva (1ª) | 298,5 | 196,0 | 311,1 | 23,8 | 16 px; "fora de alcance" 14,4 px `muted` |
| Rede próxima (1ª, em foco) | 298,5 | 244,7 | 311,1 | 23,8 | 16 px; passo 23,8 |
| Cadeado | 568,0 | 249,8 | 11,6 | 13,6 | `currentColor` |
| Sinal (4 barras) | 586,8 | 249,4 | 18,0 | 14,4 | barras apagadas a 28% |
| Ação "Procurar redes" (com 3 redes próximas) | 298,5 | 318,5 | 311,1 | 23,8 | 16 px; à direita "Procurando…" `muted` durante a busca |
| "Procurando…" na seção vazia (`wifi-scan`) | 298,5 | 244,7 | 311,1 | 23,8 | 16 px `muted`; a ação fica em y 270,9 |
| Nota "O Wi-Fi está desligado." / "Conecte um adaptador…" | 298,5 | 112,6 | 311,1 | 17 / 34 | 14,4 px `muted` |
| Rodapé do painel | 0 | 441,7 | 640 | 38,3 | ▲▼ Navegar, A Selecionar, B Voltar |
| Folha de ação (Conectar / Esquecer) | 192 | 151,2 | 256 | 177,7 | largura mínima 16em, máxima 22em; título 28 px, linha de baixo 19,2 px `muted` |
| Folha de ação: 1º item (em foco) / 2º | 206,4 | 236,1 / 275,2 | 227,2 | 39,2 | 20 px |
| Confirmação (Senha incorreta, Esquecer) | 32 | 151,2 | 576 | 177,7 | igual às outras confirmações: título 28 px, pergunta 19,2 px `muted` |
| Confirmação: afirmativa em cima / Cancelar com o foco | 46,4 | 236,1 / 275,2 | 547,2 | 39,2 | 20 px; Cancelar em `sel-bg` |
| Aviso curto "Conectado a Cafe_5G" | 182,6 | 365,7 | 274,8 | 47,2 | toast do tema, 22,4 px |
| Teclado: cabeçalho "Senha de Cafe_5G" | 16 | 11,2 | 608 | 27 | 22,4 px; "Senha de" `muted`, nome em negrito |
| Teclado: campo da senha | 16 | 45,4 | 608 | 53,6 | `panel-bg-opaque`; pontos 28 px; contagem 19,2 px `muted` à direita (x 472,9, largura 125,9 com "mín. 8") |
| Teclado: linha de números | 16 | 149,9 | 608 | 43,7 | linhas em y 149,9, 198,4, 246,9, 295,4, 343,9 (passo 48,5) |
| Tecla (1) | 59,3 | 149,9 | 47,8 | 43,7 | 20,8 px, `tile-bg-opaque`; em foco `sel-bg`; ⇧ e `#+=` ligados com contorno `accent`; OK abaixo de 8 a 40% |
| Linha de 11 símbolos | 33,0 a 607,0 | 198,4 | 574 | 43,7 | a linha mais larga, cabe com 16 px de folga |
| Espaço / ⇧ / OK | 256,1 / 117,0 / 459,4 | 343,9 | 135,2 / 55,2 / 63,5 | 43,7 | idem |
| Teclado: rodapé | 16 | 438,5 | 608 | 38,3 | A Digitar, B Apagar, Y Aa, X #+=, Start OK; 461 px de largura em pt e es, 440 em en |

| Aprovação do usuário no navegador a 640x480 | pendente |
| :--- | :--- |

Voltar: [Visão geral](visao-geral.md)

## Modo avançado (change `launcher-adjustments`, tarefa 8.1; P-101)

Protótipo: `prototipo/index.html`. O "Modo avançado" é o **último item das Configurações** (depois de Games), desligado de fábrica. Ligado, o menu do RetroArch durante o jogo deixa de ficar preso ao Menu rápido (a `lume_menu_lock` da `device-fixes` 9.9 desligada e os itens da tela principal de volta, tarefa 8.2), a partir do próximo jogo.

**Telas:**
- **Painel** (item em foco): título "Modo avançado", linhas Desligado / Ligado (a atual com ✓ e `sel-bg`, como o painel Tela), nota do estado ("Durante o jogo, o menu do RetroArch fica no Menu rápido." ou "Menu completo do RetroArch durante o jogo.") seguida de "Vale a partir do próximo jogo." e a nota "◀ ▶ para ajustar". ◀, ▶ ou A mudam o valor.
- **Ligar → confirmação vertical:** título "Ligar o modo avançado?", o aviso em três linhas com marcador (menu completo do RetroArch durante o jogo, não só o Menu rápido; uma mudança errada no RetroArch afeta todos os jogos; vale a partir do próximo jogo), depois "Também libera (a decidir):" com os candidatos abaixo em etiquetas tracejadas (marcador de lugar, fáceis de trocar), e as opções **Ligar em cima, Cancelar embaixo com o foco**; só ▲▼ movem o foco, B ou Cancelar deixam como estava.
- **Desligar → direto, sem confirmação (recomendado):** volta à trava na hora, com o aviso curto "Avançado: Desligado"; é a volta ao estado seguro, não perde nada e se desfaz com o mesmo item. Para comparar, `&avdesl=confirma` mostra a variante com confirmação ("Desligar o modo avançado?", "O menu do RetroArch volta a ficar no Menu rápido.", "Vale a partir do próximo jogo.", Desligar em cima, Cancelar com o foco).
- **Aviso curto** depois de mudar: "Avançado: Ligado" / "Avançado: Desligado" (en "Advanced: On/Off", es "Avanzado: Activado/Desactivado"), uma linha nos três idiomas.

**Parâmetros da URL** (somados aos de cima; o estado vindo da URL não é gravado): `&tela=adv|adv-on|adv-confirm|adv-confirm-off|adv-toast-on|adv-toast-off`, `&avancado=on|off` (estado inicial), `&avextra=ra,lang,notif,ssh,power` (quais candidatos aparecem no aviso, na ordem dada) ou `&avextra=none`, `&avdesl=confirma` (desligar também pede confirmação). Temas: `&tema=lume|material-escuro|material-claro` (o tema `lume`, os `DEFAULTS` de `src/themes.js`, entrou no `index.html` por `temas/lume.js`, depois dos Material, então o padrão do protótipo continua o Material escuro). Exemplo: `index.html?res=640x480&tema=lume&idioma=pt-BR&tela=adv-confirm`.

**Onde editar os candidatos:** `ADV_EXTRA_ALL` no `src/engine.js` (bloco "launcher-adjustments 8.1") e as chaves `advX_<id>` nos três dicionários do `src/i18n.js`.

### Candidatos: o que mais o modo libera (a decidir com o usuário)

| id | Candidato | Hoje | A favor | Contra |
| :--- | :--- | :--- | :--- | :--- |
| `ra` | Item **RetroArch nas Configurações** (menu do RetroArch sem jogo, código de saída 65) | Saiu das Configurações na `device-fixes` D19; o `lume-ui` ainda tem `launch::retroarch_menu` | Ajustar o RetroArch para todos os jogos sem abrir um jogo; é o caminho que a D19 deixou para a P-101 | Mais uma porta para o RetroArch fora do Lume; as chaves fixas do `retroarch-lume.cfg` voltam a cada início, e uma mudança que "volta sozinha" confunde |
| `lang` | **Idioma no menu do RetroArch** | Visível no menu completo; a 9.1(a) regrava o `user_language` antes de cada jogo | Menu do RetroArch completo, sem exceção | A troca é desfeita no jogo seguinte pela reconciliação da 9.1(a); **recomendo manter escondido mesmo no modo** (9.1(b)), o idioma vem do Lume |
| `notif` | **Avisos do próprio RetroArch** (controle achado, remap ou override carregado, disco, captura...) | Desligados no `retroarch-lume.cfg` (`device-fixes` 9.8), menos o de save state | Útil para quem mexe em remaps, overrides e cheats: confirma que carregou | Quebra "o console fala só pelo Lume"; o caminho certo é mostrar esses eventos no estilo do Lume (P-99) |
| `ssh` | **SSH pela Wi-Fi** (só chave, código na tela) | Opção no painel Wi-Fi, desligada de fábrica (`ssh_wifi` do `settings.toml`, lume-launcher D18) | Tira do painel Wi-Fi uma opção que só o usuário técnico usa e põe o acesso remoto atrás de um aviso | Muda o lugar de uma opção que já existe; quem já usa precisa ligar o modo para achá-la |
| `power` | **CPU por jogo** (perfil de energia por jogo, `game <chave> <perfil>` do `power.conf`) | Só à mão no `ROMS/system/lume/power.conf`; o editor (`lume_core::powerconf`) já existe, sem tela | Dá controle de desempenho a quem quer, sem editar arquivo no PC | Tela nova (não é só "liberar"); vai contra "bateria primeiro" se virar clock fixo alto; o piso de jogo recusa valores e precisa explicar isso na tela |

**Fora da lista de propósito:** o atualizador de cores do RetroArch (`menu_show_core_updater = "false"`): os cores dele são para glibc e não rodam no Alpine (musl), então fica escondido mesmo no modo avançado.

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage` dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). Os três temas dão os mesmos retângulos (só as cores mudam); quando não diz o idioma, vale para os três.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Item "Modo avançado" em foco (13º item, com Wi-Fi e Bluetooth) | 16 | 383,9 | 255,4 | 26,7 | 16,8 px, `sel-bg` / `sel-fg`; a lista (y 44,1, altura 391,2) termina no item em y 410,6 |
| Painel | 284,2 | 44,1 | 339,8 | 391,2 | como os outros painéis |
| Linhas Desligado / Ligado | 298,5 | 81,6 e 105,4 | 311,1 | 23,8 | 16 px, a atual com ✓ em `sel-bg` |
| Nota do estado + "Vale a partir do próximo jogo." | 298,5 | 136,4 | 311,1 | 34,0 (pt, e ligado nos três); 51,0 (en e es desligado) | 14,4 px `muted` |
| Nota "◀ ▶ para ajustar" | 298,5 | 177,6 (194,6 en/es desligado) | 311,1 | 17,0 | 14,4 px `muted`; rodapé "▲▼ Navegar, ◀▶ para ajustar, B Voltar" |
| Confirmação de ligar: folha (pt, en) | 32 | 70,4 | 576 | 339,2 | `panel-bg`, fundo `overlay` |
| Confirmação de ligar: folha (es) | 32 | 58,4 | 576 | 363,2 | o 1º e o 2º itens do aviso quebram em duas linhas |
| Título "Ligar o modo avançado?" (pt, en) | 46,4 | 84,8 | 547,2 | 32,2 | 28 px (`--fs-l`) peso 600 |
| Aviso: 3 itens (pt, en) | 46,4 | 119,8 / 170,7 / 197,5 | 547,2 | 48 / 24 / 24 | 19,2 px (`--fs-s`), marcador `accent`; o 1º quebra em duas linhas nos três idiomas (es: 48 / 48 / 24) |
| "Também libera (a decidir):" (pt, en) | 46,4 | 230,2 | 547,2 | 20 | 16 px `muted` |
| Etiquetas dos candidatos (pt, en; es +12) | 46,4 | 254,2 e 283,5 (duas linhas) | 119 a 240 cada | 24,5 | 16 px `muted`, borda tracejada de 1 px `muted`, raio `radius-item`; 5 etiquetas em 2 linhas nos três idiomas |
| "Ligar" (em cima; pt, en) | 46,4 | 316,8 | 547,2 | 39,2 | 20 px, `fg` (es "Activar" em y 328,8) |
| "Cancelar" (embaixo, com o foco; pt, en) | 46,4 | 356,0 | 547,2 | 39,2 | 20 px, `sel-bg` (es em y 368,0) |
| Confirmação de desligar (variante `&avdesl=confirma`): folha | 32 | 139,2 | 576 | 201,6 | 2 itens de aviso (y 188,5 e 215,4, 24 px cada); Desligar y 248, Cancelar y 287,2 |
| Aviso curto, pt "Avançado: Ligado" / "Avançado: Desligado" | 203,0 / 185,7 | 365,7 | 234,0 / 268,5 | 47,2 | toast do tema (22,4 px, `toast-bg` / `toast-fg`), 2 s, uma linha |
| Aviso curto, en "Advanced: On" / "Advanced: Off" | 222,5 / 221,3 | 365,7 | 195,0 / 197,5 | 47,2 | idem |
| Aviso curto, es "Avanzado: Activado" / "Avanzado: Desactivado" | 192,5 / 173,4 | 365,7 | 255,0 / 293,1 | 47,2 | idem |

Regras desenhadas:
- **Ligar sempre pede confirmação** (Ligar em cima, Cancelar embaixo com o foco, regra de 2026-11-17); **desligar não pede** (recomendação: é a volta ao estado seguro; a variante com confirmação fica no protótipo para comparar).
- O valor fica no cartão (no protótipo, no `localStorage`) e vale **a partir do próximo jogo**; um jogo aberto continua como começou.
- O aviso curto de "Modo avançado ligado/desligado · no próximo jogo" quebrava em três linhas no toast do tema (largura máxima efetiva de 320 px); por isso o texto curto "Avançado: Ligado" e o "vale a partir do próximo jogo" ficou na nota do painel.

| Aprovação do usuário no navegador a 640x480 | pendente |
| :--- | :--- |
| Candidatos que o modo libera | pendente (decidir quais dos 5 entram; recomendação: `ra` e `notif` sim, `lang` não, `ssh` e `power` para depois) |
| Desligar com ou sem confirmação | pendente (recomendação: sem confirmação) |

## Slots de save state, avisos no jogo e troca de slot pelo Fn (change `launcher-adjustments`, tarefa 12.1; P-121, D10)

Protótipo: a tela de slots do menu do jogo em `prototipo/index.html`, com o código em `prototipo/src/slots.js` (o motor só encaminha as teclas e pede o HTML; o estilo é injetado pelo próprio arquivo); os avisos e a dica do Fn em `prototipo/jogo.html`; os textos no bloco `ss_*` do `src/i18n.js` (en, pt, es; o `jogo.html` passou a carregar o `src/i18n.js` para eles). O jogo de exemplo é "Jogo de exemplo" e as imagens dos slots são blocos desenhados (nenhuma arte de terceiros, nenhum nome de jogo).

### (a) Os slots no menu do jogo: duas variações

Hoje (`lume-ui`, `Overlay::Slots`): só os slots que existem, lista à esquerda e a imagem do slot em foco à direita, sem data; o protótipo antigo listava "Slot 0, 1, 2, Auto" com a data à direita. Nas duas variações novas cada slot tem **imagem, data e hora** (a data do arquivo, dd/mm hh:mm nos três idiomas, como o resto do protótipo), e o slot **Auto** (o `.state.auto`, gravado ao sair) continua, sempre primeiro.

- **Grade fixa (`&slots=grade`, padrão):** máximo fixo de **10 lugares: Auto + Slot 1 a 9**, numa grade de 2 colunas × 5 linhas, **todos na tela, sem rolagem**. Slot vazio: moldura tracejada no lugar da imagem, o nome em `muted` e "Vazio" no lugar da data. ▲▼◀▶ movem (sem dar a volta); A num slot gravado inicia dele; **A num slot vazio "Começar aqui"**: o jogo começa do início com esse slot como o atual (o Fn+R1 grava nele); A no Auto vazio não faz nada (a dica do A some).
- **Lista rolável (`&slots=lista`):** sem máximo. Primeira linha **"Novo slot"** (o primeiro número livre; A começa do início com ele como atual), depois o Auto e os slots gravados em ordem de número; cada linha com miniatura, nome, data e hora; à direita a imagem grande do slot em foco e, embaixo, "Slot N · dd/mm/aaaa hh:mm"; no "Novo slot", a moldura tracejada com "O jogo começa do início; Fn+R1 grava no Slot N." 6 linhas visíveis, ▲▼ dão a volta, L1/R1 (PgUp/PgDn) pulam 6; ▲ ▼ pequenos no pé da lista quando há mais, e "n / N" no canto do cabeçalho.
- **Numeração:** os números mostrados começam em 1: "Slot 1" é o slot 0 do RetroArch (o arquivo `<jogo>.state`), "Slot 2" o `.state1`, e assim por diante; `&numero=ra` mostra o índice do próprio RetroArch, para comparar. O aviso no jogo usa a mesma numeração.
- B volta ao menu do jogo, com o foco em "Iniciar de um save state". A linha "Iniciar de um save state" continua apagada quando o core efetivo não tem nenhum save (como hoje).

### (b) Os avisos sobre o jogo (camada do menu do Lume)

Um cartão pequeno num canto, por cima do jogo (que continua rodando), desenhado pelo `lume-menu` depois de o `lume-run` conferir o arquivo do slot (D10). Fundo `panel-bg-opaque`, faixa de 4 px à esquerda (`accent` no sucesso, `#ff8a80` na falha), imagem 57,6 × 43,2 do slot (a do arquivo; no protótipo, os blocos do jogo), duas linhas de 19,2 px: o resultado em negrito e "Slot N · …" em `muted`.

| Aviso | Linha 1 / linha 2 (pt) | Imagem | Tempo na tela |
| :--- | :--- | :--- | ---: |
| Gravado (Fn+R1) | Estado gravado / Slot 1 · 21:40 (a hora da gravação) | a nova | 2 s |
| Carregado (Fn+L1) | Estado carregado / Slot 2 · 27/11 19:05 (a data do arquivo) | a do slot | 2 s |
| Slot trocado (Fn+◀▶) | ◀ Slot 5 ▶ / 22/11 23:58, ou "Vazio" | a do slot, ou moldura tracejada | 1,5 s (cada toque recomeça a contagem; um aviso só, sem fila) |
| Falha: slot vazio | Nada para carregar / Slot 6 · vazio | "!" num círculo `#ff8a80` | 3 s |
| Falha: erro de gravação | Não foi possível gravar / Slot 3 · erro no cartão | "!" | 3 s |

- **Posição:** canto **inferior esquerdo** (recomendação; é onde o RetroArch punha os avisos, e o centro, o topo com a barra de status e a borda esquerda do brilho já são do sistema). Para comparar: `&aviso=bl|br|tl|tr` ou o seletor "Aviso"; no alto, com a barra de status ligada, o cartão desce para baixo dela (y 40).
- O jogo não pausa e nada escurece; o menu do Lume aberto esconde os avisos (as teclas do Fn de estado não valem com ele aberto). Runner sem save state (port): nenhum aviso.

### (c) O atalho de troca de slot

- **Fn+◀ / Fn+▶ = slot anterior / próximo** (`STATE_SLOT_MINUS` / `STATE_SLOT_PLUS` no RetroArch, a conferir no fixado, tarefa 12.3). Não colide: a tabela de acordes de hoje (`aports/lume-input/ga36.conf` e `r36s.conf`) tem só B, R1, L1, Y, X e Start; o Fn+Volume é tratado à parte e o Fn+Select está reservado; o direcional fica livre com o Fn. Fn+▲▼ ficam livres (reservados para depois).
- Grade fixa: dá a volta em Slot 1..9 (o Auto não entra: só é gravado ao sair). Lista: vai até um slot vazio depois do último usado e volta ao 1.
- **Dica dos acordes (segurar o Fn):** linha nova **"Fn+◀▶ Trocar de slot: Slot N"** entre Fn+L1 e Fn+Y, com o slot atual (o que o Fn+R1 e o Fn+L1 usam). Ordem: Fn+B, Fn+R1, Fn+L1, Fn+◀▶, Fn+Y, Fn+X, Fn+Start.

### Parâmetros da URL (servir a pasta `prototipo/` por HTTP)

- Slots, sobre o Dock (nenhum jogo do catálogo na tela): `index.html?res=640x480&tema=lume|material-escuro|material-claro&idioma=pt-BR|en|es&tela=<estado>`, com `slots-grade` (foco no Slot 1), `slots-grade-vazio` (foco no Slot 4, vazio), `slots-grade-nenhum` (nenhum save), `slots-lista` (foco no Slot 1), `slots-lista-novo` (foco em "Novo slot"), `slots-lista-muitos` (Auto + 14 slots, foco no Slot 10, lista rolada). Mais `&numero=ra`. Pelo caminho normal: grade → A num jogo → "Iniciar de um save state", com a variação do seletor "Slots" ou `&slots=lista`.
- Avisos: `jogo.html?tema=…&idioma=pt|en|es&tela=n-saved|n-loaded|n-slot|n-slot-empty|n-fail-empty|n-fail-write&aviso=bl|br|tl|tr&barra&limpo` (o aviso fica parado na tela); a dica: `&tela=hint`. Ao vivo, em `tela=game`: S = Fn+R1, L = Fn+L1, `,` e `.` = Fn+◀ e Fn+▶; a caixa "Erro de gravação" (ou `&erro`) faz a próxima gravação falhar; `&slot=N` escolhe o slot atual; `&slots=lista` troca o ciclo do Fn+◀▶.

### Régua a 640x480

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). Conferido nos 3 temas × 3 idiomas (6 estados de slots e 7 do jogo em cada): os retângulos são iguais nos três temas, nenhum texto cortado e nada fora dos 640 px.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Folha dos slots (as duas variações) | 16 | 53,2 | 608 | 420,4 | `panel-bg`, fundo `overlay`; abaixo da faixa do cabeçalho (a bateria à vista), 6,4 px acima da borda de baixo |
| Cabeçalho "Jogo de exemplo  Save states · Snes9x" | 28 | 62,8 | 584 | 24 | 19,2 px; nome em negrito, o resto `muted`; "n / N" à direita só na lista |
| Grade: célula Auto / Slot 1 (1ª linha) | 28 / 324 | 93,2 | 288 | 64,2 | passo vertical 69,0 (5 linhas, a última em y 369,2); em foco `sel-bg` / `sel-fg` |
| Grade: imagem (gravado ou moldura vazia) | 34,4 | 98,3 | 72 | 54 | 4:3; vazia com tracejado de 2 px `muted` a 70% |
| Grade: nome + data | 116 | 102,3 | até 196 | 46,1 | 19,2 px; nome peso 600, data `muted` com números tabulares |
| Lista: linha (6 visíveis) | 28 | 93,2 a 379,4 | 268,6 | 54,1 | passo 57,2; miniatura 57,6 × 43,2 em x 34,4 |
| Lista: imagem grande | 309,4 | 93,2 | 302,6 | 226,9 | 4:3, `tile-bg-opaque`; "Novo slot": tracejado com a nota em 19,2 px `muted` |
| Lista: legenda "Slot 10 · 19/11/2026 17:03" | 309,4 | 325,7 | 302,6 | 24 | 19,2 px, números tabulares |
| Rodapé da folha (▲▼ ◀▶ Navegar, A Iniciar ou Começar aqui, B Voltar) | 28 | 439,9 | 584 | 30,6 | as dicas do tema |
| Aviso no canto inferior esquerdo | 12 | 409,2 | 190,5 a 299,6 (pt: 190,5 slot vazio, 236,3 gravado, 275,7 carregado, 290,2 erro; en até 275,7; es até 299,6) | 58,8 | largura máxima 384 |
| Aviso: imagem / textos | 22,4 / 89,6 | 417,0 / 415,5 | 57,6 / até 280 | 43,2 / 46,1 | 2 linhas de 19,2 px |
| Aviso no alto com a barra (`tl` / `tr`) | 12 / 352,3 | 40 | 275,7 | 58,8 | a barra ocupa y 0 a 28 |
| Aviso inferior direito (`br`) | 352,3 | 409,2 | 275,7 | 58,8 | |
| Dica dos acordes com a linha nova (pt) | 171,8 | 83,9 | 296,5 (en 281,1, es 312,2) | 312,2 | 7 linhas de 39,6 px; a linha "Trocar de slot: Slot 1" em y 221,7 |

### Perguntas para o usuário

1. Grade fixa (10 lugares, tudo na tela) ou lista rolável (sem máximo, com "Novo slot")? Recomendação: **grade fixa**: tudo à vista, sem rolar, e o Fn+◀▶ tem um ciclo curto e previsível; 9 slots mais o Auto cobrem o uso num portátil.
2. Numeração começando em 1 (Slot 1 = slot 0 do RetroArch) ou o índice do RetroArch? Recomendação: **começar em 1**.
3. "Começar aqui" num slot vazio (grade) / "Novo slot" (lista): manter? Recomendação: **sim**, é o jeito de escolher onde o Fn+R1 grava sem entrar no jogo primeiro.
4. Canto do aviso e tempos (2 s; 1,5 s na troca; 3 s na falha)? Recomendação: **inferior esquerdo** e esses tempos.
5. Fn+◀▶ para trocar de slot, e Fn+▲▼ livres? Recomendação: **sim**.
6. Fica para depois (não está no protótipo): apagar um slot pelo menu, gravar e carregar também pelo menu do Lume (hoje ele só tem Voltar ao jogo, Encerrar, Reiniciar e Menu do RetroArch).

| Aprovação do usuário no navegador a 640x480 | pendente |
| :--- | :--- |
| Variação dos slots (grade fixa ou lista rolável) | pendente (recomendação: grade fixa, Auto + 9) |
| Posição e tempos do aviso | pendente (recomendação: canto inferior esquerdo; 2 s, 1,5 s, 3 s) |
| Atalho Fn+◀▶ e a linha da dica | pendente (recomendação: sim) |
