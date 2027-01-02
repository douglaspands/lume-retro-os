# Design das telas

> Requisitos do usuário, 2026-11-14.

## Regra de toda confirmação (usuário, 2026-11-17)
- Em todo pedido de confirmação do sistema (launcher, menu do Lume, e o que vier), a opção
  afirmativa (Sim, Desligar, ...) fica **em cima**, ou **à direita** quando as opções ficam lado
  a lado (decisão do usuário de 2026-12-02, pela posição do A no layout da Nintendo; antes era
  à esquerda). A opção segura (Não, Cancelar) fica embaixo ou à esquerda e **começa com o foco**.

## Regra da ordem dos botões na tela (usuário, 2026-12-02)
- Os botões físicos dos consoles seguem o **layout da Nintendo**: A à direita, B embaixo,
  X em cima, Y à esquerda. A ordem dos botões na tela acompanha essa posição: **B à esquerda
  de A** e **Y à esquerda de X**, em todo lugar onde aparecem lado a lado (dicas do rodapé do
  launcher e do menu do Lume, e o que vier). Exemplo do rodapé: "◀▶ Navegar · B Voltar ·
  A Selecionar", em vez de "A Selecionar · B Voltar".
- As setas (◀▶, ▲▼) e o Fn continuam antes dos botões de face.
- Confirmação com as opções lado a lado: a afirmativa (A) à direita (decidido pelo usuário em
  2026-12-02; a regra de confirmação acima foi ajustada). Hoje toda confirmação é vertical.
- Ordem completa no rodapé: as setas, o Fn e os outros botões primeiro, na ordem da tela;
  depois os botões de face na ordem Y, X, B, A.
- Aplicação no código: tarefa 15.8 da change `launcher-adjustments`.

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
- **Contador de jogos "n / N" (mudança pendente de aprovação do usuário, change `launcher-adjustments`, pedido de 2026-11-18):** passa para o **canto inferior direito, logo acima das dicas do rodapé**, numa linha própria entre o nome do jogo em foco e as dicas; vale para a grade e para o resultado da busca (a mesma tela), em todos os temas e idiomas. Posição antiga: no `lume-ui`, no meio do rodapé (teste `footer_centered_and_counter_in_the_middle`); no protótipo, no cabeçalho, à direita, antes do relógio e da bateria. Medido no protótipo a 640x480 (`index.html?res=640x480&tela=clk-grid`), pt-BR, 1 / 24: linha do contador x 0, y 418,7, 640 x 23,0 (texto alinhado à direita, borda direita do texto em x 620,8, largura 54,5, 19,2 px `muted`, números tabulares); nome em foco x 0, y 385,0, 640 x 33,7 (sem mudança de posição em relação à grade menor); dicas x 0, y 441,7, 640 x 38,3. As três linhas se tocam sem sobreposição (contador termina em y 441,7, onde as dicas começam; nome termina em y 418,7). A grade perde 23 px de altura (331,8 em vez de 354,8; y 53,2 até 385,0); as capas continuam em 2 linhas. Conflito com a linha do nome em foco: nenhum, desde que a linha do contador fique entre o nome e as dicas (o nome continua centralizado); com o contador na mesma linha do nome ele cobriria nomes longos, por isso a linha própria. Aprovação do usuário: **aprovado em 2026-12-01**.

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
| Barra de status (cabeçalho do Dock) | 0 | 0 | 640 | 53,2 | 19,2 px (`--fs-s`), altura de linha 1,1, padding lateral 17,3 px; mesma altura do cabeçalho da grade, capturas e arquivos (1,9 × 28 px); margem de baixo −15,8 px, então a área do Dock continua começando em y 37,4 |
| Grupo da bateria (ícone + texto), 82% | 533,2 | 16,0 | 89,5 | 21,1 | cor `--fg` do tema, espaço entre os dois 6,7 px |
| Ícone da bateria | 533,2 | 17,5 | 39,1 | 18,2 | viewBox 30x14, 1 unidade = 1,3 px |
| Texto da porcentagem, 82% | 579,0 | 16,0 | 43,7 | 21,1 | 19,2 px, números tabulares |
| Marca de carga (raio) dentro do ícone | 546,8 | 20,9 | 9,5 | 11,5 | cor `--fg`, contorno de 1,1 unidade na cor `--bg` do tema |

**Altura unificada (change `launcher-adjustments`, decisão 3.1(a) do usuário, 2026-11-30; medido em 2026-11-30):** o cabeçalho do Dock passou a ter a altura do cabeçalho da grade, então a bateria, o relógio e os ícones de Wi-Fi/Bluetooth do Dock ficam no mesmo y das outras telas: o texto desce 9,3 px (y 6,7 → 16,0, altura 24,0 → 21,1, pela altura de linha 1,1 da grade) e o ícone da bateria 7,9 px (y 9,6 → 17,5). O x não muda (bateria do Dock em 533,2; na grade 522,3, pelo padding lateral de 1 em da fonte de 28 px). Os ícones do Dock, o nome em foco e as dicas não se movem (área do Dock em y 37,4, item em foco em y 89,1, nome em y 306,2, dicas em y 441,7, iguais aos de antes). Valores antigos do Dock: barra 37,4 de altura, grupo y 6,7 (altura 24,0), ícone y 9,6, raio y 13,0. As Configurações têm cabeçalho menor (fonte 22,4 px, 42,5 de altura) e a bateria delas fica em y 10,7, x 527,9.
| Aviso de bateria fraca (toast), en | 214,0 | 365,7 | 212,0 | 47,2 | 22,4 px (`--fs-m`), fundo `toast-bg` e texto `toast-fg` do tema, 4 s |
| Aviso, pt-BR ("Bateria fraca 5%") | centrado | 365,7 | 221,5 | 47,2 | idem |
| Aviso, es ("Batería baja 5%") | centrado | 365,7 | 211,2 | 47,2 | idem |

Regras desenhadas e conferidas:
- **A marca não desloca o texto:** o raio é desenhado dentro do corpo do ícone; a largura do texto e a do grupo são iguais carregando, descarregando e cheia (82%: 43,7 e 89,5 px; 100%: 56,2 e 102,0 px; 5%: 31,3 e 77,1 px).
- **Legível nos temas claro e escuro:** o raio usa a cor do texto e um contorno na cor do fundo do tema, então aparece sobre a parte cheia e sobre a vazia (escuro: raio `#E6E0E9` com contorno `#141218`; claro: raio `#1D1B20` com contorno `#FEF7FF`). O seletor do protótipo lista só os dois temas Material; o mecanismo usa `--fg` e `--bg`, que todo tema define.
- **Cheia (100% com `full`):** sem raio, só o ícone cheio; o protótipo e o tema não têm um desenho próprio para "cheia".
- **Aviso:** o toast curto que o tema já tem (posição, fonte e cores dos outros avisos), uma vez por descarga no nível de aviso do serviço de energia (`battery warn=`, 10% desde o P-122) ou menos (`Descarregando`), de novo só depois de carregar ou subir acima dele. Textos: "Bateria fraca N%", "Low battery N%", "Batería baja N%".
- **Durante um jogo (pedido do usuário de 2026-12-23):** o mesmo aviso no cartão de avisos do `lume-menu` (o do estado gravado, 12.3: canto de baixo à esquerda, sobre o jogo que continua rodando, faixa de falha), por 6 s, sobre qualquer runner: título "Bateria fraca N%", linha de baixo "Ligue o carregador" ("Low battery N%" / "Connect the charger", "Batería baja N%" / "Conecte el cargador"). O `lume-run` lê a bateria a cada 30 s (a primeira vez 10 s depois de o jogo abrir) e avisa uma vez por descarga dentro do jogo (`lowbat.rs`).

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

Protótipo: `prototipo/index.html`. Parâmetros da URL (somados aos de cima): `&tela=sys|sys-grid|sys-sheet|sys-reboot|sys-power|hold|set|set-games|card|card-act|card-ok|card-fail|card-confirm|card-nospare|bri|bri-act|reset|edge|report`, `&cartao=idle|ok|fail` e `&sobra=0` (revisão 15.3 de 2026-12-02: "Otimizar agora" pede confirmação e reinicia, a otimização completa roda no boot; sai o "Verificar no próximo boot"; o espaço sem uso depois da `ROMS` aparece com o caminho pelo PC, opção (c), o console não mexe em partições). Na barra de ferramentas: "Cartão" (resultado da última otimização), Fn toque, Fn segurar (segure o botão do mouse), Fn+Vol ▲▼ e Fn+Select. Teclas: F1 (toque curto = menu do sistema; segurar 500 ms = dica), F2/F3 = Fn+Volume, F4 = Fn+Select.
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
| Relógio A na Dock | 463,1 | 16,0 | 54,8 | 21,1 | 19,2 px; a bateria fica em x 533,2, y 16,0 (89,5 x 21,1). Antes da decisão (a) de 2026-11-30: y 6,7, altura 24,0 |
| Relógio A na grade e busca | 452,2 | 16,0 | 54,8 | 21,1 | idem; a bateria nesses cabeçalhos fica em x 522,3, y 16,0 (89,7 x 21,1) |
| Relógio A nas Configurações | 457,8 | 10,7 | 54,8 | 21,1 | cabeçalho de 42,5 px (fonte 22,4 px); bateria em x 527,9, y 10,7 (medido em 2026-11-30; a linha antiga juntava as Configurações à grade) |
| Relógio B na Dock | 17,3 | 16,0 | 54,8 | 21,1 | os ícones de Wi-Fi e Bluetooth passam a começar em x 87,4 (y 16,0). Antes: y 6,7, altura 24,0 |
| Relógio B na grade e busca | 28,0 | 16,0 | 54,8 | 21,1 | o título passa a começar em x 99,6 |
| Relógio B nas Configurações | 22,4 | 10,7 | 54,8 | 21,1 | idem |
| Relógio C na Dock | 292,6 | 16,0 | 54,8 | 21,1 | centro da tela (320). Antes: y 6,7, altura 24,0 |
| Relógio C na grade e busca | 292,6 | 16,0 | 54,8 | 21,1 | idem |
| Relógio C nas Configurações | 292,6 | 10,7 | 54,8 | 21,1 | idem |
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

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-02** |
| :--- | :--- |
| Posição escolhida pelo usuário (A, B ou C) | **C, centralizado no topo** (trocada pelo usuário em 2026-12-02, depois de ver a B no GA36; antes: B, canto superior esquerdo, escolhida em 2026-11-18). No Rust: centralizado na linha da bateria em todas as telas; o título da grade e das Configurações e a barra de busca terminam 3,2 em antes do meio (ou 1 em antes do relógio) |

### Revisão 15.6 (2026-12-02): o relógio dentro de "Tela" e a hora no jogo

- "Mostrar relógio" sai da lista das Configurações e fica no painel **Tela**, ao lado do "Modo leve" (dois interruptores; ▲▼ escolhem, ◀▶ ou A trocam). A nota "a hora ainda não foi acertada" aparece no painel enquanto a marca da 3.2 não existe. URLs: `&tela=tela` (painel visto da lista), `&tela=clock` (foco em "Mostrar relógio"), `&tela=clock-never`.
- **No jogo**, a hora fica no cabeçalho do menu do Lume (toque no Fn), à direita do nome do jogo, na cor `muted`, 24 h, sem a hora quando "Mostrar relógio" está desligado ou a hora nunca foi acertada (decisão do usuário: opção 1, a recomendada). URLs do `jogo.html`: `&v=menu&hora=21:40` (hora fixa para a régua), `&relogio=off`, `&hora=nunca`.
- A régua dessas telas é tirada na implementação (15.6 código), sobre o protótipo aprovado.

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

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-11** |
| :--- | :--- |
| Variação escolhida (A cor ou B ponto) e cor (âmbar ou vermelho) | **A · cor, em âmbar (`caution`)**, limite `backlight_warn 8` (usuário, 2026-12-11) |

**Implementação (2026-12-12, tarefa 2.4) e as diferenças do protótipo:**
- A linha da borda do sistema é a linha fina de 5 px sem número (decisão do usuário de 2026-11-15, `lume-ui`, `lume-menu` e patch 0011): não há o número do nível nem a caixa do protótipo, então a variação A ali é só o trilho e o preenchimento. O preenchimento abaixo do limite continua na cor `brightness_bar` (branco), não no `accent`. A zona começa em 70% (GA36).
- Nas Configurações a zona começa em 75% da barra, como na régua, mas o valor fica âmbar **a partir de 80%**: o `lume-ui` grava o brilho truncando (`backlight_value`), então 75% ainda é o nível 7; o protótipo supôs o arredondamento do `lume-input`. Com a linha do valor em foco (ajustando, na pílula `sel_bg`), o valor fica em `sel_fg`, porque o âmbar sobre a pílula azul do tema Lume não se lê; a barra continua com a zona.
- Nada se desloca: os retângulos da barra e da linha do valor são os de antes (testes `the_settings_brightness_bar_shows_the_risk_zone` e `the_brightness_line_shows_the_risk_zone_on_the_launcher` do `lume-ui`, `the_brightness_line_shows_the_risk_zone_from_its_percent_up` do `lume-menu`).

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

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-11**, as cinco telas com o tipo de barra recomendado em cada uma (etapas; TRIM indeterminada; `push` por bytes) |
| :--- | :--- |

## Bluetooth nas Configurações (change `launcher-adjustments`, tarefa 7.1; P-67)

Protótipo: `prototipo/index.html`; o painel fica em `prototipo/src/bluetooth.js` (o motor só encaminha as teclas e redesenha), o estilo em `prototipo/bluetooth.css`, a simulação do aparelho em `Lume.system.bt` (`src/system.js`; no aparelho, BlueZ sob demanda, sem processo residente) e os textos no bloco `bt_*` do `src/i18n.js`. O tema `lume` (os `DEFAULTS` de `src/themes.js`, como no `jogo.html`) passou a ser registrado também no `index.html`, se nenhum arquivo de tema o registrar.

**Revisão de 2026-12-01** (pedido do usuário: "facilitar o pareamento, e também a possibilidade de esquecer as conexões para começar novamente"; escolhidos os quatro itens): (a) **"Parear fone" e "Parear controle"**, duas linhas fixas logo abaixo da chave; (b) **busca automática ao abrir o painel**; (c) **reconexão sozinha** do último fone e dos controles pareados ao ligar o Bluetooth (e o console), com os pareamentos guardados no cartão (o lado do sistema é a tarefa 7.4); (d) **"Esquecer todos os aparelhos"** no fim do painel, com a confirmação da regra (afirmativa em cima, Cancelar embaixo com o foco). O Esquecer de um aparelho continua na folha dele.

**Parâmetros da URL** (somados aos de cima; estados congelados, sem temporizador, para a régua): `&tela=bt|bt-off|bt-panel|bt-actions|bt-forget|bt-scan|bt-found|bt-pairing|bt-connected|bt-failed|bt-pad|bt-pad-sheet` e, na revisão, `bt-autoscan|bt-reconnect|bt-pair-phones|bt-pair-pad|bt-pair-pairing|bt-pair-fail|bt-pair-fail-pad|bt-full|bt-forget-all`, com `&tema=lume|material-escuro|material-claro&idioma=pt-BR|en|es&res=640x480`. Exemplo: `index.html?res=640x480&tema=lume&idioma=pt-BR&tela=bt-pair-phones`.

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
| `bt-autoscan` | (b) painel recém-aberto: a busca começou sozinha ("Procurando… 12 s", barra), dois encontrados; foco na chave |
| `bt-reconnect` | (c) Bluetooth recém-ligado: "Reconectando…" no fone e no controle pareados, a busca já correndo ("Aguardando aparelhos…"); foco no fone, com a nota dos pareamentos no cartão |
| `bt-pair-phones` | (a) folha "Parear fone": o passo "Coloque o fone em modo de pareamento.", como fazer, "Procurando… 11 s" com barra, "Cancelar" com o foco |
| `bt-pair-pad` | (a) o mesmo para "Parear controle" (13 s) |
| `bt-pair-pairing` | (a) achou o primeiro fone: o nome e "Pareando…" no lugar da contagem (depois "Conectando…") |
| `bt-pair-fail` | (a) 15 s sem nenhum fone: "Nada encontrado. Coloque em modo de pareamento e tente de novo." (cor `warn`), "Tentar de novo" com o foco, "Cancelar" embaixo |
| `bt-pair-fail-pad` | (a) a mesma falha no modo controle |
| `bt-full` | pior caso da lista: 3 pareados, busca no fim (4 s, barra) com 4 encontrados; foco em "Esquecer todos os aparelhos", lista rolada até ele |
| `bt-forget-all` | (d) confirmação de Esquecer todos: "Esquecer todos" em cima, "Cancelar" embaixo com o foco |

**Fluxo (só controle):** A no item Bluetooth entra no painel; ▲▼ movem (dão a volta: ▲ na chave vai a "Esquecer todos"), A age, B sai do painel (e para a busca). Linhas, de cima para baixo:
- **Bluetooth** Ligado/Desligado: A troca; desligar desconecta tudo e esconde as listas (sem confirmação: volta com um A). Ligar reconecta sozinho o último fone e os controles pareados ("Reconectando…" na linha deles; quem não responder volta a ficar sem estado) e começa a busca. Nota com o foco na chave ligada: "Ao ligar, reconecta sozinho o último fone e os controles."
- **Parear fone** e **Parear controle** (ícone do tipo; nota "Pareia o primeiro fone em modo de pareamento, sem escolher na lista."): A para a busca do painel e abre a folha do modo de pareamento: título, o passo "Coloque o fone (o controle) em modo de pareamento.", como ("Em geral: segure o botão de ligar ou do Bluetooth até a luz piscar." / "Em geral: segure o botão de parear até a luz piscar rápido."), e o estado: "Procurando… N s" com a barra (15 s); o primeiro aparelho **daquele tipo** que aparecer é pareado, confiado e conectado sem escolha ("<nome> Pareando…", "Conectando…"); um aparelho do outro tipo é ignorado. Deu certo: a folha fecha, o aparelho entra em Pareados como "Conectado" com o foco, e o aviso "Conectado a <nome>" ou "Controle: próximo jogador". Nada em 15 s: "Nada encontrado. Coloque em modo de pareamento e tente de novo.", com "Tentar de novo" (foco, A recomeça os 15 s) e "Cancelar"; se o pareamento falhar, a nota de falha de sempre. Durante a busca a única opção é "Cancelar"; B fecha a folha a qualquer momento (cancelar no meio do pareamento desfaz o pareamento).
- **Pareados:** ícone do tipo, nome, "Conectado", "Conectando…" ou "Reconectando…". A abre a folha: Conectar ou Desconectar, e Esquecer; Esquecer abre a confirmação vertical (Esquecer em cima, Cancelar com o foco; Cancelar e B voltam à folha). O foco acompanha o aparelho, não a posição. Nota durante a reconexão: "Reconectando sozinho. Os pareamentos ficam no cartão, mesmo depois de reiniciar."
- **Procurar aparelhos:** começa **sozinha ao abrir o painel** (e ao ligar o Bluetooth); 15 s com contagem regressiva ("Procurando… N s") e barra de progresso logo abaixo; A para a busca, e A de novo recomeça. B (sair do painel) para a busca. Escolher um aparelho também para a busca (o BlueZ pareia melhor sem descoberta).
- **Encontrados:** fones (e caixas de som, A2DP) primeiro, depois controles, depois o resto; dentro do tipo, na ordem em que responderam. Sem nenhum: "Aguardando aparelhos…" durante a busca, "Nenhum aparelho encontrado" no fim. A = parear, confiar e conectar de uma vez: "Pareando…", "Conectando…", e o aparelho sobe para Pareados como "Conectado" (aviso "Conectado a <nome>", ou "Controle: próximo jogador"); se falhar, "Falhou" e a nota "Não pareou. Deixe o aparelho em modo de pareamento e tente de novo."; A tenta de novo.
- **Esquecer todos os aparelhos** (última linha, só com algum pareado, separada da lista como uma seção; nota "Os pareamentos ficam no cartão. Esquecer todos recomeça do zero."): A abre a confirmação vertical "Esquecer todos os aparelhos", "Apaga os N pareamentos do console e do cartão; cada aparelho precisará ser pareado de novo.", com **"Esquecer todos" em cima e "Cancelar" embaixo com o foco**; só ▲▼ movem o foco; Cancelar e B voltam ao painel. Confirmado: tudo desconectado e esquecido, aviso "Todos os aparelhos esquecidos", foco em "Parear fone".
- **Notas no pé do painel** conforme o foco: chave, Parear fone/controle, busca ("A busca dura 15 s; fones aparecem primeiro." / "A para parar a busca."), fone ("Conectado, o som vai para o fone."), controle ("Um controle conectado vira o próximo jogador."), reconexão, falha, Esquecer todos.
- **Ícones** (SVG em `currentColor`, cor `accent`; na linha em foco, a cor do texto do foco): fone de ouvido, controle e "outro" (a runa do Bluetooth). Na folha, o ícone grande no lugar da capa.
- **Barra de status:** "BT" no topo do Dock enquanto houver um aparelho conectado (como antes).

**Régua de 2026-11-30, antes da revisão** (histórico: as linhas novas deslocam a lista; a régua atual é a de 2026-12-01, logo abaixo). Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` dividido pela escala do `#stage`; origem no canto superior esquerdo da tela; 1em = 16 px), nos três temas e nos três idiomas (99 combinações dos 11 primeiros estados, 3 temas e 3 idiomas: nenhum texto cortado, nenhuma lista precisou rolar; `bt-pad-sheet` medido depois, nos três idiomas). Quando não diz o idioma, vale para os três (as medidas não mudam com o tema).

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

### Régua da revisão (2026-12-01)

Medido no protótipo a 640x480, **escala 1:1** (janela de 672 x 630, escala medida = 1 em todas as telas), em 2026-12-01, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). Navegador: **Google Chrome headless (`/opt/google/chrome/chrome --headless=new`) pelo protocolo de depuração**, script de apoio fora do git (`cache/tmp/ruler71r/`). Conferido nos **21 estados × 3 temas × 3 idiomas (189 telas)**: nenhum texto cortado (só os nomes de aparelho têm reticências, de propósito), nada fora dos 640 × 480, nenhum erro de script, o foco sempre inteiro dentro da lista, e as duas confirmações (`bt-forget`, `bt-forget-all`) com a afirmativa em cima e o foco em "Cancelar" embaixo. **Os três temas dão os mesmos retângulos** (só as cores mudam); quando não diz o idioma, vale para os três. As fontes deste Chrome dão linhas de 25,8 px (eram 23,8 na régua de 2026-11-30, sem mudança de CSS), como já visto na régua da 12.1; a comparação com a `lume-ui` deve usar uma única fonte de medida.

Fluxo conferido ao vivo no mesmo Chrome (com os temporizadores): abrir o painel começa a busca; "Parear fone" ignorou o "Controle sem fio" (3 s) e pareou o "Fone esportivo" (5 s), que subiu para Pareados com o foco e o aviso; "Parear controle" sem controle novo deu "Nada encontrado" aos 15 s, ▼ levou o foco a "Cancelar", "Tentar de novo" recomeçou a contagem, B fechou; ▲ na chave deu a volta até "Esquecer todos"; a confirmação abriu com "Cancelar" em foco, A em Cancelar voltou, ▲ e A esqueceram tudo; desligar e ligar mostrou "Reconectando…" nos dois pareados, o fone conectou aos ~2 s e o controle (simulado como desligado) desistiu aos 6 s; B saiu do painel e parou a busca.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Painel | 284,2 | 44,1 | 339,8 | 389 | `panel-bg`; título "Bluetooth" em y 53,7 (311,1 x 22,1) |
| Área da lista | 298,5 | 81,6 | 311,1 | 296,8 | com nota de 2 linhas; 315,8 com nota de 1 linha; rola só o necessário para mostrar o foco |
| Linha "Bluetooth Ligado" (chave) | 298,5 | 81,6 | 311,1 | 25,8 | 16 px |
| "Parear fone" | 298,5 | 109 | 311,1 | 25,8 | 16 px; ícone do fone 20 x 20 em `accent` (no foco, `sel-fg`) |
| "Parear controle" | 298,5 | 136,4 | 311,1 | 25,8 | idem, ícone do controle; passo das linhas 27,4 |
| Rótulo "PAREADOS" | 298,5 | 168,5 | 311,1 | 19 | 13,6 px peso 600, maiúsculas, `muted` |
| Pareados (1º e 2º) | 298,5 | 189,1 e 216,5 | 311,1 | 25,8 | estado à direita em `muted`: "Conectado", "Reconectando…" |
| "Procurar aparelhos" (2 pareados) | 298,5 | 243,9 | 311,1 | 25,8 | busca: "Procurando…" e "N s"; barra em y 274,5 (301,5 x 8,8) |
| "Esquecer todos os aparelhos" (`bt-panel`, sem busca) | 298,5 | 276,9 | 311,1 | 25,8 | 16 px, `fg`; margem de 5,6 px acima, como uma seção |
| Idem em `bt-reconnect` (busca, "Aguardando aparelhos…") | 298,5 | 344,9 | 311,1 | 25,8 | termina em 370,7, dentro da lista (378,4) |
| `bt-autoscan` (busca, 2 encontrados, foco na chave) | — | — | — | — | conteúdo 317 px para 296,8: "Esquecer todos" (y 372,3) fica meio cortado pela borda da lista até o foco descer |
| Pior caso `bt-full` (3 pareados, busca com barra, 4 encontrados) | 298,5 | 352,5 | 311,1 | 25,8 | conteúdo 399 px para 296,8: a lista rola 102 px; "Esquecer todos" com o foco termina em 378,3 |
| Nota no pé do painel, 2 linhas | 298,5 | 385,6 | 311,1 | 38 | 14,4 px `muted`; todas as notas novas cabem em 2 linhas nos três idiomas |
| Folha "Parear fone", busca (pt, en) | 80 | 100 | 480 | 280,1 | ícone grande no lugar da capa (96 de largura, em x 94,4) |
| Folha "Parear fone", busca (es, maior) | 80 | 86,5 | 480 | 307,1 | o "como" em 3 linhas |
| Folha: título | 204,8 | 114,4 | 340,8 | 32,2 | 28 px peso 600 (pt) |
| Folha: o passo ("Coloque o fone em modo de pareamento.") | 204,8 | 149,3 | 340,8 | 54 | 19,2 px peso 500, `fg`; 2 linhas (en controle: 1 linha, 27) |
| Folha: como fazer | 204,8 | 208,1 | 340,8 | 54 | 19,2 px `muted`; 2 linhas (es: 3 linhas, 81) |
| Folha: "Procurando… 11 s" | 204,8 | 273,7 | 340,8 | 27 | 19,2 px, números tabulares; barra em y 304,7 (340,8 x 8,8, `accent`) |
| Folha: "Cancelar" (única opção, com o foco) | 204,8 | 323,5 | 340,8 | 42,2 | 20 px, `sel-bg` |
| Folha pareando (`bt-pair-pairing`, pt) | 80 | 106,4 | 480 | 267,3 | linha "<nome> Pareando…" em y 280 (nome com reticências) |
| Folha falha (`bt-pair-fail`, pt e en) | 80 | 71,8 | 480 | 336,5 | mensagem em `warn` em y 245,5 (2 linhas, 54); "Tentar de novo" (foco) em y 309,5 e "Cancelar" em y 351,6, 42,2 cada |
| Folha falha, pior caso (es) | 80 | 58,3 | 480 | 363,5 | termina em y 421,8; "Reintentar" em y 323, "Cancelar" em y 365,1 |
| Confirmação de Esquecer todos (folha) | 80 | 133,2 | 480 | 213,7 | título 28 px em y 147,6 (451,2 x 32,2, uma linha nos três idiomas); pergunta 19,2 px `muted` em y 182,5, 2 linhas |
| "Esquecer todos" (em cima) | 94,4 | 248,1 | 451,2 | 42,2 | 20 px, `fg` |
| "Cancelar" (embaixo, com o foco) | 94,4 | 290,3 | 451,2 | 42,2 | 20 px, `sel-bg` |
| Confirmação de Esquecer um aparelho (sem mudança) | 80 | 146,7 | 480 | 186,7 | "Esquecer" em y 234,6, "Cancelar" (foco) em y 276,8 |
| Aviso "Controle: próximo jogador" (pt) | 158,6 | 361,7 | 322,8 | 51,2 | en 279,2; es 316 de largura |

Textos (pt / en / es): "Pareados" / "Paired" / "Vinculados"; "Procurar aparelhos" / "Search for devices" / "Buscar dispositivos"; "Pareando…" / "Pairing…" / "Vinculando…"; "Falhou" / "Failed" / "Falló"; "Esquecer" / "Forget" / "Olvidar"; tipos "Fone de ouvido" / "Headphones" / "Auriculares", "Controle" / "Controller" / "Mando", "Outro aparelho" / "Other device" / "Otro dispositivo". Revisão: "Parear fone" / "Pair headphones" / "Vincular auriculares"; "Parear controle" / "Pair controller" / "Vincular mando"; "Reconectando…" / "Reconnecting…" / "Reconectando…"; "Tentar de novo" / "Try again" / "Reintentar"; "Esquecer todos os aparelhos" / "Forget all devices" / "Olvidar todos los dispositivos"; "Esquecer todos" / "Forget all" / "Olvidar todos"; "Todos os aparelhos esquecidos" / "All devices forgotten" / "Todos los dispositivos olvidados" (o resto no bloco `bt_*` do `src/i18n.js`).

Notas para a 7.3 e a 7.4: o modo de pareamento usa a mesma descoberta de 15 s e para a busca do painel (uma descoberta por vez); o filtro de tipo vem da classe do aparelho (A2DP para fone, HID gamepad para controle); a reconexão e os pareamentos no cartão são do sistema (7.4), o painel só mostra o estado; no simulado, o controle pareado "Controle" está desligado (`away`) e desiste da reconexão em 6 s.

### Perguntas para o usuário (revisão de 2026-12-01)
1. **Ordem das linhas:** "Parear fone" e "Parear controle" logo abaixo da chave, antes de Pareados (como está), ou depois de Pareados? Recomendo **como está**: são o caminho fácil e ficam no alto, a dois ▼ da chave.
2. **A busca automática ao abrir lista tudo** (Encontrados com qualquer tipo), como a busca a pedido? Recomendo **sim**: é a mesma lista completa; o caminho sem escolha fica nas duas linhas de Parear.
3. **Ligar o Bluetooth também começa a busca**, além de reconectar? Recomendo **sim** (mesma regra de abrir o painel); a alternativa é só reconectar e buscar a pedido, para poupar bateria.
4. **"Esquecer todos" no fim do painel** (como pedido: ▲ na chave chega nele de uma vez, mas com a busca e muitos encontrados ele fica abaixo da dobra) ou logo depois de Pareados? Recomendo **no fim**, como pedido; aparece só com algum aparelho pareado.
5. **Rótulos da confirmação:** "Esquecer todos" / "Cancelar" (como o Esquecer de um aparelho) ou "Sim" / "Não", como a tarefa cita? Recomendo **"Esquecer todos" / "Cancelar"**: diz o que acontece e segue a confirmação que já existe.
6. **A falha do modo de pareamento** abre com o foco em "Tentar de novo" (A tenta de novo, como pedido), "Cancelar" embaixo. Não é uma confirmação de algo destrutivo, por isso o foco fica na ação; confirma?

Notas de implementação para a 7.3: o aviso curto (`#toast`) ganhou `width: max-content` (no `bluetooth.css`), porque, centrado com `left: 50%`, ele encolhia para a metade direita da tela e quebrava "Controle: próximo jogador" em duas linhas; os avisos de uma linha não mudam de largura. Um fone por vez (uma saída de som, `bluez-alsa`, 7.2): conectar outro desconecta o anterior. Os nomes dos aparelhos do protótipo são inventados.

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-11**, com as recomendações das perguntas 1 a 6 |
| :--- | :--- |

**Na `lume-ui` (7.3, `lume/lume-ui/src/bt.rs`, testes em `lume/lume-ui/tests/bt.rs`):** o painel fala só com o `lume-core::bluetooth` (o `lume-btd`), cada pedido numa thread com tempo limite; o laço só lê as respostas nos seus ticks. Diferenças medidas contra a régua de 2026-12-01, todas de regras já aprovadas da `lume-ui`: o painel das Configurações começa 5,5 px mais abaixo (49,6, margens do usuário de 2026-11-15) e as linhas são as do resto do painel (o tamanho dos itens da lista, 16,8 px, 26,7 de altura a cada 28,3; o protótipo tem 25,8 a cada 27,4), por isso cada elemento fica 0,9 px mais baixo por linha acima dele e 1 px por rótulo; o texto e o ícone entram 0,84 em (312 px; o protótipo põe o ícone a 0,3 em, 303,3); a nota do pé tem o tamanho das linhas (16,8 px, até 3 linhas) em vez de 14,4 px; nas folhas, as linhas de texto têm 24 px (o Chrome da régua dava 27) e as opções 39,2 px (42,2), por isso as folhas de "Parear" e de "Esquecer todos" ficam um pouco mais baixas. Larguras, posições horizontais, a barra da busca (303,3, 301,5 x 8,8) e as folhas de um aparelho (480 x 177,7 em 151,2; a do controle 235,2) batem com a régua.

## Wi-Fi nas Configurações e teclado da senha (change `launcher-adjustments`, tarefa 6.1; P-66)

Protótipo: `prototipo/index.html`, código em `prototipo/src/wifi.js` (painel e teclado), `prototipo/wifi.css` e o backend simulado em `prototipo/src/system.js` (`Lume.system.wifi`: `status`, `setOn`, `saved`, `scan`, `connect`, `disconnect`, `forget`, assíncronos como as chamadas reais numa thread com tempo limite). O tema `lume` (os `DEFAULTS` de `src/themes.js`, igual ao `jogo.html`) entrou no `index.html` por `temas/lume.js`.

**Parâmetros da URL** (somados aos de cima; servir a pasta `prototipo/` por HTTP): `index.html?res=640x480&tema=lume|material-escuro|material-claro&idioma=pt-BR|en|es&tela=<estado>`, com `<estado>`:

| `tela=` | Estado |
| :--- | :--- |
| `wifi` | Item Wi-Fi em foco na lista, painel só em prévia (conectado a "Casa") |
| `wifi-off` | Wi-Fi desligado |
| `wifi-scan` | Procurando redes (congelado; a primeira tecla termina a busca) |
| `wifi-list` | Lista: conectada, salvas e próximas, foco numa rede com cadeado |
| `wifi-kb`, `wifi-kb-upper`, `wifi-kb-sym` | Teclado da senha: minúsculas, maiúsculas, símbolos; desde a revisão de 2026-12-01 a senha aparece em texto |
| `wifi-kb-show` | Igual ao `wifi-kb` (a senha visível virou o padrão); mantido para os links antigos |
| `wifi-kb-hide` | Teclado depois do Select: senha em pontos, a nota diz "Select mostra a senha" |
| `wifi-connecting` | Conectando (congelado; a primeira tecla conclui) |
| `wifi-wrong` | Senha incorreta (folha de confirmação) |
| `wifi-connected` | Conectado à rede nova, com o endereço IP e o aviso curto |
| `wifi-saved` | Folha de uma rede salva: Conectar, Esquecer |
| `wifi-forget` | Confirmação de Esquecer |
| `wifi-noadapter` | Sem adaptador (a caixa "Dongle Wi-Fi" da barra também liga e desliga) |
| `wifi-add` | Revisão de 2026-12-01: o painel rolado até a seção "Adicionar rede", foco em "Arquivo no cartão" |
| `wifi-card` | Folha "Adicionar pelo cartão": a pasta, as duas linhas do arquivo, a nota; um `cafe.txt` espera no cartão (A em "Ler o cartão agora" salva a Cafe_5G e conecta) |
| `wifi-card-err` | A mesma folha com a linha de erro: "vizinho.txt: a senha precisa ter de 8 a 63 caracteres comuns." (o arquivo fica no cartão) |
| `wifi-card-added` | Depois da leitura: Cafe_5G conectada e o aviso "Cartão: Cafe_5G salva" |
| `wifi-wps` | Folha do WPS: "Esperando o roteador…", 87 s, barra em 27,5 % (congelada; a primeira tecla solta a contagem; o simulado conecta à Cafe_5G 6 s depois) |
| `wifi-wps-fail` | WPS sem resposta em 2 min: "Tentar de novo" em cima, "Cancelar" embaixo com o foco |
| `wifi-wps-refused` | WPS recusado pelo roteador, com a mesma escolha |
| `wifi-forget-all-row` | O painel rolado até o fim, foco em "Esquecer todas as redes" |
| `wifi-forget-all` | Confirmação: "Esquecer todas" em cima, "Cancelar" embaixo com o foco |

Redes inventadas: Casa (salva, conectada), Escritorio (salva, fora de alcance), Cafe_5G e Vizinho (com cadeado), Biblioteca (aberta). Senhas do simulado: Cafe_5G `cafe1234`, Vizinho `vizinho9`; qualquer outra dá "Senha incorreta".

**Telas e regras desenhadas:**
- **Lista das Configurações:** o item Wi-Fi fica sempre na lista (antes só aparecia com o adaptador); sem adaptador, o painel diz "Nenhum adaptador Wi-Fi" e A não entra. **Mudado em 2026-12-17 (launcher-adjustments 6.5, pedido do usuário):** o Wi-Fi volta a aparecer só com o adaptador plugado, como o Bluetooth. Plugar ou tirar o dongle com as Configurações abertas mantém o foco no mesmo item; se o item que sumiu tinha o foco, ele vai para a linha seguinte.
- **Painel (à direita, como Cartão e Brilho):** título fixo e corpo que rola sozinho para manter o foco visível. Linhas: chave Wi-Fi (Ligado/Desligado, A ou ◀▶ mudam); seção "Conectado" com o nome em negrito, o sinal e, embaixo, `IP 192.168.0.42` (durante a conexão a seção diz "Conectando…" e o IP fica "—"); "Redes salvas" (nome, cadeado e sinal, ou "fora de alcance"); "Redes próximas" (nome, cadeado se protegida, sinal de 4 barras; "Procurando…" ou "Nenhuma rede encontrada." quando vazia); a ação "Procurar redes"; desde 2026-12-01, a seção "Adicionar rede" ("Botão WPS do roteador", "Arquivo no cartão") e, por último, "Esquecer todas as redes" (só quando há rede salva). ▲▼ movem e dão a volta, B volta à lista. Na prévia (lista das Configurações) as linhas de ação não aparecem.
- **Busca só sob demanda:** uma ao entrar no painel e outra pela ação "Procurar redes"; nada no boot. Ao ligar o Wi-Fi, procura e conecta sozinho à rede salva em alcance de melhor sinal.
- **A numa rede:** próxima com cadeado abre o teclado da senha; próxima aberta conecta direto; salva abre a folha "Conectar / Esquecer"; a conectada abre "Desconectar / Esquecer". As folhas de ação são estreitas e começam no primeiro item; B fecha.
- **Confirmações (regra de 2026-11-17):** "Esquecer a rede X" (Esquecer em cima, Cancelar embaixo com o foco) e "Senha incorreta" ("Tentar de novo" em cima, Cancelar com o foco). Só ▲▼ mudam o foco. "Tentar de novo" reabre o teclado com a senha digitada, para corrigir um erro de digitação.
- **Teclado da senha (tela cheia, as mesmas peças do teclado da busca):** cabeçalho "Senha de Cafe_5G" com cadeado; campo com a senha **em texto** desde a revisão de 2026-12-01 (Select passa para pontos e volta; os últimos 22 caracteres, com "…" antes), o cursor e a contagem "n / 63", mais "mín. 8" enquanto faltar; OK fica apagado abaixo de 8. Camadas: minúsculas (Y ou ⇧ liga as maiúsculas, fixas até desligar) e símbolos (X ou `#+=`; `ABC` volta), com os 95 caracteres ASCII imprimíveis. Linhas: números; qwertyuiop; asdfghjkl; zxcvbnm; ⇧, `#+=`, Espaço, ⌫, OK. Na camada de símbolos: `! @ # $ % ^ & * ( ) ~`, `- _ = + [ ] { } \ | `` ` ``, `; : ' " , . < > / ?`. Controle: d-pad move (◀▶ dão a volta; ▲▼ mantêm a posição relativa entre linhas de tamanhos diferentes), A digita, B apaga (com o campo vazio, volta ao painel), Y maiúsculas, X símbolos, Start conecta, Select esconde ou mostra a senha. No protótipo: o teclado físico digita direto, F6 = Start, F7 = Select (e os botões 9 e 8 do gamepad).
- **Senha:** visível só na tela, enquanto se digita (decisão do usuário, 2026-12-01: errar a senha às cegas no d-pad custa mais do que alguém olhar a tela); o backend recebe a senha só por valor; no aparelho, nunca em argumento de processo nem em log (tarefa 6.2). "Tentar de novo" reabre o teclado com a senha digitada, também visível.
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

### Revisão de 2026-12-01: cadastro mais fácil e começar de novo

Pedido do usuário: "A interface wifi precisa facilitar o cadastro de senha, e também a possibilidade de esquecer as conexões para começar novamente." Escolhidas as cinco ideias (a) a (e), todas no protótipo (`src/wifi.js`, `wifi.css`, `Lume.system.wifi` em `src/system.js` e o bloco `wifi_*` do `src/i18n.js`, separado para a junção com o Bluetooth ficar limpa). O código do `lume-ui` e do `lume-netd` fica para as tarefas 6.3 e 6.4.

**Ordem do painel (Wi-Fi ligado):** chave; Conectado; Redes salvas; Redes próximas; "Procurar redes"; seção **"Adicionar rede"** com "Botão WPS do roteador" e "Arquivo no cartão"; por último **"Esquecer todas as redes"** (afastada 8 px, só quando há rede salva). Com as 5 redes do simulado o corpo passa a rolar (já rolava pelo foco; a régua confere que a linha em foco fica sempre dentro do corpo). Desligado, o painel continua só com a chave e a nota.

**(a) Arquivo no cartão.** No PC, o usuário cria um arquivo de texto `.txt` (qualquer nome) em `ROMS/system/network/`:

```
rede = MinhaRede
senha = minhasenha
```

- Formato tolerante: linhas `chave = valor` ou `chave: valor`; chaves sem diferença de maiúsculas, em en, pt ou es (`name`/`ssid`/`network`/`nome`/`rede`/`nombre`/`red` para o nome; `password`/`pass`/`psk`/`key`/`senha`/`contraseña`/`contrasena`/`clave` para a senha); espaços nas pontas ignorados; aspas opcionais (para um nome com espaço na ponta); UTF-8 com ou sem BOM; fim de linha do Windows ou do Linux; linhas com `#` e linhas sem `=`/`:` ignoradas. Sem linha de senha = rede aberta. Cada linha de nome começa uma rede nova, então um arquivo pode ter várias.
- Regras iguais às do `lume-core` (`valid_psk`, `SSID_MAX`): nome de 1 a 32 bytes; senha de 8 a 63 caracteres ASCII imprimíveis ou 64 dígitos hexadecimais.
- Sem choque com o que o `lume-netd` guarda na mesma pasta: ele usa `<ssid em hex>.wifi` e `radio` (ver `aports/lume-net/files/usr/libexec/lume/netd`); a entrada é só `*.txt`. Um `.txt` sem linha de nome não é arquivo de rede (o `LEIA-ME.txt` que a imagem pode pôr ali, por exemplo) e fica intocado.
- Quando é lido: ao abrir o painel, ao ligar o Wi-Fi e pela ação "Ler o cartão agora" da folha. Cada arquivo bom vira rede salva (o `<hex>.wifi` do `lume-netd`) e **o arquivo de entrada é apagado do cartão** depois de salvo, para a senha não ficar em dois lugares. O aviso diz "Cartão: MinhaRede salva"; se a rede estiver em alcance, conecta sozinha (mesmo trocando a atual: quem escreveu o arquivo pediu essa rede; ver as perguntas).
- Arquivo com erro: **fica no cartão** para ser corrigido no PC; o aviso "Arquivo do cartão com erro" e, na folha, a linha em `warn` "vizinho.txt: a senha precisa ter de 8 a 63 caracteres comuns." (ou "o nome da rede falta ou passa de 32 caracteres."). A senha errada (de 8 a 63, mas não a do roteador) só aparece ao conectar, como "Senha incorreta".
- A folha "Adicionar pelo cartão" (A na linha "Arquivo no cartão") explica a pasta, mostra as duas linhas com as chaves e o exemplo no idioma da tela (pt `rede`/`senha`, en `name`/`password`, es `red`/`contraseña`) e a nota "O Lume lê o arquivo ao abrir este painel e ao ligar o Wi-Fi: a rede fica salva, conecta sozinha e o arquivo sai do cartão." Opções: "Ler o cartão agora" (com o foco: não é confirmação, nada se perde) e "Fechar"; B fecha. Com uma rede salva, a folha fecha sozinha; com erro, fica aberta mostrando o erro.
- No aparelho (6.4): o `lume-netd` (root) lê os `.txt`, valida, grava o `<hex>.wifi`, apaga a entrada e responde ao `lume-ui` só com os nomes salvos e os erros (o nome do arquivo e o motivo); a senha nunca volta pelo pedido nem entra em log.

**(b) WPS (botão do roteador).** A em "Botão WPS do roteador" abre a folha "Conectar pelo WPS": "Aperte o botão WPS do roteador. O Lume espera até 2 min.", a linha "Esperando o roteador…" com a contagem regressiva em segundos à direita (números tabulares) e a barra de progresso (tempo passado / 120 s, `accent` sobre `muted` a 30 %), e a opção única "Cancelar" com o foco (A ou B cancelam). Conectou: a folha fecha, a rede entra em "Conectado" e nas salvas, aviso "Conectado a <rede>". Passaram os 120 s: folha "O WPS não conectou" / "O roteador não respondeu em 2 min. Aperte o botão WPS e tente de novo."; recusado: "O roteador recusou. Se o WPS estiver desligado nele, use a senha ou o arquivo no cartão."; nos dois, "Tentar de novo" em cima e "Cancelar" embaixo com o foco. Simulado: `Lume.system.wifi.wps(cb)` devolve a função de cancelar; `sim.wps = 'ok'|'timeout'|'refused'`, conecta à Cafe_5G 6 s depois no `ok`. No aparelho, o caminho (o `wpa_cli wps_pbc` por trás do NetworkManager ou o suporte a WPS do `nmcli`) fica para a 6.4, que precisa provar com o dongle.

**(c) Teclado USB ou Bluetooth.** Um teclado físico digita direto no campo da senha (no aparelho: teclas imprimíveis digitam, Backspace apaga, Enter = OK, Esc = voltar). A tela diz isso numa linha `muted` de 14,4 px entre o campo e as teclas: "**Select** oculta a senha · Um teclado USB ou Bluetooth também digita aqui." No protótipo, o teclado do PC faz esse papel (Enter e Esc continuam A e B do protótipo).

**(d) Senha visível ao digitar.** O teclado abre com a senha em texto; Select passa para pontos e volta (a linha de cima diz "Select mostra a senha" quando oculta). O rodapé continua com cinco dicas (A, B, Y, X, Start): com uma sexta ("Select Ocultar") as dicas não cabiam nos 608 px em pt e es e quebravam em duas linhas, por isso o Select foi para a linha da nota. Senha nunca em log nem em argumento de processo (6.2).

**(e) Esquecer todas as redes.** Última linha do painel, só com rede salva. A abre a confirmação "Esquecer todas as redes?" / "Redes salvas: 2. As senhas serão apagadas e o Wi-Fi desconecta.", com **"Esquecer todas" em cima** e **"Cancelar" embaixo com o foco**; só ▲▼ mudam o foco (◀▶ não fazem nada, conferido). Confirmado: todas as salvas e a conexão somem, aviso "Redes esquecidas", foco volta à chave e a linha some. O Esquecer de uma rede (folha da rede) continua igual. No aparelho (6.4): um verbo `forget-all` do `lume-netd` que apaga os perfis e todos os `<hex>.wifi` (o arquivo `radio` fica).

Textos (pt / en / es): "Adicionar rede" / "Add a network" / "Añadir red"; "Botão WPS do roteador" / "Router WPS button" / "Botón WPS del router"; "Arquivo no cartão" / "File on the card" / "Archivo en la tarjeta"; "Esquecer todas as redes" / "Forget all networks" / "Olvidar todas las redes"; "Esquecer todas" / "Forget all" / "Olvidar todas"; "Ler o cartão agora" / "Read the card now" / "Leer la tarjeta ahora"; "Conectar pelo WPS" / "Connect with WPS" / "Conectar con WPS"; "Esperando o roteador…" / "Waiting for the router…" / "Esperando al router…".

Medido em 2026-12-01 no Google Chrome headless (`/opt/google/chrome/chrome --headless=new`, comandado pelo protocolo DevTools com um script Node no `cache/tmp/`), com a pasta `prototipo/` servida em `http://127.0.0.1:8771`, a 640x480 (`&res=640x480`), pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage` dividido pela escala do palco; origem no canto superior esquerdo; 1em = 16 px). Conferidos os 24 estados `wifi*` (os 15 antigos e os 9 novos) × 3 temas (lume, material-escuro, material-claro) × 3 idiomas = 216 combinações: nenhum texto cortado, nada fora dos 640 x 480, a linha em foco sempre dentro da área visível do corpo do painel; nenhum erro de JavaScript. As posições não mudam com o tema e só o aviso curto muda com o idioma. Fluxos conferidos com teclas simuladas: ◀ não move o foco na confirmação, ▲ leva a "Esquecer todas", A esquece tudo; A em "Ler o cartão agora" salva e conecta; o arquivo com erro continua com erro; o WPS conecta 6 s depois de soltar a contagem; "Tentar de novo" reabre a contagem e B cancela; F7 (Select) passa a senha para pontos; o teclado físico digita. Neste Chrome as linhas do painel medem 25,8 px (a tabela de cima, de 2026-11-30, diz 23,8): a diferença vem da fonte do navegador e vale para todas as linhas, antigas e novas.

| Elemento (pt-BR, Material escuro) | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Corpo do painel que rola | 298,5 | 81,6 | 311,1 | 342 | com as 5 redes do simulado, as últimas linhas ficam abaixo e o corpo rola pelo foco |
| Rótulo "Adicionar rede" (`wifi-add`, rolado) | 302,9 | 343,8 | 302,4 | 19 | 14,4 px `muted`, como os outros rótulos |
| "Botão WPS do roteador" / "Arquivo no cartão" (`wifi-add`) | 298,5 | 365,2 / 393,4 | 311,1 | 25,8 | 16 px; em foco `sel-bg` / `sel-fg` |
| "Esquecer todas as redes" (`wifi-forget-all-row`, rolado até o fim) | 298,5 | 398,2 | 311,1 | 25,8 | 16 px; 8 px de folga acima; termina em y 424, dentro do corpo |
| Folha "Adicionar pelo cartão" (`wifi-card`) | 32 | 64,8 | 576 | 350,5 | `panel-bg`, largura das confirmações; termina em y 415,3 |
| Folha: título | 46,4 | 79,1 | 547,2 | 32,2 | 28 px peso 600 |
| Folha: "No PC, crie um arquivo .txt nesta pasta do cartão:" | 46,4 | 114,1 | 547,2 | 27 | 19,2 px `muted`, uma linha nos três idiomas |
| Folha: `ROMS/system/network/` | 46,4 | 145,9 | 547,2 | 29,6 | 16 px monoespaçada, fundo `tile-bg-opaque` |
| Folha: "com estas duas linhas:" | 46,4 | 181,9 | 547,2 | 27 | 19,2 px `muted` |
| Folha: `rede = MinhaRede` / `senha = minhasenha` | 46,4 | 213,7 | 547,2 | 51,2 | 16 px monoespaçada, duas linhas |
| Folha: nota "O Lume lê o arquivo…" | 46,4 | 271,3 | 547,2 | 38 | 14,4 px `muted`, duas linhas nos três idiomas |
| Folha: "Ler o cartão agora" (foco) / "Fechar" | 46,4 | 316,5 / 358,7 | 547,2 | 42,2 | 20 px; foco `sel-bg` |
| Folha com erro (`wifi-card-err`) | 32 | 53,1 | 576 | 373,8 | linha do erro em y 301,9, 547,2 x 19, 14,4 px `warn`; opções em y 328,1 e 370,3; termina em y 426,9 |
| Aviso "Cartão: Cafe_5G salva" (`wifi-card-added`) | 184,2 | 361,7 | 271,7 | 51,2 | toast do tema, uma linha; en "Card: Cafe_5G saved" 258,9; es "Tarjeta: Cafe_5G guardada" 321,7 |
| Folha do WPS (`wifi-wps`) | 32 | 140,7 | 576 | 198,7 | título 28 px em y 155,1; "Aperte o botão WPS…" 19,2 px `muted` em y 190, uma linha |
| WPS: "Esperando o roteador…" e "87 s" | 46,4 | 228,6 | 547,2 | 27 | 19,2 px; contagem à direita em `muted`, números tabulares |
| WPS: barra | 46,4 | 261,2 | 547,2 | 8,8 | trilho `muted` a 30 %, preenchimento `accent` 150,5 px = 33/120 |
| WPS: "Cancelar" (foco, única opção) | 46,4 | 282,8 | 547,2 | 42,2 | 20 px, `sel-bg` |
| Confirmação "Esquecer todas as redes?" e WPS falhou (`wifi-forget-all`, `wifi-wps-fail`, `wifi-wps-refused`) | 32 | 133,2 | 576 | 213,7 | título em y 147,6; texto 19,2 px `muted` em y 182,5, duas linhas (54) nos três idiomas |
| Afirmativa em cima ("Esquecer todas" / "Tentar de novo") / "Cancelar" embaixo com o foco | 46,4 | 248,1 / 290,3 | 547,2 | 42,2 | 20 px; Cancelar em `sel-bg` |
| Teclado: campo da senha (texto visível) | 16 | 49,4 | 608 | 57,6 | `cafe12` em texto: 94,4 px de largura (em pontos, 77,7) |
| Teclado: linha "Select oculta a senha · Um teclado USB ou Bluetooth também digita aqui." | 16 | 114,2 | 608 | 19 | 14,4 px `muted`, "Select" em `fg` peso 600; uma linha nos três idiomas |
| Teclado: linhas de teclas | 16 | 158,4 a 364,4 | 608 | 46,7 | passo 51,5; o bloco centrado desceu com a nota |
| Teclado: rodapé | 16 | 436,4 | 608 | 40,4 | cinco dicas numa linha nos três idiomas (com uma sexta, "Select", quebrava em pt e es) |

**Perguntas para o usuário (com a recomendação):**
1. Formato do arquivo: `rede = ...` / `senha = ...` num `.txt` de qualquer nome, aceitando as chaves em pt, en e es? *Recomendo assim* (o mais fácil de escrever no Bloco de Notas). Alternativa: um único `redes.txt` com várias redes (já funciona: cada linha de nome começa uma rede).
2. O arquivo é apagado do cartão depois de salvo (a senha fica só no `<hex>.wifi` do `lume-netd`)? *Recomendo apagar*; o arquivo com erro fica.
3. A rede do arquivo conecta mesmo quando outra já está conectada? *Recomendo sim* (quem escreveu o arquivo quer essa rede); a outra opção é só salvar e conectar quando não houver conexão.
4. Tempo do WPS: 2 min (a janela do botão nos roteadores)? *Recomendo 120 s*, com a contagem e a barra.
5. Na folha do cartão, o foco começa em "Ler o cartão agora" (não é confirmação, nada se perde)? *Recomendo sim*; "Fechar" embaixo e B também fecha.
6. "Esquecer todas as redes" também com o Wi-Fi desligado? *Recomendo não por enquanto* (desligado, o painel só mostra a chave); se quiser começar de novo sem ligar o rádio, a linha pode aparecer ali também.
7. Pôr na imagem um `LEIA-ME.txt` em `ROMS/system/network/` com o mesmo exemplo? *Recomendo sim* (é ignorado na leitura por não ter linha de nome).

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-11**, com as recomendações das perguntas 1 a 7 |
| :--- | :--- |

**Na `lume-ui` (tarefa 6.3, `lume/lume-ui/src/app/wifi_panel.rs`).** Cada chamada ao `lume-core::wifi` roda numa thread (`in_thread`, `wps_run`); o laço da tela só recolhe as respostas nos ticks (a cada 50 ms enquanto há chamada fora) e desiste da que passa do tempo dela (o do `Client` mais 5 s), com o aviso "O Wi-Fi não respondeu". Diferenças em relação ao protótipo, todas de propósito:
- **Medidas das Configurações:** as linhas do painel são as da `lume-ui` (1,669 em a cada 1,769 em, texto de 16,8 px a 0,84 em da borda, a regra de um só tamanho de 2026-11-15); os rótulos de seção, a linha do IP e as notas ficam nesse tamanho, em `muted` (no protótipo, 14,4 px). As folhas usam as linhas de 2,45 em (39,2 px) de todas as folhas da `lume-ui` (o Chrome da régua de 2026-12-01 dá 42,2).
- **SSH pela rede (D18)** continua no painel: a chave, o comando, o código e "Gerar novo código", depois de "Adicionar rede" e antes de "Esquecer todas as redes" (que segue a última); com o Wi-Fi desligado, logo abaixo da nota.
- **Item Wi-Fi sempre na lista** (o primeiro): as réguas da lista das Configurações desceram uma linha. Desde a 6.5 (2026-12-17) ele só aparece com o adaptador; o teste da régua mede a lista com um adaptador plugado, como o protótipo.
- **Chave no foco:** como `sel_bg` é o `accent` nos temas, a chave na linha em foco usa `sel_fg` (trilho) e `sel_bg` (bolinha).
- **Confirmações:** ▲ e ▼ escolhem a opção de cima e a de baixo, sem dar a volta (como as do menu do sistema).
- **Folha do cartão:** sem fonte monoespaçada na imagem, a pasta e as linhas do exemplo usam a Roboto.
- **Teclado físico:** o leitor de entrada entrega as teclas de teclado (códigos abaixo de 0x100) como teclas; com o teclado da senha aberto elas digitam (layout US, com Shift e Caps Lock do próprio teclado), Backspace apaga, Enter é OK e Esc volta ao painel; fora dele cada tecla continua sendo o botão de antes. O Shift direito (Select na VM) não troca a senha para pontos enquanto se digita.
- **Ligar o Wi-Fi** procura e lê o cartão; a conexão à rede salva fica com a autoconexão do NetworkManager (perfis com `autoconnect`), sem um segundo pedido da tela.
- **Rede do cartão com a senha errada:** abre a folha "Senha incorreta"; "Tentar de novo" abre o teclado vazio (a senha do arquivo não volta para a tela).
- **WPS logo depois de cancelar:** A em "Botão WPS do roteador" espera o anterior terminar (cerca de 1 s).

## Modo avançado (change `launcher-adjustments`, tarefa 8.1; P-101)

Protótipo: `prototipo/index.html`. O "Modo avançado" é o **último item das Configurações** (depois de Games), desligado de fábrica. Ligado, o menu do RetroArch durante o jogo deixa de ficar preso ao Menu rápido (a `lume_menu_lock` da `device-fixes` 9.9 desligada e os itens da tela principal de volta, tarefa 8.2), a partir do próximo jogo.

**Telas:**
- **Painel** (item em foco): título "Modo avançado", linhas Desligado / Ligado (a atual com ✓ e `sel-bg`, como o painel Tela), nota do estado ("Durante o jogo, o menu do RetroArch fica no Menu rápido." ou "Menu completo do RetroArch durante o jogo.") seguida de "Vale a partir do próximo jogo." e a nota "◀ ▶ para ajustar". ◀, ▶ ou A mudam o valor.
- **Ligar → confirmação vertical:** título "Ligar o modo avançado?", o aviso em três linhas com marcador (menu completo do RetroArch durante o jogo, não só o Menu rápido; uma mudança errada no RetroArch afeta todos os jogos; vale a partir do próximo jogo), depois "Também libera (a decidir):" com os candidatos abaixo em etiquetas tracejadas (marcador de lugar, fáceis de trocar), e as opções **Ligar em cima, Cancelar embaixo com o foco**; só ▲▼ movem o foco, B ou Cancelar deixam como estava.
- **Desligar → direto, sem confirmação (recomendado):** volta à trava na hora, com o aviso curto "Avançado: Desligado"; é a volta ao estado seguro, não perde nada e se desfaz com o mesmo item. Para comparar, `&avdesl=confirma` mostra a variante com confirmação ("Desligar o modo avançado?", "O menu do RetroArch volta a ficar no Menu rápido.", "Vale a partir do próximo jogo.", Desligar em cima, Cancelar com o foco).
- **Aviso curto** depois de mudar: "Avançado: Ligado" / "Avançado: Desligado" (en "Advanced: On/Off", es "Avanzado: Activado/Desactivado"), uma linha nos três idiomas.

**Parâmetros da URL** (somados aos de cima; o estado vindo da URL não é gravado): `&tela=adv|adv-on|adv-confirm|adv-confirm-off|adv-toast-on|adv-toast-off`, `&avancado=on|off` (estado inicial), `&avextra=ra,lang,notif,ssh,power` (quais candidatos aparecem no aviso, na ordem dada) ou `&avextra=none`, `&avdesl=confirma` (desligar também pede confirmação). Temas: `&tema=lume|material-escuro|material-claro` (o tema `lume` entrou no `index.html` por `temas/lume.js`, depois dos Material; era os `DEFAULTS` de `src/themes.js` e, desde a 1.3, espelha o `theme.toml` da imagem, então o padrão do protótipo continua o Material escuro). Exemplo: `index.html?res=640x480&tema=lume&idioma=pt-BR&tela=adv-confirm`.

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

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-11** |
| :--- | :--- |
| Candidatos que o modo libera | **`ra` e `notif`**; `lang` não (o idioma fica escondido mesmo no modo, 9.1 (b)); `ssh` e `power` para depois (usuário, 2026-12-11) |
| Desligar com ou sem confirmação | **sem confirmação** (usuário, 2026-12-11) |

Implementado no `lume-ui` na tarefa 8.2 (teste `advanced_confirmation_matches_the_prototype_ruler`):
o título "Também libera:" sem o "(a decidir)" e só as duas etiquetas aprovadas ("RetroArch nas
Configurações", "Avisos do RetroArch"), com borda contínua (a tracejada marcava os candidatos);
numa linha só, a folha fica 29,3 px mais baixa que a da régua e continua centrada. As linhas do
aviso quebram pela largura da fonte do aparelho (em pt o 2º item também quebra, +24 px). No painel,
a nota do estado e o "Vale a partir do próximo jogo." usam o tamanho único das linhas do painel do
`lume-ui` (pedido de 2026-11-15), não os 14,4 px do protótipo, e o rodapé dentro do painel é
"▲▼ Navegar, ◀▶ para ajustar, B Voltar" (na lista, "▲▼ Navegar, A Abrir, B Voltar", como os outros
itens). Com o modo ligado, o item **RetroArch** entra antes do Modo avançado, com uma linha "Abrir
o menu do RetroArch" (A) e a nota "Ajustes do RetroArch para todos os jogos, sem abrir um jogo.".

## Dock com as cores de cada console (change `launcher-adjustments`, tarefa 1.3; D5, D6)

Protótipo: `prototipo/index.html`. O tema `lume` do protótipo (`temas/lume.js`) agora espelha o `themes/lume/theme.toml` da imagem: herda do Material escuro (formas, tamanhos, posições), tem os tons azuis do Lume TV nos tokens gerais e a tabela `systems` com as cores por console da tarefa 1.4, copiada do `[systems.*]` (os nomes usam `-` onde o TOML usa `_`). Os dois arquivos precisam ficar iguais; nenhum valor é derivado.

- **Desenho:** o tile do sistema usa `icon-bg` e a sigla `icon-fg`; em foco, `icon-sel-bg` e `icon-sel-fg` (o par invertido). A resolução é a do `lume-ui` (D6), uma chave por vez: `systems.<id>.<chave>` do tema e da cadeia `extends`, depois o token geral. No protótipo, `Lume.themes.systemTokens(tema, id)` devolve só as chaves do sistema, e o `buildDock` as põe no próprio item (as outras herdam do palco).
- **Sem tabela** (só Favoritos, Arquivos, Fotos e Configurações; desde a tarefa 14.1 todos os sistemas do catálogo têm cores): os tokens gerais do tema, `icon_bg` `#1A252F` com `icon_fg` `#F2F5F7`; em foco `#4DB3FF` com `#0F171E`.
- **Temas Material:** sem tabela; todos os itens com a cor geral, como antes (conferido: nenhum item recebe cor própria, um só conjunto de cores no Material escuro, `#2B2930`/`#E6E0E9`, foco `#4F378B`/`#EADDFF`).
- **Sem logotipos:** o protótipo mostra a sigla do catálogo (`abbr` do `systems.json`); nenhum arquivo de logo entra no repositório. Com um `catalog.js` local que tenha logos, o `<img>` ainda usa o `logo-filter` do tema e não a cor do sistema (a máscara pintada com `icon_fg` é do `lume-ui`, D6).
- **Validação no protótipo** (como D6): chave fora das quatro vira aviso no console e é ignorada; cor inválida vira erro e a chave cai para a herdada.

**Parâmetros da URL** (somados aos de cima; não são gravados): `&consoles=catalogo` mostra os sistemas do catálogo (30 desde a `msx-core` 2.5; falta o `doom`) da imagem (`lume-games` `systems.json`: id, nome e sigla, sem jogos reais) no lugar dos 4 de demonstração; `&dock=<id do sistema>` abre o Dock com o foco nele. Exemplos (servir a pasta `prototipo/` por HTTP):
- Lume: `index.html?res=640x480&tema=lume&consoles=catalogo&dock=snes&idioma=pt-BR` (trocar `dock=` por `nes`, `megadrive`, `cps1`, `neogeo`, `psx`, `love`, `gba`).
- Material escuro (comparação, uma cor só): `index.html?res=640x480&tema=material-escuro&consoles=catalogo&dock=snes&idioma=pt-BR`.
- Idiomas: `&idioma=en` e `&idioma=es` (só o nome em foco, "24 juegos" e as dicas mudam; as siglas e as cores não). Outras telas: `&res=854x480` e `&res=720x720`.

### Cores por sistema (do `theme.toml`)

Contraste pela fórmula do WCAG 2.x, calculado no protótipo em 2026-11-30. "Fundo" é o contraste do tile (`icon_bg`) contra o `bg` do tema (`#0F171E`), só para informação (o teste da 1.4 exige 3:1 entre sigla e tile).

| Sistema (sigla) | `icon_bg` / `icon_fg` | Foco `icon_sel_bg` / `icon_sel_fg` | Contraste sigla/tile (foco igual) | Tile/fundo | Fonte (comentário do `theme.toml`) |
| :--- | :--- | :--- | ---: | ---: | :--- |
| nes (NES) | `#e60012` / `#ffffff` | `#ffffff` / `#e60012` | 4,80 | 3,76 | vermelho do logo Nintendo em www.nintendo.co.jp (folha de estilo do site) |
| snes (SNES) | `#4f43ae` / `#ffffff` | `#ffffff` / `#4f43ae` | 7,65 | 2,36 | **não confirmada**: roxo do logo norte-americano do Super NES, do exemplo da D6; sem guia de marca nem arquivo oficial |
| mastersystem (SMS), gamegear (GG), sg1000 (SG), megadrive (MD), segacd (SCD), sega32x (32X) | `#117bbd` / `#ffffff` | `#ffffff` / `#117bbd` | 4,57 | 3,95 | logo SEGA no cabeçalho de www.sega.co.jp (vetor, `#117bbd`); o mesmo azul para todos os Sega |
| saturn (SAT) | `#7b2d8e` / `#ffffff` | `#ffffff` / `#7b2d8e` | 8,05 | 2,25 | paleta Lume (`saturn-emulator` 3.1): nenhuma cor publicada pela marca foi lida, e o azul SEGA já serve a sete sistemas; violeta próprio |
| cps1 (CPS1), cps2 (CPS2), cps3 (CPS3) | `#15359e` / `#fdd400` | `#fdd400` / `#15359e` | 7,17 | 1,75 | ícone do logo CAPCOM em www.capcom.com (raster amostrado; marca US 85538272 reivindica azul e amarelo) |
| neogeo (NEO) | `#0080bf` / `#ffffff` | `#ffffff` / `#0080bf` | 4,34 | 4,17 | logo NEOGEO mini em snk-corp.co.jp/us/neogeomini (vetor; o dourado `#828056` ficou de fora, abaixo de 3:1) |
| psx (PS1) | `#0070d1` / `#ffffff` | `#ffffff` / `#0070d1` | 4,95 | 3,65 | logo PlayStation na barra de www.playstation.com (vetor, `#0070d1`) |
| love (LÖVE) | `#e74a99` / `#ffffff` | `#ffffff` / `#e74a99` | 3,60 | 5,03 | ícone do LÖVE no pacote oficial love2d.org/logos.zip (metade rosa; branco no azul `#27aae1` fica abaixo de 3:1) |
| gb (GB) | `#e60012` / `#ffffff` | `#ffffff` / `#e60012` | 4,80 | 3,76 | vermelho Nintendo de www.nintendo.co.jp (como nes); o logo GAME BOY da página da Nintendo (`n02/dmg/gblogo.gif`) é branco, sem cor |
| gbc (GBC) | `#009494` / `#ffffff` | `#ffffff` / `#009494` | 3,71 | 4,88 | logo GAME BOY COLOR em www.nintendo.co.jp/n02/dmg/hardware/color/ (raster amostrado); das cinco letras de COLOR, o verde-azulado, que nenhum outro sistema usa |
| gba (GBA) | `#13007c` / `#ffffff` | `#ffffff` / `#13007c` | 15,92 | 1,14 | logo GAME BOY ADVANCE em www.nintendo.co.jp/n08/ (`gba_hlogo.gif`, raster amostrado, anil) |
| wonderswan (WS) | `#e60012` / `#ffffff` | `#ffffff` / `#e60012` | 4,80 | 3,76 | vermelho do logo da Bandai em www.bandai.co.jp (`images/renew/common/logo_bandai.png`, raster amostrado; `wonderswan-core` D7); nenhum arquivo oficial do logo WonderSwan com a cor foi lido; é o mesmo valor do vermelho Nintendo |
| ngp (NGP) | `#052468` / `#ffffff` | `#ffffff` / `#052468` | 14,40 | 1,26 | azul-marinho da placa do logo NEOGEO POCKET COLOR SELECTION na página da SNK (snk-corp.co.jp/us/games/ngpcs, `img/common/ngpcs_sidelogo.png`, raster amostrado: a cor mais comum; `neogeo-pocket-core` D9); fora de foco o tile quase some contra o fundo, como o do GBA |
| ngpc (NGPC) | `#0097e0` / `#ffffff` | `#ffffff` / `#0097e0` | 3,23 | 5,60 | azul da marca SNK no logo do Neo Geo Pocket Color do tema do cartão (arquivo vetorial; `neogeo-pocket-core` D2) |
| tamagotchi (TAMA) | `#ff8a80` / `#0F171E` | `#F2F5F7` / `#0F171E` | 7.92 (foco 16.51) | 7.92 | paleta Lume (`tamagotchi-core` D2): nenhuma cor publicada pela marca foi lida |
| pcengine (TG16), pcenginecd (TGCD) | `#ee3c20` / `#ffffff` | `#ffffff` / `#ee3c20` | 3,96 | 4,56 | logo PC Engine no site do PC Engine mini da Konami, dona atual da marca (www.konami.com/games/pcemini/, raster amostrado); o mesmo vermelho para o CD |
| atari2600 (2600) | `#e41b23` / `#ffffff` | `#ffffff` / `#e41b23` | 4,69 | 3,86 | ícone do logo ATARI em atari-investisseurs.fr, site de investidores da Atari SA (raster amostrado; a folha de estilo do site usa `#e21c2b`); atari.com recusa leitura automática |
| msx (MSX) | `#000000` / `#ffffff` | `#ffffff` / `#000000` | 21,00 | 1,16 | preto e branco do primeiro logo do MSX no tema do cartão (`msx-core` D9) |
| msx2 (MSX2) | `#da0b17` / `#ffffff` | `#ffffff` / `#da0b17` | 5,20 | 3,48 | vermelho do logo colorido do MSX2 no tema do cartão (`msx-core` D9); nenhum arquivo oficial da marca com o valor foi lido |
| colecovision (COL) | `#ffb74d` / `#0F171E` | `#F2F5F7` / `#0F171E` | 10,44 (foco 16,51) | 10,44 | paleta Lume (`msx-core` D10): nenhuma cor publicada pela marca foi lida (coleco.com não traz logo nem cor do ColecoVision, 2026-12-26); âmbar `caution` como tile, sigla no `bg`, foco no `fg` |
| arcade (ARC) | `#4DB3FF` / `#0F171E` | `#F2F5F7` / `#0F171E` | 7,93 (foco 16,51) | 7,93 | paleta Lume (sem logo de fabricante): `accent` como tile, sigla no `bg`, foco no `fg` |
| ports (PORTS) | `#AEB9C2` / `#0F171E` | `#F2F5F7` / `#0F171E` | 9,05 (foco 16,51) | 9,05 | paleta Lume (sem logo de fabricante): `muted` como tile, sigla no `bg`, foco no `fg` |
| sem tabela (Favoritos, Arquivos, Fotos, Configurações) | `#1A252F` / `#F2F5F7` | `#4DB3FF` / `#0F171E` | 14,21 (foco 7,93) | 1,16 | tokens gerais do tema Lume |

Pontos para a revisão: o tile dos CPS (1,75), o do GBA (1,14) e o tile geral (1,16) quase somem contra o fundo, como os tiles gerais de hoje; o foco de quase todos os sistemas com tabela é **branco**, então o item em foco se distingue pelo tamanho (×1,8) e pela cor da sigla, não pela cor do tile. O tile do arcade fora de foco tem a mesma cor (`#4DB3FF`) do foco dos itens gerais; nes e gb, e pcengine e pcenginecd, ficam com o mesmo par, como os Sega e os CPS.

| Cores dos demais consoles (14.1) | **aprovadas pelo usuário em 2026-12-01** |
| :--- | :--- |
| gb | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=gb&idioma=pt-BR` |
| gbc | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=gbc&idioma=pt-BR` |
| gba | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=gba&idioma=pt-BR` |
| pcengine | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=pcengine&idioma=pt-BR` |
| pcenginecd | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=pcenginecd&idioma=pt-BR` |
| atari2600 | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=atari2600&idioma=pt-BR` |
| arcade | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=arcade&idioma=pt-BR` |
| ports | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=ports&idioma=pt-BR` |

### Régua a 640x480

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage` dividido pela escala; origem no canto superior esquerdo; 1em = 16 px), tema Lume, `&consoles=catalogo`. As cores não mudam nenhum retângulo: o Material escuro e o Lume dão a mesma régua do Dock (o Lume herda as formas e tamanhos dele), e o idioma só muda o texto.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Cabeçalho (barra de status) | 0 | 0 | 640 | 53,2 | ver "Barra de status" acima (altura unificada, decisão 3.1(a)) |
| Bateria, 82% | 533,2 | 16,0 | 89,5 | 21,1 | 19,2 px, `fg` |
| Relógio B / A / C | 17,3 / 463,1 / 292,6 | 16,0 | 54,8 | 21,1 | 19,2 px negrito, `fg` |
| Área do Dock | 0 | 37,4 | 640 | 404,3 | igual à de antes da mudança do cabeçalho |
| Item em foco (ex.: SNES, PS1, NES) | 233,6 | 89,1 | 172,8 | 172,8 | escala 1,8 de 6 em; `icon-sel-bg` do sistema; sigla 26,9 px × 1,8 (48,4 px) peso 800 em `icon-sel-fg` |
| Vizinhos (foco PS1: NEO e LÖVE) | 95,5 e 414,4 | 116,9 | 130,1 | 130,1 | `icon-bg` / `icon-fg` do sistema |
| Segundos vizinhos (foco PS1: CPS3 e PORTS) | 6,0 e 552,5 | 148,4 | 81,5 | 81,5 | idem, opacidade 0,68 |
| Nome em foco | 16 | 306,2 | 608 | 38,6 | 33,6 px (`--fs-xl`), `fg` |
| Contagem ("24 jogos") | 16 | 348,2 | 608 | 27 | 22,4 px, `muted` |
| Rodapé (◀▶ Navegar, A Selecionar, Fn Menu) | 0 | 441,7 | 640 | 38,3 | 19,2 px; en: dicas em x 164,1 / 282,1 / 391,4 |

Outras telas: a 854x480 a régua vertical é a mesma (item em foco em x 340,6); a 720x720 tudo escala 1,125 (cabeçalho 59,8, bateria y 18,0, área do Dock y 42,1, item em foco 194,4 em y 168,9, rodapé y 677,6). Nada corta nem sobrepõe nas três.

| Aprovação do usuário no navegador a 640x480 | **aprovada em 2026-12-01** (Dock do tema Lume com as cores por console, tarefa 1.3) |
| :--- | :--- |
| Cor do SNES (fonte não confirmada) | mantida como está no protótipo (roxo do exemplo da D6), com a aprovação da 1.3 em 2026-12-01 |
| Altura unificada do cabeçalho do Dock (3.1(a)) | ajustada em 2026-11-30; aprovação pendente, junto com a da 3.1 |

### Tema Lume Marcas (14.2)

Tema `lume-marcas` da imagem (en "Lume Brands", pt e es "Lume Marcas"; D12), ao lado do Lume, que continua o padrão. Herda do `lume` (todos os tokens gerais, formas e tamanhos), com os tiles no azul geral do Lume e a sigla de cada console na cor da marca da tabela acima. Arquivos: `themes/lume-marcas/theme.toml` e, no protótipo, `temas/lume-marcas.js` (espelho; os nomes nos três idiomas em `src/i18n.js`, chave `th_lume-marcas`).

- **Herança:** `extends = "lume"`, pedido do usuário. Como a resolução é chave a chave (D6), um sistema que não declarasse `icon_bg` herdaria o tile colorido do Lume; por isso cada sistema declara as quatro chaves: `icon_bg` `#1A252F` e `icon_sel_bg` `#4DB3FF` (os tokens gerais do Lume) e a sigla na cor da marca. A alternativa (herdar do Material escuro e copiar os tokens do Lume) duplicaria os ~20 tokens gerais e se afastaria do Lume a cada ajuste dele; com o `extends`, só o par do tile fica repetido, e um teste confere que ele é igual aos tokens gerais do Lume.
- **Cor da sigla:** a cor do tile do sistema no Lume (a cor da marca). Abaixo de 3:1 sobre o tile `#1A252F`, ela é clareada (luminosidade HLS, mesmo matiz e saturação) até 3:1; abaixo de 3:1 sobre o foco `#4DB3FF`, escurecida até 3:1. O comentário do `theme.toml` dá a original e a derivada.
- **Logos:** a imagem não traz nenhum (D7). Os do usuário vêm só do cartão, em `ROMS/system/lume/themes/lume-marcas/icons/<sistema>.color.png` (pasta só com `icons/`, sem `theme.toml`), desenhados com as cores deles sobre o tile azul; um sistema sem logo mostra a sigla na cor da marca. Pela cadeia de busca dos logos, um logo em `themes/lume/icons/` também vale no Lume Marcas quando ele não tem o próprio. No protótipo, `logo-set: color` e `logo-filter: none` fazem o papel do `.color.png` com um `catalog.js` local (fora do git); sem ele, as siglas.
- **No aparelho:** o `lume-ui` já carrega o tema, os nomes e os logos do cartão; o Dock pinta tile e sigla com os tokens por sistema só a partir da tarefa 2.1 (até lá, as cores gerais do Lume).

| Sistema (sigla) | Marca (tile no Lume) | `icon_fg` sobre `#1A252F` | Contraste | Foco: `icon_sel_fg` sobre `#4DB3FF` | Contraste | Tom derivado |
| :--- | :--- | :--- | ---: | :--- | ---: | :--- |
| nes (NES), gb (GB) | `#e60012` | `#e60012` | 3,24 | `#b8000e` | 3,02 | foco escurecido |
| snes (SNES) | `#4f43ae` | `#6c62c2` | 3,09 | `#4f43ae` | 3,35 | sigla clareada |
| mastersystem, gamegear, sg1000, megadrive, segacd, sega32x | `#117bbd` | `#117bbd` | 3,40 | `#0d5d8e` | 3,10 | foco escurecido |
| gbc (GBC) | `#009494` | `#009494` | 4,20 | `#006161` | 3,19 | foco escurecido |
| gba (GBA) | `#13007c` | `#694eff` | 3,06 | `#13007c` | 6,98 | sigla clareada |
| wonderswan (WS) | `#e60012` | `#e60012` | 3,24 | `#b8000e` | 3,02 | foco escurecido |
| ngp (NGP) | `#052468` | `#1e61f4` | 3,02 | `#052468` | 6,31 | sigla clareada |
| ngpc (NGPC) | `#0097e0` | `#0097e0` | 4,82 | `#00608e` | 3,01 | foco escurecido |
| tamagotchi (TAMA) | sem marca | `#ff8a80` (`warn`) | 6.82 | `#0F171E` (`bg`) | 7.93 | paleta Lume |
| pcengine (TG16), pcenginecd (TGCD) | `#ee3c20` | `#ee3c20` | 3,93 | `#af230d` | 3,00 | foco escurecido |
| atari2600 (2600) | `#e41b23` | `#e41b23` | 3,32 | `#b2151b` | 3,05 | foco escurecido |
| cps1, cps2, cps3 | `#15359e` | `#3e65e5` | 3,11 | `#15359e` | 4,52 | sigla clareada |
| neogeo (NEO) | `#0080bf` | `#0080bf` | 3,59 | `#005e8c` | 3,09 | foco escurecido |
| psx (PS1) | `#0070d1` | `#0070d1` | 3,14 | `#005aa8` | 3,04 | foco escurecido |
| love (LÖVE) | `#e74a99` | `#e74a99` | 4,33 | `#aa1761` | 3,06 | foco escurecido |
| saturn (SAT) | sem marca | `#a63dc0` (o violeta `#7b2d8e` clareado) | 3,00 | `#7b2d8e` | 3,53 | paleta Lume |
| msx (MSX) | `#000000` | `#ffffff` | 15,56 | `#000000` | 9,21 | branco no normal, preto no foco |
| msx2 (MSX2) | `#da0b17` | `#db0b17` | 3,02 | `#b70913` | 3,01 | sigla clareada e foco escurecido |
| colecovision (COL) | sem marca | `#ffb74d` (`caution`) | 8,99 | `#0F171E` (`bg`) | 7,93 | paleta Lume |
| arcade (ARC) | sem marca | `#4DB3FF` (`accent`) | 6,82 | `#0F171E` (`bg`) | 7,93 | paleta Lume |
| ports (PORTS) | sem marca | `#AEB9C2` (`muted`) | 7,79 | `#0F171E` (`bg`) | 7,93 | paleta Lume |

Ponto para a revisão: várias marcas ficam perto de 3:1 (vermelhos e azuis escuros sobre o azul-escuro do tile), e no foco o tom escurecido sobre o `#4DB3FF` também fica perto de 3:1. Se a leitura ficar fraca, a saída é pedir mais de 3:1 (por exemplo 4,5:1) e derivar tons mais afastados da marca.

| Tema Lume Marcas (14.2) | **aprovado pelo usuário em 2026-12-01**, com o piso de contraste de 3:1 |
| :--- | :--- |
| nes | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=nes&idioma=pt-BR` |
| snes | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=snes&idioma=pt-BR` |
| megadrive | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=megadrive&idioma=pt-BR` |
| gba | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=gba&idioma=pt-BR` |
| cps1 | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=cps1&idioma=pt-BR` |
| psx | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=psx&idioma=pt-BR` |
| arcade | `index.html?res=640x480&tema=lume-marcas&consoles=catalogo&dock=arcade&idioma=pt-BR` |
| Configurações > Tema (en) | `index.html?res=640x480&tema=lume-marcas&idioma=en` |

## Splash de boot com saída pelo R2 (change `launcher-adjustments`, tarefa 11.1; D9, P-12)

Protótipo: `prototipo/carregamento.html?tela=boot` (a tela 1 da 5.1 **é** o splash). Decisões do usuário de 2026-11-30: o R2 vale **em qualquer momento** do splash; uma falha mostra o console sozinha; o boot seguinte volta ao splash.

**Fluxo:**

```
 (U-Boot e kernel, ~1,5 s: tela sem texto)
 initramfs --> splash (etapas da 5.2) --+-- fim do boot --> launcher (sem piscar)
                                        |
         R2 | etapa com erro | shell de emergência
                                        v
     console: log desde o começo, o boot segue em texto até "lume: frontend started"
                                        v
                    launcher; o boot seguinte volta ao splash
```

- **R2 em qualquer momento:** do primeiro desenho do splash (início do initramfs) até o launcher desenhar, inclusive com a barra cheia em "Abrindo o launcher". O console mostra o log **desde o começo** (as linhas do kernel anteriores ao splash, relidas do buffer) e continua recebendo as linhas novas, a mais nova embaixo. No protótipo: tecla **R** (ou `r`), o botão 7 do gamepad (R2 no mapeamento padrão do navegador) ou o botão "R2 (tecla R)" da barra de ferramentas. `&console` sem `progresso` simula o R2 segurado desde o ligar (o console desde o começo). No sistema, um R2 segurado antes do splash existir é lido pelo estado das teclas do evdev quando ele abre.
- **Etapa com erro** (`&falha=etapa`): um serviço do OpenRC falha (no protótipo, `lume-savesync`: `[ !! ]` e ` * ERROR: lume-savesync failed to start`). O console aparece sozinho com a linha do erro embaixo, em destaque (branco sobre vermelho), e o boot continua em texto até o launcher. Com `&fixo=1` (padrão) a linha do erro fica **fixa na última linha** da tela enquanto o log rola acima dela; `&fixo=0` deixa só o destaque dentro do log, que sobe com as linhas seguintes.
- **Shell de emergência** (`&falha=shell`): o initramfs não acha o disco (`lume: ERROR: boot disk not found within 10s`, em destaque), abre o shell (`lume: opening emergency shell on console`) e para no prompt `~ # ` com o cursor piscando. O splash fica parado na etapa 1 até a falha (no protótipo, aos 20% do progresso).
- **Fim:** depois de `lume: frontend started: lume` o console fica até o launcher desenhar (no protótipo, um marcador "Launcher (Dock)" por 2 s) e então começa o boot seguinte, de novo no splash e sem a falha (só aquele boot ficou no console).
- **Dica no splash** (`&dica=`): `discreta` (padrão do protótipo) mostra embaixo, centrada, a tecla **R2** num contorno fino e a palavra "console" (es "consola"), 16 px em `muted`, sem mexer no bloco centrado; `nenhuma` não mostra nada (o R2 continua valendo).

**Parâmetros da URL** (somados aos da 5.1): `?tela=boot&console&falha=etapa|shell&dica=nenhuma|discreta&fonte=8x16|12x22|16x32&fixo=0|1`, com `&tema=lume|material-escuro|material-claro&idioma=pt|en|es&progresso=0..100&limpo`. Com `progresso=N` tudo congela nesse ponto (o console mostra o log até ali; com `falha` e N depois do ponto da falha, o console já aparece sozinho). Na barra de ferramentas (só na tela 1): Falha, Dica, Fonte do console, Erro fixo embaixo, R2 e Novo boot. Exemplos:

| Estado | URL |
| :--- | :--- |
| Splash com a dica discreta | `carregamento.html?tela=boot&dica=discreta` |
| Splash sem dica | `carregamento.html?tela=boot&dica=nenhuma` |
| R2 no meio do boot (congelado) | `carregamento.html?tela=boot&console&progresso=60&limpo` |
| R2 desde o ligar (animado) | `carregamento.html?tela=boot&console` |
| Etapa com erro (animado: splash, troca sozinha, segue até o launcher) | `carregamento.html?tela=boot&falha=etapa` |
| Etapa com erro, linha fixa (régua) | `carregamento.html?tela=boot&falha=etapa&progresso=70&limpo` |
| Shell de emergência | `carregamento.html?tela=boot&falha=shell` |

**O console:** texto puro, sem tema e sem tradução (os logs são em inglês, regra do projeto): fundo preto, texto cinza `#aaa` como o console do kernel, as cores do OpenRC (`*` verde, colchetes azuis, `ok` verde, `!!` vermelho) e o erro em branco sobre `#aa0000`. Grade fixa de células, como o console de framebuffer: colunas = largura ÷ largura da célula, linhas = altura ÷ altura da célula; linha maior que a tela quebra na coluna seguinte; o status do OpenRC fica alinhado à direita, uma coluna antes da borda. As linhas do kernel e do initramfs levam o carimbo `[    1.538412]` do `/dev/kmsg`; as do OpenRC vêm sem carimbo, como na tela. As mensagens inventadas seguem as reais (`lume: ...` do `initramfs/init`, os serviços de `aports/*/etc/init.d`, `lume: frontend started: lume` da `session`), sem número de série nem dado do usuário.

| Fonte (`&fonte=`) | Fonte do kernel | Grade a 640x480 | Sobra | Observação |
| :--- | :--- | :--- | :--- | :--- |
| `8x16` | VGA8x16 (a padrão do kernel nessa resolução) | 80 x 30 | 0 / 0 px | linhas do kernel inteiras, mas letra de 16 px (~1,8 mm no painel de 3,5") |
| `12x22` (**padrão do protótipo, recomendada**) | SUN12x22 | 53 x 21 | 4 px à direita, 18 px embaixo | legível no painel; as linhas longas do kernel quebram em duas |
| `16x32` | TER16x32 | 40 x 15 | 0 / 0 px | grande, mas 15 linhas mostram pouco do log; o status do OpenRC cabe na mesma linha |

### Régua a 640x480

Medido no protótipo a 640x480, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). `ldMeasure()` devolve também o `#con` (colunas, linhas, célula, fonte, espaçamento), a linha mais larga, a última linha do log e a linha fixa do erro. Os três temas e os três idiomas dão os mesmos retângulos no splash (só as cores e a palavra mudam); o console não depende de tema nem de idioma.

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Splash: marca, barra e texto da etapa | — | — | — | — | iguais à tela 1 da 5.1 (marca y 162,4; barra y 248) |
| Dica discreta "R2 console" (bloco do texto) | 272,4 | 443 | 95,1 (es 95,0) | 22 | 16 px `muted`, 1 em acima da borda de baixo; "R2" peso 700 com contorno de 1 px, 32,2 px de largura |
| Console 12x22: célula | 0 | 0 | 12 | 22 | fonte monoespaçada de 18,7 px, espaçamento 0,778 px para cair em 12 px por letra |
| Console 12x22: linha cheia (52 letras + status) | 0 | n x 22 | 623,7 | 22 | a maior linha cabe nos 640 px (53 letras = 635,6 px no shell) |
| Console 12x22: última linha do log, com a linha fixa | 0 | 418 | 640 | 22 | a linha fixa do erro em y 440, altura 22, branco sobre `#aa0000` |
| Console 12x22: última linha do log, sem linha fixa | 0 | 440 | 640 | 22 | 18 px pretos embaixo (480 − 21 x 22) |
| Console 8x16: célula / última linha | 0 | 464 (fixa) / 448 (log) | 8 | 16 | 13,33 px, 80 letras = 639,9 px |
| Console 16x32: célula / última linha | 0 | 448 | 16 | 32 | 26,66 px, 40 letras = 639,9 px |

Varredura no navegador: as três fontes x sem falha, etapa e shell x progresso 0, 10, 30, 59, 70, 85 e 100, com o R2: nenhuma linha passa dos 640 px. Vistos na tela: splash com a dica (Material claro, es), R2 no meio do boot (`lume`, pt, animado até o launcher e o boot seguinte no splash), etapa com erro animada (Material escuro, en, sem dica) e o shell de emergência (8x16 e 12x22).

**Decisões para o usuário:**
- Dica no splash: `discreta` ou `nenhuma` (recomendação: discreta, não custa nada e ensina o atalho).
- Fonte do console: `8x16`, `12x22` ou `16x32` (recomendação: `12x22`; no sistema é a fonte do console do kernel ou a do programa do splash em modo texto, na 11.2).
- Linha do erro fixa embaixo na etapa com erro (`fixo=1`) ou só o destaque dentro do log (`fixo=0`) (recomendação: fixa; a fixa é desenhada pelo programa do splash, o console puro do kernel não teria).

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-11**: dica `discreta`, fonte `12x22`, linha do erro fixa |
| :--- | :--- |

**No sistema (11.2):**
- A linha do kernel dos dois consoles (`board/<console>/kernel.config`) perdeu o `console=tty1`: o kernel não escreve no painel e o `/dev/console` é a serial. Ganhou `fbcon=font:SUN12x22` e `vt.global_cursor_default=0` (fontes `CONFIG_FONTS`, `FONT_SUN12x22`, `FONT_8x16`). A `vm` continua com `console=tty1` e sem splash.
- O splash é o `lume-splash` (C estático, no pacote `lume-bootsel`, em `/bin` do initramfs), iniciado em segundo plano pelo `init` logo depois da proteção da bateria (`initramfs/lib/splash.sh`). Põe o tty1 em `KD_GRAPHICS`, desenha no `/dev/fb0` e só redesenha a barra e a linha de baixo quando a etapa muda. Os textos vêm pré-desenhados com a Roboto do launcher em `aports/lume-bootsel/splash-assets.h` (gerado por `lume/lume-menu/src/splash_assets.rs`), nas cores do tema padrão (`themes/base.toml`). A marca usa a Roboto Bold (o 800 do protótipo não existe na Roboto): o bloco fica ~14 px mais estreito, centrado.
- O idioma do texto da etapa e da dica: o `language` do `ROMS/system/lume/settings.toml`, senão o do build (`BOOT/VERSION`), senão inglês. Antes de o cartão montar (etapa 1) a tela mostra a marca e a barra, sem o texto.
- O splash escreve no tty1 as linhas do `/dev/kmsg` que o console do kernel imprimia (nível abaixo de 6, fixo no `lume-splash` desde a `fast-boot`: o `loglevel=` da linha de comando é só o da serial), como o `dmesg`, e o `rc-tee` escreve lá a saída do OpenRC: o tty1 guarda o mesmo texto do boot verboso, fora da vista. No R2, numa linha `lume: ERROR:`, no shell de emergência, no frontend desistido, na lista de DTB do `lume-bootsel` (que volta à fonte 8x16, para a qual foi feita), sem framebuffer ou com os serviços passando de 120 s, o tty1 volta a `KD_TEXT` e o console aparece. Um serviço do OpenRC que falha vira a linha `lume: ERROR: <serviço> failed to start` no log do kernel (pelo `rc-tee`, com ou sem splash).
- O splash sai quando o launcher desenha (um CRTC do cartão mostra outro framebuffer que não o do fbdev), no máximo 20 s depois de `frontend started`; antes de sair limpa o tty1 (o texto do boot não aparece mais nas trocas de tela). O shell de emergência abre no painel (`setsid -c sh` no tty1) e na serial.
- O splash não escreve no log do kernel: o log do boot tem as mesmas linhas com e sem splash. As mensagens dele (`lume-splash: ...`, com o tempo do desenho) vão para a serial.

## Slots de save state, avisos no jogo e troca de slot pelo Fn (change `launcher-adjustments`, tarefa 12.1; P-121, D10)

Protótipo: a tela de slots do menu do jogo em `prototipo/index.html`, com o código em `prototipo/src/slots.js` (o motor só encaminha as teclas e pede o HTML; o estilo é injetado pelo próprio arquivo); os avisos, a dica do Fn e o menu do Lume com os itens de estado em `prototipo/jogo.html`; os textos no bloco `ss_*` do `src/i18n.js` (en, pt, es; o `jogo.html` passou a carregar o `src/i18n.js` para eles). O jogo de exemplo é "Jogo de exemplo" e as imagens dos slots são blocos desenhados (nenhuma arte de terceiros, nenhum nome de jogo).

Revisão de 2026-12-01 (itens d a f, decisões do usuário "todas as opções de save state disponíveis"): a grade fixa saiu do protótipo (código, seletor "Slots" da barra de ferramentas, estados `slots-grade*` e o parâmetro `&slots=`); ficaram a lista rolável, o apagar slot e os itens de estado no menu do Lume.

### (a) Os slots no menu do jogo: lista rolável (d)

Hoje (`lume-ui`, `Overlay::Slots`): só os slots que existem, lista à esquerda e a imagem do slot em foco à direita, sem data; o protótipo antigo listava "Slot 0, 1, 2, Auto" com a data à direita. Na tela nova cada slot tem **imagem, data e hora** (a data do arquivo, dd/mm hh:mm nos três idiomas, como o resto do protótipo), e o slot **Auto** (o `.state.auto`, gravado ao sair) continua, logo depois do "Novo slot".

- **Lista rolável, sem máximo (decisão do usuário, 2026-12-01):** primeira linha **"Novo slot"** (o primeiro número livre; A começa do início com ele como atual: o Fn+R1 grava nele), depois o Auto e os slots gravados em ordem de número; cada linha com miniatura, nome, data e hora; à direita a imagem grande do slot em foco e, embaixo, "Slot N · dd/mm/aaaa hh:mm"; no "Novo slot", a moldura tracejada com "O jogo começa do início; Fn+R1 grava no Slot N." 6 linhas visíveis, ▲▼ dão a volta, L1/R1 (PgUp/PgDn) pulam 6; ▲ ▼ pequenos no pé da lista quando há mais, e "n / N" no canto do cabeçalho. A num slot gravado (ou no Auto) inicia dele.
- **Apagar um slot (e):** o botão **X** abre a confirmação de sempre, a mesma folha vertical das outras confirmações do protótipo (Desligar, Recomeçar o aprendizado, Acertar a hora): título "Apagar o Slot N?" (ou "Apagar o Auto?"), a linha "dd/mm/aaaa hh:mm · O estado e a imagem saem do cartão.", **"Sim" em cima e "Não" embaixo, com o foco no Não** (regra de toda confirmação). Só ▲▼ mudam a escolha (◀▶ não fazem nada, como na D8); A no Sim apaga o estado e a imagem juntos, a lista se refaz e aparece o aviso curto "Slot N apagado"; A no Não ou B voltam à lista sem mudança, com o foco no mesmo slot. O Auto também pode ser apagado. O "Novo slot" não tem o que apagar: nele o X não faz nada e a dica do X some.
  - **Foco depois de apagar:** fica na mesma posição, que passa a ser o slot seguinte (a lista sobe uma linha); se o apagado era o último, o foco vai para o novo último. O "n / N" e o "Novo slot" (primeiro número livre) se atualizam: apagar o Slot 1 faz o "Novo slot" virar o Slot 1.
  - **Por que X:** no mapa de teclas do protótipo o X é a busca só na grade de jogos e o Y são as opções do console na grade; na folha do jogo e na lista de slots nenhum dos dois tem uso. O X é o botão de ação secundária do Lume (a busca da grade), longe do A (iniciar) na diagonal do losango, o que dificulta apagar por engano; o Y fica livre para algo futuro da folha. No teclado do protótipo o X é `/` ou `Delete`.
  - **Rodapé:** ▲▼ Navegar · A Iniciar (no "Novo slot": Começar aqui) · X Apagar (some no "Novo slot") · B Voltar.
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
| Falha: erro de gravação | Não foi possível gravar / Slot 3 · erro no cartão (ou "cartão cheio") | "!" | 3 s |

- **Posição:** canto **inferior esquerdo** (recomendação; é onde o RetroArch punha os avisos, e o centro, o topo com a barra de status e a borda esquerda do brilho já são do sistema). Para comparar: `&aviso=bl|br|tl|tr` ou o seletor "Aviso"; no alto, com a barra de status ligada, o cartão desce para baixo dela (y 40).
- O jogo não pausa e nada escurece; o menu do Lume aberto esconde os avisos (as teclas do Fn de estado não valem com ele aberto; abrir o menu com um aviso na tela apaga o aviso). Runner sem save state (port): nenhum aviso.

### (b2) Gravar, carregar e escolher o slot pelo menu do Lume (f)

O menu do Lume (o toque no Fn durante o jogo, `lume-run/src/menu.rs`, desenhado pelo `lume-menu`) ganha três itens **no fim** (revisão 12.4, usuário, 2026-12-01):

| Ordem | Item (pt / en / es) | O que faz |
| ---: | :--- | :--- |
| 1 | Encerrar jogo | confirmação (Sim em cima, Não com o foco) |
| 2 | Reiniciar | confirmação |
| 3 | **Gravar estado** / Save state / Guardar estado | fecha o menu **primeiro** (a imagem do slot é a do jogo, não a do menu) e depois grava no slot atual; aviso "Estado gravado" ou "Não foi possível gravar" |
| 4 | **Carregar estado** / Load state / Cargar estado | fecha o menu e carrega o slot atual; aviso "Estado carregado" ou, no slot vazio, "Nada para carregar" |
| 5 | **◀ Slot N ▶**, com a data e hora do slot à direita ou "Vazio" / "Empty" / "Vacío" | ◀▶ trocam o slot atual (o mesmo ciclo do Fn+◀▶: até um vazio depois do último usado, e volta ao 1); A não faz nada; com o foco nele a dica do rodapé troca "A Escolher" por "◀▶ Trocar de slot" |

- **Revisão 12.4 (usuário, 2026-12-01):** saem "Voltar ao jogo" (o toque no Fn já volta ao jogo, e o B também) e "Menu do RetroArch" (o acorde Fn+B continua). Os itens de estado vão para o fim, na ordem Gravar, Carregar, Slot. **O menu lembra o último item** durante o jogo: o próximo toque no Fn abre nele (fechado pelo B, pelo Fn, por Gravar/Carregar ou depois de uma confirmação); ao sair do jogo volta ao primeiro item, porque cada jogo é um `lume-run` novo. Port: só Encerrar jogo; "não responde": Encerrar jogo e Forçar fechamento (em foco). O texto abaixo descreve a proposta de 12.1 e vale no resto (carregar num slot vazio, alturas).
- **Ordem (proposta de 12.1, substituída pela 12.4):** os três itens de estado logo depois de "Voltar ao jogo" (são as ações de jogo mais usadas no menu) e os quatro itens de 2026-11-17 **na ordem que o usuário aprovou** (Voltar ao jogo, Encerrar jogo, Reiniciar, Menu do RetroArch). A alternativa com o Encerrar no fim (Voltar, Gravar, Carregar, Slot, Reiniciar, Menu do RetroArch, Encerrar jogo) fica no protótipo para comparar: `&ordem=fim` ou o seletor "Ordem". O "Gravar" vem antes do "Carregar" e do slot porque gravar no slot já escolhido é o caso comum; o slot embaixo deles, encostado nos dois, mostra qual slot os dois usam.
- **Carregar num slot vazio (decisão proposta):** o item **não fica apagado**; A fecha o menu e mostra o aviso de falha "Nada para carregar · Slot N · vazio", igual ao Fn+L1. Motivos: a spec pede o aviso de falha ao carregar um slot vazio "pelo menu do Lume ou pelos atalhos do Fn"; um item apagado que muda a cada ◀▶ no slot pisca enquanto o usuário escolhe; e a linha do slot logo abaixo já mostra "Vazio", então o usuário vê antes de apertar.
- **Port (runner sem save state) e "RetroArch não responde":** nenhum dos três itens (o port mostra só Voltar ao jogo e Encerrar jogo, como antes). O menu reserva do RetroArch (`LUME_MENU`) também não os tem (D10).
- **Altura:** com 7 itens a linha do item baixa de 47,2 para 41,2 px (altura de linha 1,3 em vez de 1,6) e o painel perde 12 px de margem de baixo, para o painel (y 57,8 a 422,3) não encostar nas dicas do rodapé (y 433,8). Com 2 a 4 itens (port, confirmações, "não responde") nada muda.
- Os textos dos três itens estão no bloco `ss_*` (`ss_save`, `ss_load`; o slot usa `slot`, `ss_empty` e `ss_slotHint`). Atenção: a dica dos acordes (texto do `lume_core::gametext`) diz "Fn+R1 Salvar estado"; o item novo diz "Gravar estado", como o aviso "Estado gravado". Fica para o usuário decidir se a dica passa a "Gravar estado" também (no `gametext`, na 12.3).

### (c) O atalho de troca de slot

- **Fn+◀ / Fn+▶ = slot anterior / próximo** (`STATE_SLOT_MINUS` / `STATE_SLOT_PLUS` no RetroArch, a conferir no fixado, tarefa 12.3). Não colide: a tabela de acordes de hoje (`aports/lume-input/ga36.conf` e `r36s.conf`) tem só B, R1, L1, Y, X e Start; o Fn+Volume é tratado à parte e o Fn+Select está reservado; o direcional fica livre com o Fn. Fn+▲▼ ficam livres (reservados para depois).
- Ciclo (regra da lista, 2026-12-01): vai até um slot vazio depois do último usado e volta ao 1 (o Auto não entra: só é gravado ao sair). Com os slots de exemplo (1, 2, 3, 5 e 8 gravados): Slot 1 → … → Slot 9 (vazio) → Slot 1. A linha "◀ Slot N ▶" do menu do Lume usa o mesmo ciclo.
- **Dica dos acordes (segurar o Fn):** linha nova **"Fn+◀▶ Trocar de slot: Slot N"** entre Fn+L1 e Fn+Y, com o slot atual (o que o Fn+R1 e o Fn+L1 usam). Ordem: Fn+B, Fn+R1, Fn+L1, Fn+◀▶, Fn+Y, Fn+X, Fn+Start.

### Parâmetros da URL (servir a pasta `prototipo/` por HTTP)

- Slots, sobre o Dock (nenhum jogo do catálogo na tela): `index.html?res=640x480&tema=lume|material-escuro|material-claro&idioma=pt-BR|en|es&tela=<estado>`, com `slots-lista` (foco no Slot 1), `slots-lista-novo` (foco em "Novo slot", sem a dica do X), `slots-lista-auto` (foco no Auto), `slots-lista-muitos` (Auto + 14 slots, foco no Slot 10, lista rolada), `slots-lista-nenhum` (nenhum save: só o "Novo slot"), `slots-lista-apagar` (confirmação de apagar o Slot 1, foco no Não) e `slots-lista-apagar-auto` (a mesma, do Auto). Mais `&numero=ra`. Ao vivo: X (`/` ou `Delete` no teclado) apaga; ▲ e Enter no Sim confirmam. Pelo caminho normal: grade → A num jogo → "Iniciar de um save state". Os estados `slots-grade*` e o `&slots=` saíram (2026-12-01).
- Menu do Lume no jogo: `jogo.html?tema=…&idioma=pt|en|es&tela=<estado>&limpo`, com `menu` (os 7 itens, foco em Voltar ao jogo), `menu-slot` (foco em "◀ Slot N ▶", a dica ◀▶), `menu-vazio` (slot atual vazio, o Slot 4; foco em Carregar estado: Enter mostra a falha), `menu-port` (port: só Voltar ao jogo e Encerrar jogo; o mesmo que `native`), `silent`, `confirm`, `confirm-reset`. Mais `&ordem=fim` (Encerrar no fim) e `&slot=N`. Ao vivo: F1 abre o menu; ←→ na linha do slot trocam; Enter em Gravar ou Carregar fecha o menu e mostra o aviso.
- Avisos: `jogo.html?tema=…&idioma=pt|en|es&tela=n-saved|n-loaded|n-slot|n-slot-empty|n-fail-empty|n-fail-write&aviso=bl|br|tl|tr&barra&limpo` (o aviso fica parado na tela); a dica: `&tela=hint`. Ao vivo, em `tela=game`: S = Fn+R1, L = Fn+L1, `,` e `.` = Fn+◀ e Fn+▶; a caixa "Erro de gravação" (ou `&erro`) faz a próxima gravação falhar; `&slot=N` escolhe o slot atual.

### Régua a 640x480

Medido no protótipo a 640x480, escala 1:1, em 2026-11-30, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). Conferido nos 3 temas × 3 idiomas (6 estados de slots e 7 do jogo em cada): os retângulos são iguais nos três temas, nenhum texto cortado e nada fora dos 640 px. As linhas da grade fixa saíram da tabela com a grade (2026-12-01).

| Elemento | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Folha dos slots | 16 | 53,2 | 608 | 420,4 | `panel-bg`, fundo `overlay`; abaixo da faixa do cabeçalho (a bateria à vista), 6,4 px acima da borda de baixo |
| Cabeçalho "Jogo de exemplo  Save states · Snes9x" | 28 | 62,8 | 584 | 24 | 19,2 px; nome em negrito, o resto `muted`; "n / N" à direita |
| Lista: linha (6 visíveis) | 28 | 93,2 a 379,4 | 268,6 | 54,1 | passo 57,2; miniatura 57,6 × 43,2 em x 34,4 |
| Lista: imagem grande | 309,4 | 93,2 | 302,6 | 226,9 | 4:3, `tile-bg-opaque`; "Novo slot": tracejado com a nota em 19,2 px `muted` |
| Lista: legenda "Slot 10 · 19/11/2026 17:03" | 309,4 | 325,7 | 302,6 | 24 | 19,2 px, números tabulares |
| Rodapé da folha (▲▼ Navegar, A Iniciar ou Começar aqui, B Voltar) | 28 | 439,9 | 584 | 30,6 | as dicas do tema |
| Aviso no canto inferior esquerdo | 12 | 409,2 | 190,5 a 299,6 (pt: 190,5 slot vazio, 236,3 gravado, 275,7 carregado, 290,2 erro; en até 275,7; es até 299,6) | 58,8 | largura máxima 384 |
| Aviso: imagem / textos | 22,4 / 89,6 | 417,0 / 415,5 | 57,6 / até 280 | 43,2 / 46,1 | 2 linhas de 19,2 px |
| Aviso no alto com a barra (`tl` / `tr`) | 12 / 352,3 | 40 | 275,7 | 58,8 | a barra ocupa y 0 a 28 |
| Aviso inferior direito (`br`) | 352,3 | 409,2 | 275,7 | 58,8 | |
| Dica dos acordes com a linha nova (pt) | 171,8 | 83,9 | 296,5 (en 281,1, es 312,2) | 312,2 | 7 linhas de 39,6 px; a linha "Trocar de slot: Slot 1" em y 221,7 |

**Revisão d–f, medida em 2026-12-01** com o mesmo método, no Google Chrome headless pelo protocolo de depuração (a extensão do Chrome não estava conectada; script de apoio fora do git), em 3 temas × 3 idiomas: 7 estados de slots (`slots-lista`, `-novo`, `-auto`, `-muitos`, `-nenhum`, `-apagar`, `-apagar-auto`) e 11 do jogo (`menu`, `menu-slot`, `menu-vazio`, `menu-port`, `confirm`, `menu&ordem=fim`, `menu-slot&ordem=fim` e os quatro avisos `n-saved`, `n-loaded`, `n-fail-empty`, `n-fail-write`), 162 telas: **nenhum texto cortado, nada fora dos 640 × 480, nenhum erro de script**; os retângulos são iguais nos três temas. As fontes desse Chrome dão alturas de linha um pouco diferentes das de 2026-11-30 sem mudança de CSS da lista (cabeçalho 27 em vez de 24, linha da lista 53,2 em vez de 54,1, passo 56,4, primeira linha em y 96,2, imagem grande em y 96,2, legenda em y 328,7, rodapé em y 437,7 com 32,7; aviso gravado em pt 238,1 em vez de 236,3); a comparação com o aparelho deve usar uma única fonte de medida.

| Elemento (2026-12-01) | x | y | largura | altura | Fonte / cor |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Rodapé da lista com X (pt): ▲▼ Navegar / A Iniciar / X Apagar / B Voltar | 92,7 / 238,3 / 346,9 / 464,6 | 441,5 | 122,6 / 85,5 / 94,7 / 82,7 | 27 | as dicas do tema; en de 106,1 a 533,9, es de 94,8 a 545,1 (dentro da folha, 28 a 612) |
| Rodapé no "Novo slot" (sem X, pt) | 117,3 / 262,9 / 440 | 441,5 | 122,6 / 154,1 / 82,7 | 27 | en de 138,4 a 501,6; es de 116,7 a 523,3 |
| Confirmação de apagar (folha) | 32 | 146,7 | 576 | 186,7 | a folha padrão das confirmações (`panel-bg`, largura máxima 36 em), centrada; a lista some por baixo do fundo `overlay` |
| Título "Apagar o Slot 1?" / "Apagar o Auto?" | 46,4 | 161,1 | 547,2 | 32,2 | 28 px (`--fs-l`) peso 600 |
| Linha "28/11/2026 21:40 · O estado e a imagem saem do cartão." | 46,4 | 196 | 547,2 | 27 | 19,2 px `muted`; a frase mais longa (es) cabe sem corte |
| Sim / Não (foco no Não) | 46,4 | 234,6 / 276,8 | 547,2 | 42,2 | 20 px; em foco `sel-bg` / `sel-fg` |
| Menu do Lume, 7 itens (painel) | 165,7 | 57,8 | 308,5 | 364,5 | `panel-bg-opaque`; termina em y 422,3, 11,5 px acima das dicas; margem de baixo 8 px (era 20) |
| Título do menu | 173,7 | 57,8 | 292,5 | 59,2 | 22,4 px peso 600, como antes |
| Itens (Voltar, Gravar, Carregar, ◀ Slot N ▶, Encerrar, Reiniciar, Menu do RetroArch) | 173,7 | 125,9 a 373,1 | 292,5 | 41,2 | passo 41,2 (altura de linha 1,3 em vez de 1,6); 20 px |
| Data do slot na linha "◀ Slot 1 ▶" | 357,2 | 257,1 | 93,1 ("28/11 21:40"; "Vazio" 42,1, "Empty" 50,6, "Vacío" 42,2) | 26 | 17 px, números tabulares, alinhada à direita do item (borda em 450,3) |
| Dicas do menu: A Escolher / B Voltar (pt) | 214,3 / 343 | 440,5 | 105,6 / 82,7 | 27 | como antes |
| Dicas com o foco no slot: ◀▶ Trocar de slot / B Voltar | 184,2 / 373,1 | 440,5 | 165,8 / 82,7 | 27 | en 197,1 (150,7); es 173 (185,3) |
| Menu do port (2 itens) e confirmações | 165,7 / 170 | 148,7 | 308,5 / 300 | 182,6 | sem mudança: itens de 47,2 |

### Perguntas para o usuário

1. ~~Grade fixa ou lista rolável?~~ Respondida em 2026-12-01: **lista rolável** (a grade saiu do protótipo).
2. Numeração começando em 1 (Slot 1 = slot 0 do RetroArch) ou o índice do RetroArch? Recomendação: **começar em 1**.
3. "Novo slot" no topo da lista: manter? Recomendação: **sim**, é o jeito de escolher onde o Fn+R1 grava sem entrar no jogo primeiro.
4. Canto do aviso e tempos (2 s; 1,5 s na troca; 3 s na falha)? Recomendação: **inferior esquerdo** e esses tempos.
5. Fn+◀▶ para trocar de slot, e Fn+▲▼ livres? Recomendação: **sim**.
6. ~~Fica para depois: apagar um slot pelo menu, gravar e carregar também pelo menu do Lume.~~ Respondida em 2026-12-01: entra nesta change (tarefa 12.1, itens d a f).
7. Botão de apagar: **X** (com a dica "X Apagar", que some no "Novo slot")? Recomendação: **sim** (ver "Por que X").
8. Ordem do menu do Lume: os itens de estado depois de "Voltar ao jogo" e os quatro de antes na ordem aprovada em 2026-11-17 (Encerrar em 5º), ou o Encerrar no fim (`&ordem=fim`)? Recomendação: **a ordem aprovada**, para não mudar o lugar do Encerrar que o usuário já conhece.
9. Carregar num slot vazio pelo menu: item normal com o aviso de falha (como o Fn+L1), ou item apagado? Recomendação: **aviso de falha** (o que a spec pede; a linha do slot já mostra "Vazio").
10. Texto do Fn+R1 na dica dos acordes: continua "Salvar estado" (o `gametext` de hoje) ou passa a "Gravar estado", como o item do menu e o aviso? Recomendação: **"Gravar estado"** nos dois (na 12.3).
11. Depois de apagar, o aviso curto "Slot N apagado": manter? Recomendação: **sim**, é a confirmação de que a ação aconteceu.

Decisões do usuário em 2026-12-01 ("todas as opções de save state disponíveis"): **lista rolável** (a grade sai); **apagar slot** na lista, com confirmação; o **menu do Lume no jogo** ganha Gravar estado, Carregar estado e ◀ Slot N ▶. As três partes estão no protótipo desde a revisão d–f (2026-12-01).

| Aprovação do usuário no navegador a 640x480 | **aprovada em 2026-12-01**, lista rolável (pergunta 1) e as recomendações das perguntas 2 a 11 |
| :--- | :--- |
| Variação dos slots (grade fixa ou lista rolável) | **lista rolável** (usuário, 2026-12-01) |
| Apagar slot e itens de estado no menu do Lume | decididos (usuário, 2026-12-01); telas no protótipo (revisão d–f), aprovação pendente: botão X, ordem do menu, Carregar no slot vazio |
| Posição e tempos do aviso | pendente (recomendação: canto inferior esquerdo; 2 s, 1,5 s, 3 s) |
| Atalho Fn+◀▶ e a linha da dica | pendente (recomendação: sim) |

## Dica do Fn no meio da barra de baixo (change `launcher-adjustments`, tarefa 13.1; P-106, D11)

Nos dois consoles o botão Fn fica no meio, embaixo da tela. Na tela principal (o Dock, a lista de consoles) a dica "Fn Menu" passa do fim da barra de dicas para o **centro**, com o centro em x = 320 a 640 de largura (sempre o meio da tela, em qualquer resolução); "◀▶ Navegar" fica à esquerda e "A Selecionar" à direita, encostadas na dica do centro com o mesmo espaço de sempre entre dicas (1,2 em, 23 px).

- **Como fica:** a barra vira três colunas: os dois lados com larguras iguais (`minmax(0, 1fr)`), a dica do Fn no meio (`auto`), e o recuo da barra é igual dos dois lados; por isso o centro da coluna do meio é o centro da tela, seja qual for o texto dos lados. As outras dicas se dividem em duas metades: a primeira metade à esquerda, o resto à direita (no Dock, uma de cada lado). Sem o Fn na lista, a barra continua como antes (centrada, da esquerda para a direita). Código: `hints()` em `prototipo/src/engine.js` e `.hints.fnc` em `prototipo/base.css`.
- **Hoje (antes):** "◀▶ Navegar · A Selecionar · Fn Menu" centradas em conjunto; o centro da dica do Fn ficava em x 466,4 (pt), 433,7 (en) e 471,9 (es), longe do botão. No `lume-ui` é a mesma ordem (`draw_hints` no Dock, `app.rs`; teste `dock_footer_shows_the_fn_hint_after_navigate_and_select`); a mudança do `lume-ui` é a 13.2.
- **Onde o Fn aparece hoje:** só no Dock, no protótipo e no `lume-ui`. A grade de jogos, as Configurações, as capturas, os arquivos e as folhas não mostram a dica do Fn (o menu do sistema pelo Fn funciona em qualquer tela, mas a dica só é ensinada na tela principal).

**Parâmetros da URL** (somados aos de sempre; servir a pasta `prototipo/` por HTTP; não ficam gravados):

- `&fn=centro|fim`: `centro` (padrão) = a dica do Fn no meio; `fim` = como era (Fn no fim da barra), para comparar.
- `&fnescopo=dock|todas`: `dock` (padrão) = só a tela principal mostra a dica do Fn; `todas` = a grade de jogos, as Configurações, as capturas e os arquivos também mostram "Fn Menu", no meio da barra.
- `&fnalvo=dica|botao`: `dica` (padrão) = a dica inteira "Fn Menu" centrada; `botao` = só o círculo do Fn centrado, com o texto "Menu" logo à direita dele (o círculo fica exatamente sobre o botão físico; a dica inteira fica 28,5 px à direita do centro).

**URLs para abrir** (com o servidor do protótipo, por exemplo na porta 8126):

| O que ver | URL |
| :--- | :--- |
| Proposta (Dock, dica do Fn no meio) | `index.html?res=640x480&tema=lume&idioma=pt-BR` (trocar `tema=material-escuro|material-claro` e `idioma=en|es`) |
| Como era, para comparar | `index.html?res=640x480&tema=lume&idioma=pt-BR&fn=fim` |
| Variação: só o círculo do Fn no centro | `index.html?res=640x480&tema=lume&idioma=pt-BR&fnalvo=botao` |
| Variação de escopo: grade de jogos | `index.html?res=640x480&tema=lume&idioma=es&fnescopo=todas&tela=clk-grid&relogio=off` |
| Variação de escopo: Configurações (onde não cabe) | `index.html?res=640x480&tema=lume&idioma=pt-BR&fnescopo=todas&tela=set` |
| Outras resoluções | os mesmos com `res=854x480` ou `res=720x720` |

### Régua (medida em 2026-12-01)

Método: `getBoundingClientRect` de cada dica relativo ao `#stage`, dividido pela escala; o protótipo aberto num `iframe` do tamanho exato para escala 1:1 (escala medida = 1 em todas as telas). Navegador: **Google Chrome 157 no Linux, pela extensão do Chrome** (página real, não headless). Fontes: a pilha do protótipo é `Roboto, "Segoe UI", system-ui, sans-serif`; **o Roboto não está instalado neste PC** (conferido pela largura do texto), então o texto saiu na fonte `system-ui` do Fedora. Como nas medições anteriores, outra fonte (o Roboto, ou o Chrome headless sem ele) dá larguras e alturas um pouco diferentes; **o centro da dica do Fn não depende da fonte** (vem da grade de três colunas), só as bordas das dicas dos lados mudam.

Critérios: centro da dica do Fn = 320 ± 0,5 (ou W/2 em outras resoluções); nenhuma dica sobre outra; nada cortado (nenhum texto mais largo que a sua caixa, nenhum lado transbordando); nada além da largura; todas as dicas numa linha só.

**Resultado da proposta (Dock, `fn=centro`, `fnalvo=dica`):** 3 temas × 3 idiomas × 3 resoluções = 27 telas, **27 dentro dos critérios**. Os retângulos são iguais nos três temas (os temas não mudam a fonte nem o tamanho das dicas).

| Dock, 640x480 | ◀▶ Navegar (esq.) | Fn Menu (centro da dica) | A Selecionar (dir.) | Espaço até a dica do Fn | Altura | Folga até as bordas |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| pt-BR | começa em 133,5 | **319,99** | termina em 510,8 | 23,0 dos dois lados | 24,8 | 133,5 à esquerda, 129,2 à direita |
| en | começa em 159,7 | **319,99** | termina em 471,6 | 23,0 | 24,8 | 159,7 / 168,4 |
| es | começa em 133,5 | **319,99** ("Fn Menú") | termina em 521,7 ("Seleccionar", o texto mais longo) | 23,0 | 24,8 | 133,5 / 118,3 |

| Dock, outras resoluções | Centro da dica do Fn | Meio da tela | Bordas das dicas (pt / en / es) | Altura |
| :--- | ---: | ---: | :--- | ---: |
| 854x480 | 426,99 | 427 | 240,5–617,8 / 266,7–578,6 / 240,5–628,7 | 24,8 |
| 720x720 | 360,00 | 360 | 150,1–574,7 / 179,7–530,5 / 150,1–587,0 | 27,3 (espaço 25,9) |

O círculo do Fn, na proposta `dica`, fica em x 291,5 (640), 398,5 (854) e 328,0 (720): 28,5 px (32 px no 720x720) à esquerda do meio, porque o texto "Menu" vem depois dele.

**Variação `fnalvo=botao` (640x480, 3 temas × 3 idiomas, 9 telas, todas dentro dos critérios):** centro do círculo do Fn em **319,99**; "Menu" logo depois do círculo; dicas de 162,9 a 539,2 (pt), 189,2 a 500,0 (en) e 162,9 a 550,2 (es); espaço entre "◀▶ Navegar" e o círculo 16,3 px de cada lado (contando a margem do círculo, 23 px como antes).

**Variação `fnescopo=todas` (Lume, 3 idiomas × 3 resoluções; grade `clk-grid`, Configurações em "Idioma" e em "Brilho"):**

| Tela | 640x480 | 854x480 | 720x720 |
| :--- | :--- | :--- | :--- |
| Grade (A Selecionar, X Buscar · Fn Menu · Y Console, B Voltar) | cabe nos três idiomas, mas apertada: em es a primeira dica começa em x 2,7 (en 52,4, pt 13,6), dentro do recuo de 12,8 px da barra | cabe | cabe (es começa em x 3,0) |
| Configurações em "Idioma" (▲▼ Navegar, ◀▶ para ajustar · Fn Menu · B Voltar) | **não cabe em pt e es**: o lado esquerdo começa em x −44,9 (cortado); en cabe (10,8) | cabe | **não cabe em pt e es** (−50,6) |
| Configurações em "Brilho" (mais A Abrir à direita) | **não cabe em pt e es** (−44,9) | cabe | **não cabe em pt e es** |

A versão anterior, `fn=fim`, foi medida para a comparação acima (centro do Fn em 466,4 / 433,7 / 471,9).

### Escopo: recomendação

**Recomendação: só a tela principal (`fnescopo=dock`, o que a spec pede) e a dica inteira centrada (`fnalvo=dica`).**

- O Fn hoje só tem dica no Dock; as barras das outras telas listam as ações daquela tela. Pôr "Fn Menu" em todas acrescenta uma dica que não muda de tela para tela e tira lugar das que mudam.
- Com o Fn no meio, cada lado tem só metade da barra (cerca de 290 px a 640): nas Configurações "▲▼ Navegar" e "◀▶ para ajustar" não cabem juntas à esquerda em pt e es (cortadas em x −44,9), e a grade fica sem folga em es. Para caber seria preciso encurtar textos ou mudar a divisão das dicas tela a tela, o que vai contra a barra simples de hoje.
- Quem aprende o Fn no Dock usa o mesmo botão em qualquer tela: o botão está sempre no mesmo lugar, a dica não precisa estar.
- A 13.2 fica menor e o teste dela é um só (o Dock), com as outras barras como hoje.
- Sobre o alvo: `dica` é o que a spec descreve ("a dica 'Fn Menu' centrada") e fica simétrico na barra; o círculo fica 28,5 px (cerca de 3 mm na tela de 3,5") à esquerda do botão. `botao` alinha o círculo ao botão físico, mas deixa o conjunto torto para a direita. Ver no aparelho na J1/J2 se a diferença aparece.

### Perguntas para o usuário

1. A dica do Fn no meio da barra no Dock, com "◀▶ Navegar" à esquerda e "A Selecionar" à direita, encostadas nela (comparar com `&fn=fim`)? Recomendação: **sim**.
2. Centrar a dica inteira "Fn Menu" ou só o círculo do Fn (`&fnalvo=botao`)? Recomendação: **a dica inteira**.
3. A regra vale só para a tela principal ou também para a grade, as Configurações, as capturas e os arquivos (`&fnescopo=todas`)? Recomendação: **só a tela principal** (nas Configurações não cabe em pt e es a 640x480).

| Aprovação do usuário no navegador a 640x480 | **aprovada em 2026-12-01** (a proposta padrão, com as recomendações) |
| :--- | :--- |
| Dica do Fn no meio da barra do Dock (pergunta 1) | sim |
| Dica inteira ou só o círculo no centro (pergunta 2) | a dica inteira (`fnalvo=dica`) |
| Escopo: só o Dock ou todas as telas (pergunta 3) | só o Dock (`fnescopo=dock`) |

## Nintendo 64 e PSP no Dock e na lista de jogos (change `psp-n64-portmaster`, tarefa 2.8)

Os dois sistemas novos do catálogo (`lume-games` `systems.json`: `n64` "Nintendo 64", sigla `N64`; `psp` "PlayStation Portable", sigla `PSP`) entram no Dock e na lista de jogos como os outros: tile com a sigla (a imagem não traz logo, D7), nome em foco e contagem embaixo, e o nome do sistema no cabeçalho da lista. O nome do sistema não é traduzido (como os demais); em en, pt e es mudam só "24 jogos/games/juegos" e as dicas.

**Cores por tema** (`[systems.n64]` e `[systems.psp]`, as quatro chaves de sempre; no protótipo, `temas/lume.js` e `temas/lume-marcas.js`):

| Tema | n64 (N64) | psp (PSP) | Fonte |
| :--- | :--- | :--- | :--- |
| Lume | `#e60012` / `#ffffff`, foco `#ffffff` / `#e60012` (contraste 4,80; tile/fundo 3,76) | `#0070d1` / `#ffffff`, foco `#ffffff` / `#0070d1` (4,95; 3,65) | n64: o vermelho Nintendo de www.nintendo.co.jp, como o gb (nenhum arquivo oficial do logo do Nintendo 64 com valor de cor foi lido); psp: o azul do logo PlayStation de www.playstation.com, como o psx (o mesmo critério dos Sega, que dividem o azul SEGA) |
| Lume Marcas | sigla `#e60012` sobre `#1A252F` (3,24), foco `#b8000e` sobre `#4DB3FF` (3,02) | sigla `#0070d1` (3,14), foco `#005aa8` (3,04) | o par geral do Lume no tile, a cor da marca na sigla, os mesmos tons derivados de nes/gb e psx; logo só pela pasta `themes/lume-marcas/icons/` do cartão (`n64.color.png`, `psp.color.png`) |
| Material escuro e claro | sem tabela: as cores gerais (`#2B2930`/`#E6E0E9`, foco `#4F378B`/`#EADDFF`; claro `#ECE6F0`/`#1D1B20`, foco `#EADDFF`/`#21005D`) | idem | como todos os sistemas nesses temas (seção "Dock com as cores de cada console") |
| Modelo `_lume-original` | sem tabela (como os outros sistemas: o modelo só traz os tokens gerais) | idem | — |

Um teste (`tests/unit/test_lume_theme_system_colors.py`) confere que todo sistema do catálogo tem tabela no Lume e no Lume Marcas e que os temas sem cor por sistema continuam sem nenhuma; um sistema novo no catálogo sem tabela falha o teste.

**Parâmetros da URL** (servir a pasta `prototipo/` por HTTP; somados aos de cima): `&consoles=catalogo` agora lista os 24 sistemas (com `n64` e `psp` depois do `psx`); `&dock=n64|psp` abre o Dock com o foco neles; `&tela=lista` (novo) abre a lista de jogos do sistema em foco; `&relogio=b|c` muda o relógio de lugar; `&hora=14:35` congela a hora.

| Tela | URL |
| :--- | :--- |
| Dock, foco no N64 (Lume) | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=n64&idioma=pt-BR&hora=14:35` |
| Dock, foco no PSP (Lume) | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=psp&idioma=pt-BR&hora=14:35` |
| Lista do PSP (Lume) | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=psp&tela=lista&idioma=pt-BR&hora=14:35` |
| Lista do N64 (Lume) | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=n64&tela=lista&idioma=pt-BR&hora=14:35` |
| Lista do PSP, relógio C | `index.html?res=640x480&tema=lume&consoles=catalogo&dock=psp&tela=lista&relogio=c&idioma=pt-BR&hora=14:35` |
| Lume Marcas | trocar `tema=lume` por `tema=lume-marcas` |
| Material | `tema=material-escuro` ou `tema=material-claro` |
| Idiomas | `idioma=en` ou `idioma=es` |

### Régua a 640x480

Medido no protótipo a 640x480, escala 1:1 (janela de 672 x 630), em 2026-12-02, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). Navegador: Google Chrome headless pelo protocolo de depuração, script de apoio fora do git (`cache/tmp/2.8/ruler.js`). Conferido em **192 telas**: 4 temas (Lume, Lume Marcas, Material escuro e claro) × 3 idiomas × 4 sistemas (n64, psp e, para comparar, psx e gba) × 4 estados (Dock; lista com o relógio A, B e C). Nenhum erro de script, nada fora dos 640 × 480, nenhum título encostando na bateria nem no relógio. **Os quatro temas e os três idiomas dão os mesmos retângulos** (só as cores e o texto da contagem mudam).

| Elemento | x | y | largura | altura | Observação |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Dock: item em foco (N64, PSP, PS1, GBA) | 233,6 | 88,3 | 172,8 | 172,8 | o mesmo de todos os sistemas |
| Dock: sigla em foco | 271,8 / 275,8 / 276,9 | 141,4 | 96,4 / 88,5 / 86,1 | 66,6 | N64 / PSP / PS1 (GBA 102,4): cabem com folga no tile |
| Dock: nome em foco | 16 | 305,4 | 608 | 38,6 | "PlayStation Portable" cabe em uma linha (o maior nome do catálogo) |
| Dock: contagem | 16 | 347,4 | 608 | 31 | "24 jogos / games / juegos" |
| Lista: título, relógio A (à direita) | 28 | 11,2 | 170,9 / 285,4 | 30,8 | Nintendo 64 / PlayStation Portable, inteiros (relógio em x 463,3, bateria em x 527,9) |
| Lista: título, relógio B (à esquerda) | 94,1 | 11,2 | 170,9 / 285,4 | 30,8 | inteiros (relógio em x 28) |
| Lista: título, relógio C (no meio) | 28 | 11,2 | 170,9 / **202,4** | 30,8 | o do PSP é cortado com reticências ("PlayStation …"), pela regra que já existe (`max-width: calc(50% - 3.2em)`); o "Game Boy Advance" já é cortado igual; relógio em x 295,4 |
| Lista: contador | 0 | 416,5 | 640 | 23 | "1 / 24" |

Pontos para a revisão:

1. **Cores repetidas:** com a regra da tarefa 1.4 (cor só de logo oficial lido no site do fabricante), o N64 fica com o mesmo vermelho do NES e do GB, e o PSP com o mesmo azul do PS1, que fica ao lado dele no Dock. Se o usuário quiser os dois distintos, a saída é ler uma cor dos logos oficiais do Nintendo 64 (o cubo colorido) e do PSP, com a fonte no comentário do `theme.toml`, como na 14.1.
2. **Título cortado com o relógio C:** "PlayStation Portable" vira "PlayStation …" na lista só com o relógio no meio, como o "Game Boy Advance"; o `lume-ui` precisa fazer o mesmo corte (o nome inteiro continua no Dock).
3. **Modelo de tema:** o `_lume-original` não traz as tabelas `[systems.*]` do Lume (nem as dos sistemas antigos); um tema feito a partir dele pinta todos os sistemas com as cores gerais. Mantido assim.

| Aprovação do usuário no navegador a 640x480 | **aprovado em 2026-12-02** (cores como propostas: o N64 com o vermelho do NES e do GB, o PSP com o azul do PS1) |
| :--- | :--- |

## Energia nas Configurações: proteção da bateria e desligamento crítico (change `battery-tracking`, tarefa 6.4; D9, P-125, P-85)

Pedido do usuário (2026-12-14): na tela de Energia (P-85), duas opções, com texto en, pt e es. Protótipo antes do código Rust, medido a 640x480.

**Onde fica: um item novo "Energia" na lista das Configurações**, entre "Brilho" e "Sistema". As Configurações do protótipo não têm grupos (é uma lista plana de itens, cada um com o seu painel à direita), então um grupo novo não existe como componente; os dois itens existentes que mais se parecem (Brilho e Tela) tratam de outra coisa. O painel é o mesmo componente do "Tela" (15.6): linhas com a chave à direita (`row act`, valor em `muted`), ◀▶ ou A mudam a linha com o foco, ▲▼ movem, B volta; a nota no pé explica a linha em foco. Serve de casa para a P-85 (perfis de energia) sem mudar a estrutura.

Linhas do painel (de fábrica: proteção ligada em 80 %, desligar com bateria crítica desligado):

| Linha | Valores | Observação |
| :--- | :--- | :--- |
| Proteção da bateria / Battery protection / Protección de la batería | Ligado, Desligado | ligada de fábrica |
| Parar a carga em / Stop charging at / Detener la carga en | 80 %, 85 %, 90 % | só existe com a proteção ligada (some quando desligada); ◀▶ e A giram os três valores |
| Desligar com bateria crítica / Power off at critical battery / Apagar con batería crítica | Ligado, Desligado | desligado de fábrica |

Notas (uma só, a da linha em foco; as duas primeiras linhas usam a da proteção):
- pt: "A carga para no nível escolhido com o console ligado, e o carregador para um pouco antes do cheio com ele desligado. Desligada, carrega até 100%." / "Desligado: o console segue até a bateria cortar, e o aviso de bateria baixa continua."
- en e es: no bloco `bprotNote` e `bcritNote` do `src/i18n.js`.

Sem confirmação ao mudar: as duas opções são reversíveis e valem na hora (no aparelho, o `lume-power` lê o `power.conf`). Rodapé de dicas como o do "Tela": "▲▼ Navegar, ◀▶ para ajustar, B Voltar" (B à esquerda, na ordem Nintendo; a lista traz "A Abrir").

**Mudança compartilhada, achada pela régua:** com o item novo, a lista tem 13 itens e passou de 389 px de altura para 405 (o "Modo avançado" ficaria cortado no pé). O espaçamento vertical dos itens da lista (`.sitem`) passou de `.2em` para `.1em` (itens de 29,7 para 26,3 px, passo de 31,3 para 27,9 px). Isso muda um pouco todas as telas das Configurações; as telas aprovadas antes não mudam de conteúdo. Alternativa, se o usuário preferir a lista como era: manter o espaçamento e rolar a lista (só com mais de 12 itens).

### Como abrir (servir a pasta `prototipo/` por HTTP, ou abrir o arquivo)

| Estado | URL |
| :--- | :--- |
| Painel visto da lista (proteção ligada, 80 %) | `index.html?res=640x480&tema=lume&idioma=pt-BR&hora=14:35&tela=energia` |
| Dentro do painel, foco na proteção (85 %) | `...&tela=energia-prot` |
| Dentro do painel, foco em "Desligar com bateria crítica" (ligado) | `...&tela=energia-crit` |
| Proteção desligada (a linha do nível some) | `...&tela=energia-off` |
| Outros temas | `tema=lume-marcas`, `tema=material-escuro`, `tema=material-claro` |
| Outros idiomas | `idioma=en`, `idioma=es` |

Os estados do `tela=` não gravam nada; pelo teclado, o valor escolhido fica no `localStorage` (`lume.eprot`, `lume.elvl`, `lume.ecrit`).

### Régua a 640x480

Medido no protótipo a 640x480, escala 1:1 (janela de 672 x 630; escala medida = 1 em todas as telas), em 2026-12-14, pelos retângulos do DOM (`getBoundingClientRect` relativo ao `#stage`, dividido pela escala; origem no canto superior esquerdo; 1em = 16 px). Navegador: Google Chrome headless pelo protocolo de depuração, script de apoio fora do git. Conferido em **60 telas**: 4 temas (Lume, Lume Marcas, Material escuro e claro) × 3 idiomas × 5 estados (lista com "Energia" em foco, `energia`, `energia-prot`, `energia-crit`, `energia-off`). Nenhum erro de script, nada fora dos 640 x 480, nenhum texto cortado, nenhuma linha quebrada em duas (o espanhol, o mais longo, cabe em uma linha), nenhuma sobreposição, a lista inteira visível. **Os quatro temas e os três idiomas dão os mesmos retângulos** (só as cores e o texto mudam; a nota varia de 38 a 76 px de altura conforme o idioma).

| Elemento | x | y | largura | altura | Fonte |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Lista das Configurações (13 itens) | 16 | 44,1 | 255,4 | 389 | último item ("Modo avançado") em y 379,4, termina em 405,7 |
| Item "Energia" na lista | 16 | 267,6 | 255,4 | 26,3 | 16,8 px; passo 27,9 |
| Painel | 284,2 | 44,1 | 339,8 | 389 | `panel-bg`; título "Energia" em y 53,7 (311,1 x 22,1), 19,2 px |
| Linha "Proteção da bateria" | 298,5 | 81,6 | 311,1 | 25,8 | 16 px; valor à direita em `muted` |
| Linha "Parar a carga em" | 298,5 | 109,8 | 311,1 | 25,8 | 16 px; passo 28,2 |
| Linha "Desligar com bateria crítica" | 298,5 | 138 | 311,1 | 25,8 | 16 px; com a proteção desligada sobe para y 109,8 |
| Nota abaixo das 3 linhas | 298,5 | 171 | 311,1 | 76 | 14,4 px `muted`; a da proteção tem 4 linhas (pt, en, es); a de "Desligar com bateria crítica" tem 2 (38, pt) ou 3 (57, es) |
| Nota com a proteção desligada (2 linhas no painel) | 298,5 | 142,8 | 311,1 | 76 | sobe 28,2 px, junto com a linha que some |
| Rodapé de dicas | 0 | 439,6 | 640 | 40,4 | "▲▼ Navegar", "◀▶ para ajustar", "B Voltar" |

Pior caso do espanhol: "Protección de la batería" + "Desactivado" e "Apagar con batería crítica" + "Desactivado" cabem em uma linha de 311,1 px.

### Perguntas para o usuário

1. **Lista mais compacta ou rolagem?** Recomendo a lista mais compacta (itens de 26,3 px): mantém tudo visível e é um ajuste de CSS; a rolagem só faz sentido se vierem mais itens.
2. **A linha do nível some com a proteção desligada** (como está) ou fica visível e apagada? Recomendo **some**: menos ruído e o texto da nota já diz que desligada carrega até 100 %.
3. **Nome do item na lista:** "Energia" (como está), que já serve à P-85, ou "Bateria"? Recomendo **Energia**.
4. **Desligar com bateria crítica pede confirmação ao ligar?** Hoje não pede (reversível e sem risco para o cartão, a trava do boot continua). Recomendo **sem confirmação**.

| Aprovação do usuário | **aprovado em 2026-12-14**, com as quatro recomendações: a lista mais compacta, a linha do nível some, o nome "Energia" e sem confirmação |
| :--- | :--- |

**No Rust (6.5, 2026-12-14):**
- As linhas do painel no launcher têm 1,05 em (16,8 px), e não 16 px. Com a Roboto real, "Desligar com bateria crítica" + "Desligado" não cabia.
- A terceira linha passou a se chamar "Desligamento automático" / "Automatic power off" / "Apagado automático", e a nota dela começa com "Com a bateria crítica.". Em espanhol, a proteção ficou "Protección de batería".
- No R36S, que só tem o teto (`charge_pause off`), a linha "Parar a carga em" não aparece. A nota da proteção ali diz só que o carregador para um pouco antes do cheio.
- A lista do Rust já rola, então o espaçamento dela não mudou.

### Linha "Overclock" (change `overclock-and-factory-settings`, tarefa 2.5)

Pedido do usuário (2026-12-15): uma linha "Overclock" no fim do painel Energia, desligada de fábrica e sem confirmação. Ligada, os jogos usam os clocks da fábrica (GPU a 520 MHz no R36S, CPU a 1344 MHz no GA36). A ordem das linhas fica: Proteção da bateria, Parar a carga em (só com a proteção ligada), Desligamento automático e Overclock.

| Idioma | Linha | Nota | Valores |
| :--- | :--- | :--- | :--- |
| en | Overclock | More performance in games, more heat and less battery. | On / Off |
| pt | Overclock | Mais desempenho nos jogos, mais calor e menos bateria. | Ligado / Desligado |
| es | Overclock | Más rendimiento en los juegos, más calor y menos batería. | Activado / Desactivado |

No protótipo: `...&tela=energia-oc` (Overclock ligado, com o foco nele). O estado fica no `localStorage` (`lume.eoc`). A ou ◀▶ troca o valor, sem diálogo.

Régua a 640x480, escala 1:1, nas mesmas condições da régua acima: **72 telas** (4 temas × 3 idiomas × 6 estados, com o `energia-oc` novo), sem nenhum problema. Os quatro temas dão os mesmos retângulos.

| Elemento | x | y | largura | altura | Observação |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Linha "Overclock" | 298,5 | 166,2 | 311,1 | 25,8 | com a proteção desligada, sobe para y 138 |
| Nota abaixo das 4 linhas | 298,5 | 199,2 | 311,1 | 38 a 76 | a do Overclock tem 38 px (en, es); com a proteção desligada, sobe para y 171 |
| Painel | 284,2 | 44,1 | 339,8 | 389 | sem mudança |

Pior caso do espanhol: "Overclock" + "Desactivado" cabe em uma linha.

| Aprovação do usuário | **aprovado em 2026-12-15** |
| :--- | :--- |

### Linhas "Suspender sem uso" e "Suspender depois de" (change `launcher-adjustments`, tarefa 18.1)

Pedido do usuário (2026-12-18): "configuração para ligar e desligar e escolher o tempo". Duas linhas no fim do painel Energia, depois do Overclock: as outras quatro não mudam de lugar. A primeira é o interruptor; a segunda, o tempo (5, 10, 15 ou 30 min, ◀▶ ou A trocam), contado a partir do estado ocioso. Com o interruptor desligado, a linha do tempo continua no lugar, em `muted`, sem efeito, e a nota diz como ligar.

| Idioma | Interruptor | Tempo | Nota | Nota com o interruptor desligado |
| :--- | :--- | :--- | :--- | :--- |
| en | Suspend when idle | Suspend after | Only in the launcher, never with a game open or the PC cable connected. The power button wakes it. | Turn on "Suspend when idle" to choose the time. |
| pt | Suspender sem uso | Suspender depois de | Só no launcher, nunca com um jogo aberto nem com o cabo do PC. O botão de ligar acorda. | Ligue "Suspender sem uso" para escolher o tempo. |
| es | Suspender sin uso | Suspender después de | Solo en el launcher, nunca con un juego abierto ni con el cable del PC. El botón de encendido lo despierta. | Activa "Suspender sin uso" para elegir el tiempo. |

No protótipo: `...&tela=energia-susp` (ligado, foco no interruptor), `energia-susp-tempo` (foco no tempo, 30 min) e `energia-susp-off` (desligado, foco no tempo).

Régua a 640x480, pelos retângulos do DOM convertidos para a escala 1 (Chrome headless, 2026-12-18): **36 telas** (4 temas × 3 idiomas × 3 estados), nenhum erro de script, nada fora do painel e nenhuma linha quebrada.

| Elemento | x | y | largura | altura | Observação |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Linha "Suspender sem uso" | 298,5 | 194,4 | 311,1 | 25,8 | com a proteção ligada; passo 28,2 |
| Linha "Suspender depois de" | 298,5 | 222,6 | 311,1 | 25,8 | |
| Nota abaixo das 6 linhas | 298,5 | 255,6 | 311,1 | 38 a 57 | 38 com o interruptor desligado |
| Painel | 284,2 | 44,1 | 339,8 | 389 | sem mudança |

**Padrões de fábrica (decisão do usuário, 2026-12-19): ligado, 5 min.** O tempo conta depois dos 120 s até o estado ocioso, então a suspensão vem uns 7 min depois do último botão.

| Aprovação do usuário | **aprovado em 2026-12-19** |
| :--- | :--- |

### Linha "Overclock" do jogo (change `overclock-and-factory-settings`, tarefa 6.1)

Pedido do usuário (2026-12-15): ligar o overclock por jogo, em vez de tudo com overclock. A linha da Energia continua sendo o padrão de todos os jogos (decisão do usuário: "os dois"). As Configurações do jogo ganham a linha "Overclock", depois de Emulador, Aspecto e Shader, com qualquer emulador (também nos standalone, como o PPSSPP), e só quando o console publica pontos de overclock. A ou ◀▶ troca o valor, sem diálogo.

| Idioma | Valores |
| :--- | :--- |
| en | Default (On/Off) / On / Off |
| pt | Padrão (Ligado/Desligado) / Ligado / Desligado |
| es | Predet. (Activado/Desactivado) / Activado / Desactivado |

O Padrão mostra entre parênteses o valor da linha da Energia, que é o que vale no jogo. No protótipo: `...&tela=jogo-oc`, `jogo-oc-glob` (Energia ligada), `jogo-oc-on`, `jogo-oc-off` e os mesmos com `-psp` (emulador standalone, sem Aspecto nem Shader). A folha do jogo do protótipo é plana; no launcher, a linha fica no submenu Configurações.

Régua a 640x480, escala 1:1: **96 telas** (4 temas × 3 idiomas × 8 estados), sem nenhum corte. A folha do libretro mede 576 × 397,6 a partir de (32; 41,2) e termina em y 438,8; as 7 linhas têm 42,2 de altura e 372,8 de largura. Pior caso: o espanhol "Predet. (Activado)" cabe.

| Aprovação do usuário | **aprovado em 2026-12-15** |
| :--- | :--- |

### Modo desempenho (change `overclock-and-factory-settings`, tarefas 8.1 e 8.4)

Deixa a CPU no clock mais alto permitido enquanto um jogo está aberto, em três níveis: todos os jogos, um console ou um jogo. Vale a escolha mais específica: jogo, console, Energia. A ou ◀▶ troca o valor, sem diálogo, e vale a partir do próximo jogo aberto.

- **Energia:** a linha "Modo desempenho", depois do Overclock, com Ligado e Desligado.
- **Opções do console** (Y na lista de jogos): a linha "Desempenho", depois do Shader.
- **Configurações do jogo:** a linha "Desempenho", depois do Overclock.

Nas duas últimas, os valores são Padrão, Ligado e Desligado. O Padrão mostra entre parênteses o valor do nível de cima.

| Idioma | Linha da Energia | Linha do console e do jogo | Nota |
| :--- | :--- | :--- | :--- |
| en | Performance mode | Performance | Processor always at full speed in games: more heat and much less battery. |
| pt | Modo desempenho | Desempenho | Processador sempre no máximo nos jogos: mais calor e bem menos bateria. |
| es | Modo rendimiento | Rendimiento | Procesador siempre al máximo en los juegos: más calor y mucha menos batería. |

No protótipo: `...&tela=desemp`, `desemp-on`, `desemp-sis[-on|-off]` e `desemp-jogo[-on|-off|-sis]`. No protótipo, só o tema Lume em pt foi medido. No launcher, o teste `performance_mode_by_energy_console_and_game` confere os três idiomas com a fonte da imagem, sem corte.

| Aprovação do usuário | **aprovado em 2026-12-19** |
| :--- | :--- |

## Sobre nas Configurações (change `launcher-adjustments`, 17.1, D13; P-92)

Protótipo: `prototipo/src/about.js`, telas `index.html?res=640x480&tela=sobre` (o item "Sobre" logo depois de "Sistema", com a prévia: sistema, versão com o build e a data, modelo, kernel, e as bibliotecas SDL3, `sdl2-compat`, Mesa, RetroArch, Alpine e a base dos ports) e `&tela=sobre-lista&pacote=N` ("Todos os pacotes": A ou ▶ abrem, ▲▼ com volta, L1/R1 pulam 10, a posição embaixo, "140 de 218", B volta). Os pacotes do protótipo são os do build `20261218-100415` do R36S; no aparelho, as versões vêm do próprio sistema ao abrir a tela. O `check-i18n.js` passa e as duas telas cabem a 640x480 no Chrome.

| Aprovação do usuário | **aprovado em 2026-12-18** |
| :--- | :--- |

## Menu completo do RetroArch em "Games" (change `launcher-adjustments`, tarefa 8.3)

Revê a seção "Modo avançado" acima: o item e o nome saem, e a lista das Configurações termina em "Games". O painel "Games" fica com "Atualizar listas", "Menu completo" (Ligado ou Desligado) e, só com ele ligado, "Abrir o RetroArch". Ligar pede a confirmação vertical, com o foco em Cancelar; desligar não pede. Telas: `?tela=adv`, `adv-on`, `adv-ra`, `adv-confirm` e `adv-toast-on`.

O nome da linha é curto ("Menu completo", en "Full menu", es "Menú completo"), porque "Menu completo do RetroArch" mais "Desligado" quebrava em duas linhas a 640x480. A nota embaixo e a confirmação dizem que é o menu do RetroArch.

| Aprovação do usuário | **aprovado em 2026-12-19** |
| :--- | :--- |

## Expandir a partição dos jogos (change `launcher-adjustments`, tarefa 15.10; P-135)

No painel do Cartão, com espaço sem uso depois da `ROMS`: "Sem uso no fim do cartão" com o tamanho e a ação "Expandir até o fim do cartão", abaixo de "Otimizar agora". A nota diz se a partição cresce tudo, uma parte ou nada (neste caso só o caminho pelo PC, sem a ação). A confirmação tem "Reiniciar e expandir" em cima e Cancelar embaixo, com o foco. Depois do boot: "Última expansão" com o resultado na linha de baixo. Telas: `?tela=card-exp` (`&expande=parte` ou `&expande=0`), `card-exp-confirm`, `card-exp-ok` e `card-exp-fail`.

| Aprovação do usuário | **aprovado em 2026-12-19** |
| :--- | :--- |

## Instalar o Lume no cartão 2 (change `launcher-adjustments`, tarefa 20.1)

Pedido do usuário (2026-12-21): em Configurações > Cartão, o cartão do slot 2 é **formatado e montado do zero com o Lume** (área de boot dos dois consoles, BOOT com os dois conjuntos de slots, `ROMS` em exFAT vazia até o fim do cartão), sem copiar jogos, saves nem configurações do cartão do sistema.

- **Linha:** "Instalar no cartão 2" (en "Install on card 2", es "Instalar en la tarjeta 2"), com o tamanho do cartão à direita, por último no painel, depois de "Otimizar agora" e de "Expandir até o fim do cartão". Só aparece com um cartão no slot 2 que não esteja montado.
- **Nota do pé:** com o foco na linha, a nota é a dela (a da expansão some): "Apaga tudo no cartão 2 e instala nele o Lume dos dois consoles, com a partição de jogos até o fim."; depois de dar certo, "O cartão 2 já dá boot no slot 1 dos dois consoles."; depois de uma falha, "Nada mudou no cartão do sistema."
- **Confirmação:** título "Instalar no cartão 2", a linha "Tudo no cartão 2 (31,9 GB) será apagado. Ele recebe o Lume dos dois consoles e uma partição de jogos vazia até o fim.", "Formatar e instalar" em cima e Cancelar embaixo, com o foco.
- **Progresso:** a tela de tarefa demorada de sempre (`carregamento.html?tela=task&tarefa=card2`), título "Instalando no cartão 2", barra por etapas em 4 etapas: "Gravando a área de boot", "Copiando o sistema", "Criando a partição de jogos", "Conferindo o cartão 2", e "Não desligue o aparelho.".
- **Resultado:** numa linha própria embaixo da linha do cartão 2, só valor: "✓ 29,7 GB para os jogos" (o tamanho da `ROMS` nova), ou a falha em vermelho com o motivo: "Cartão 2 pequeno demais", "Cartão 2 em uso", "É o cartão do sistema", "Cartão 2 não encontrado", "Falha ao gravar no cartão 2", "A conferência falhou" ou "Não foi possível instalar".

Telas: `?tela=card2`, `card2-confirm`, `card2-ok`, `card2-fail` (`&motivo=small|mounted|system|nocard|write|verify|other`) e `card2-full` (o painel mais cheio: a expansão falhou e é oferecida de novo, a partição do sistema não reparada e a falha do cartão 2). As outras telas do Cartão continuam sem cartão no slot 2, como foram aprovadas; `&cartao2=1` põe um cartão nelas.

### Régua a 640x480 (2026-12-21)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git, `cache/tmp/la-20/ruler.js`), arquivos locais, retângulos do DOM relativos ao `#stage`: 13 estados do `index.html` (`card2`, `card2-confirm`, `card2-ok`, `card2-full`, `card-exp&cartao2=1`, `card-sys-fail&cartao2=1` e `card2-fail` com os 7 motivos) e 4 pontos da tarefa `card2` do `carregamento.html`, × 4 temas × 3 idiomas = 204 telas: nenhum erro de script, nenhum texto cortado, nada fora dos 640 × 480 nem abaixo do painel. Os retângulos não mudam com o tema.

| Elemento | Protótipo |
| :--- | :--- |
| Painel | 339,8 × 389 em (284,2; 44,1), o de sempre |
| Linha do cartão 2 (só ele no slot 2, sem expansão) | y 269,4, 25,8 de altura (linhas a cada 25,8; as de ação a cada 28,2) |
| Resultado | a linha seguinte, y 295,2 |
| Nota | pt e es 3 linhas (57 px), en 3 linhas; depois do sucesso 2 linhas; depois da falha 1 linha |
| Painel mais cheio (`card2-full`) | 12 linhas, a nota termina em y 398,9, dentro do painel (até 433,1) |
| Confirmação | folha 576 de largura em x 32; pt e es 213,7 de altura em y 133,2 (a linha de texto em 2 linhas), en 240,7 em y 119,7 (3 linhas); opções de 42,2, "Formatar e instalar" em cima, Cancelar com o foco embaixo |
| Tarefa (`carregamento.html`) | título em y 160,6 (pt 307,4 de largura, es 342,4), barra 384 × 12 em (128; 218,2), etapa e "2/4" em y 239,8 |

**Na `lume-ui` (20.2, `lume/lume-ui/src/app.rs`, testes `card2_*` em `lume/lume-ui/tests/ui.rs`):** as linhas do painel são as da `lume-ui` (28,3 de passo, não 25,8), por isso o painel mais cheio do protótipo (12 linhas) não cabe com a nota: com o cartão 2 presente e as linhas passando do pé do painel, somem as duas linhas do resultado da otimização (a mesma regra que já valia para a expansão que falhou). A confirmação quebra a pergunta em até 3 linhas de 1,2 em a cada 1,4 (como o protótipo); a regra vale para todas as confirmações da camada do sistema, e a de "Otimizar agora", que antes era cortada numa linha só, também passou a quebrar. O teste confere, com a Roboto, os 3 idiomas sem corte e nada fora do painel nos estados mais cheios.

| Aprovação do usuário | **aprovado em 2026-12-21, antes de as telas existirem:** "Pode aprovar o protótipo das telas" |
| :--- | :--- |

## Fotos: as imagens do Fn+Y (change `launcher-adjustments`, tarefas 21.1 e 21.2)

Pedido do usuário (2026-12-21): "Ao dar prints das telas nos jogos, na lista de consoles, ter um menu para ver as imagens." O protótipo já tinha uma tela "Capturas" sempre no Dock e sem dados de demonstração; ela virou as Fotos.

- **Item do Dock:** "Fotos" (en "Screenshots", es "Capturas"), com o ícone de imagem (moldura, sol e montanhas) e "9 fotos" / "1 foto" embaixo, entre Recentes e Configurações (no protótipo, depois de Arquivos). **Só existe com ao menos uma foto**; apagada a última, some, e o foco vai para Configurações.
- **Grade:** a mesma grade de jogos, com **3 fotos por linha** (as fotos são 4:3; o protótipo tinha 2), 2 linhas a 640x480, da mais nova para a mais velha. Cabeçalho "Fotos", relógio e bateria; na faixa do nome, o jogo e o sistema da foto em foco ("Astro Legends · Super Nintendo"), ou só a data quando o nome da foto não diz nada; na linha do contador, a data à esquerda e "1 / 9" à direita. Dicas: X Apagar, B Voltar, A Ver.
- **Tela cheia:** a foto na tela toda sobre preto; embaixo, numa faixa escura, o jogo e o sistema à esquerda e "21/12/2026 14:35 · 1 / 9" à direita, em branco, e as dicas ◀▶ Passar, X Apagar, B Voltar (texto claro sobre a faixa). ◀▶ dão a volta; A ou B voltam à grade na última foto vista.
- **Apagar:** a confirmação de sempre, sobre a grade ou sobre a tela cheia: "Apagar esta foto?", a linha "Jogo · Sistema · data · A foto sai do cartão.", "Apagar" em cima e Cancelar embaixo, com o foco; só ▲▼ mudam a escolha, B é Cancelar. Depois, o aviso "Foto apagada" e a foto seguinte no lugar.
- **Foto ilegível:** o quadro mostra "Foto ilegível" na caixa do tema (`icon_bg`), a tela cheia mostra "Não foi possível abrir esta imagem"; pode ser apagada.
- **Nome das fotos (decidido com o protótipo):** as novas levam o sistema no nome, `<jogo>-AAMMDD-HHMMSS.<sistema>.png`, sem arquivo ao lado; as antigas (`<jogo>-AAMMDD-HHMMSS.png`, do `lume-run` de antes e do RetroArch) mostram o jogo e a data; outro nome, só a data do arquivo.

Telas: `?tela=dock-fotos`, `dock-sem-fotos`, `fotos`, `fotos-ver`, `fotos-apagar`, `fotos-ver-apagar` e `fotos-fim`, com `&fotos=0|1|muitas|corrompida` (9 fotos de demonstração por padrão, desenhadas com blocos, sem arte de terceiros; com `corrompida` a segunda é ilegível e recebe o foco).

### Régua a 640x480 (2026-12-21)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git, `cache/tmp/la-21/ruler.js`), arquivos locais, retângulos do DOM relativos ao `#stage`: 11 estados (`dock-fotos`, `dock-fotos&fotos=1`, `dock-sem-fotos`, `fotos`, `fotos&fotos=1`, `fotos-fim&fotos=muitas`, `fotos&fotos=corrompida`, `fotos-ver`, `fotos-ver&fotos=corrompida`, `fotos-apagar`, `fotos-ver-apagar`) × 4 temas × 3 idiomas = 132 telas: nenhum erro de script, nenhum texto cortado, nada fora dos 640 × 480 (os ícones do Dock fora da borda ficam com opacidade 0, como sempre). Os retângulos não mudam com o tema. O `check-i18n.js` passa (437 chaves).

| Elemento | Protótipo | `lume-ui` (21.2) |
| :--- | :--- | :--- |
| Título "Fotos" | no cabeçalho de sempre | 19,2 px em (16; 16), como a grade de jogos |
| Quadros | 195,2 × 152,4, a cada 206,4 em x desde 16, linhas em y 56,4 e 220 | 195,2 × 155,9 nas mesmas colunas (a altura segue a grade de jogos da `lume-ui`, cuja faixa do nome tem 33,7 em vez dos 37,7 do protótipo) |
| Quadro em foco | 201,1 × 157 em x 13,1 (3% maior, contorno de destaque) | 201,1 em x 13,1 |
| Faixa do nome | y 378,8, 37,7 de altura | 385,0 a 418,7 (a da grade de jogos) |
| Data e contador | linha y 416,5, 23 de altura; data em x 16, contador terminando em 620,8 | a mesma linha (418,7 a 441,7), data em x 16, contador terminando em 620,8 |
| Tela cheia | foto 640 × 480; legenda y 399,3 a 441,6; dicas y 441,6 a 480 | foto 640 × 480; legenda na faixa sobre as dicas (dicas da faixa de 2,394 em) |
| Confirmação | folha 576 × 213,7 em (32; 133,2), a linha em 2 linhas, "Apagar" em cima, Cancelar com o foco | a folha das confirmações do sistema (576 de largura em x 32, a linha quebrada em até 3), "Apagar" em cima, Cancelar com o foco |

**Na `lume-ui` (21.2, `lume/lume-ui/src/app/shots_panel.rs`, testes em `lume/lume-ui/tests/shots.rs`):** pasta vazia e sem pasta (sem item), uma foto, muitas (rolagem, L1/R1, só os quadros na tela com textura), foto corrompida, apagar (pela grade e pela tela cheia, a última leva o item embora), nomes antigos e de outro tipo, o foco salvo no item, e os três idiomas sem corte, nas duas execuções (sem a fonte e com a Roboto).

| Aprovação do usuário | **aprovado em 2026-12-21, antes de as telas existirem:** "Os dois, e já aprovo o protótipo" |
| :--- | :--- |

## Chamar o outro console com o jogo aberto (change `lume-link`, tarefas 5.3 e 5.4)

No menu do Fn (`jogo.html`), depois de Reiniciar e antes dos itens de save state: "Chamar outro console", com o modelo do outro à direita, num jogo de core com modo de ligação e com outro console em sessão; "Procurar outro console" sem sessão. As duas linhas valem para todo jogo de core com modo de ligação, cabo link ou netplay, com o mesmo fluxo e os mesmos textos (regra do usuário de 2026-12-21, "Dois jeitos de ligar, um jeito de jogar" em `docs/LUME-LINK.md`): a tela nunca diz como os consoles se ligam; o aviso do aceite diz "Jogando com outro console". As folhas ocupam o painel do próprio menu: título, uma linha em cinza embaixo do traço e as opções; a afirmativa em cima e o foco na negativa (na recusa, "Chamar de novo" sobre OK, foco em OK). Telas: `?tela=menu-call`, `menu-find`, `link-call-wait`, `link-call-refused`, `link-call-busy`, `link-call-nomode`, `link-call-full`, `link-call-copyfail`, `link-call-lost`, `n-link-call-ok`, `n-link-call-reopen`, `link-find`, `link-find-ga36`, `link-find-none`. Teclas: Enter na linha abre a folha; na espera, 1 aceita, 2 recusa, 3 ocupado; na procura, 1 acha, 2 ninguém. Na `revisao.html`, os dois grupos "lume-link 5.4".

**Convite com um jogo aberto (5.10, usuário, 2026-12-24):** `?tela=link-invited`, no mesmo painel: "O R36S quer jogar com você", "Se aceitar, este jogo fecha e abre {g}.", Aceitar em cima e o foco em Recusar. No launcher, "Jogar com outro console" sem sessão usa as folhas já aprovadas da 5.1 com os textos da procura ("Procurando pelo cabo", "Nenhum console no cabo") e uma nova, "Nenhum jogo para esta partida".

### Régua a 640x480 (2026-12-21)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git, `cache/tmp/lume-link-ui2/ruler.js`), arquivos locais, retângulos do DOM relativos ao `#stage`, 14 telas × 3 temas × 3 idiomas = 126 telas: nenhum erro de script, nada fora dos 640 × 480, nenhum texto cortado nas folhas e nos menus. Os retângulos não mudam com o tema.

| Elemento | Protótipo | `lume-menu` (`draw.rs`, `px::SUB_*`) |
| :--- | :--- | :--- |
| Menu com a linha da chamada (6 itens) | painel 382,7 × 323,3 em (128,7; 78,3); linhas a cada 41,2, a da chamada em y 228,9 com o modelo à direita | as linhas do menu de 7 itens da 12.1 (41,2 a cada linha) |
| Painel das folhas | 440 de largura no mínimo (27,5 em), centrado; cresce com um título longo (es, "No se pudo copiar la partida guardada": 468,3) | 440 no mínimo (`SUB_PANEL_MIN_W`), cresce com o título até 608 |
| Linha embaixo do título | 17 px, linhas de 22 px, 6 px acima e 8 px abaixo, x = 24 do painel; 1 ou 2 linhas em todas as telas | igual; até 3 linhas, a última com "…" |
| Opções da folha | 47,2 de passo | 47,6 de passo, 46 de altura (as do menu de até 4 itens) |
| Espera, 2 linhas de texto | painel 440 × 184,4 em y 147,8 | 440 × 191 (o título do aparelho tem 58 px; o do protótipo, 2,6 em) |

**Corte encontrado (texto da 5.5, não desta tarefa):** o aviso "O jogo reabre no mesmo ponto" em en ("The game reopens at the same point") e es ("El juego se reabre en el mismo punto") passa dos 384 px do cartão de aviso e é cortado, no protótipo e no `lume-menu` (`note.rs`, `MAX_W`). Em pt cabe (374,3). Encurtar o texto mexe no teste da 5.5 (`linkrun.rs`), por isso ficou para o usuário decidir.

| Aprovação do usuário | **pendente** (no console, na manhã de 2026-12-21) |
| :--- | :--- |

## Entrar sem o jogo (P-150, change `lume-link`, tarefa 10.6)

Um convite de GBA chega e este console não tem o jogo: a folha do convite (`link.js`, a mesma das telas aprovadas da 5.1) passa a oferecer **"Entrar sem o jogo"**, que abre o core sem conteúdo e recebe o jogo do outro console pelo cabo (o modo de um cartucho só, *multiboot*). Sem nenhum jogo do core aqui, Aceitar leva direto à pergunta; com outros jogos de GBA, eles vêm primeiro na lista "Com qual jogo?" e "Entrar sem o jogo" fica antes de Recusar. A pergunta tem a afirmativa em cima e o foco em Recusar (regra de toda confirmação), e o texto diz o que fazer no outro console: "No {c}, abra {g} no modo de um cartucho só. O jogo vem pelo cabo em uns 2 minutos." (pelo convite não dá para saber se o jogo tem esse modo). A espera usa o mesmo texto, sem cópia de save (não há jogo aqui). Sem `gba_bios.bin` na pasta `bios` do cartão: aviso em vermelho e o convite é recusado; o mesmo aviso aparece quando o `lume-run` recusa a abertura (arquivo `link-notice`). Telas: `?tela=link-sem-jogo`, `link-sem-jogo-lista`, `link-sem-jogo-espera`, `link-sem-jogo-bios`; na `revisao.html`, o grupo "P-150". Implementado antes da aprovação, a pedido do usuário (2026-12-21).

### Régua a 640x480 (2026-12-21)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git, `cache/tmp/singlepak/ruler.js`), `index.html?res=640x480`, retângulos do DOM relativos ao `#stage`: 5 telas (as 4 novas e, para comparar, `link-invite`) × 4 temas × 3 idiomas = 60 telas: nenhum erro de script, nenhum texto cortado, nada fora dos 640 × 480. Os retângulos não mudam com o tema. O `check-i18n.js` passa (442 chaves).

| Tela | Painel (x, y, l, a) | Texto | Linhas |
| :--- | :--- | :--- | :--- |
| `link-invite` (referência) | 96; 124,8; 448 × 230,4 | 2 linhas | Aceitar 256,5, Recusar 298,6 (foco), 42,2 cada |
| `link-sem-jogo` | 96; 109,7; 448 × 260,7 | 3 linhas nos três idiomas | Entrar sem o jogo 271,6, Recusar 313,8 (foco) |
| `link-sem-jogo-lista` | 96; 103,7; 448 × 272,6 (en 242,4: texto em 1 linha) | 2 linhas (en 1) | o jogo, Entrar sem o jogo, Recusar |
| `link-sem-jogo-espera` | 96; 119,6; 448 × 240,9 | 3 linhas | os três pontos, Cancelar |
| `link-sem-jogo-bios` | 96; 130,8; 448 × 218,5, título em vermelho | 3 linhas | Voltar |

Na `lume-ui` as folhas seguem a régua aprovada da 5.1 (`draw_link_body`: 448 de largura em x 96, linhas de 39,2); o teste `the_sheets_without_the_game_in_the_three_languages_fit` confere a folha inteira dentro da tela, longe da barra de status e das dicas, e nenhum texto cortado nos três idiomas.

| Aprovação do usuário | **pendente** |
| :--- | :--- |

## Faltam arquivos do MSX (change `msx-core`, tarefa 2.3, D6)

Folha que aparece **no lugar do jogo** quando o usuário abre um disquete (`.dsk`, `.m3u`) ou uma fita (`.cas`) de MSX sem a BIOS original em `bios/`. Cartucho nunca a mostra, porque abre com a C-BIOS. Qualquer geração completa basta para abrir o jogo; a folha pede um conjunto só, o do MSX2+: `MSX2P.rom` e `MSX2PEXT.rom`, mais `PANASONICDISK.rom` no disquete. Lista **só o que falta**; com um arquivo só, o título e o texto ficam no singular.

É a folha de aviso do `lume-link` (`.sbody.lk.warn`, a de `link-sem-jogo-bios`) com a lista entre o texto e o OK. Um só botão, OK, já com o foco: A ou B fecham e voltam ao mesmo jogo na lista. As dicas são as da lista, escurecidas atrás da folha, como nas outras folhas (ordem Y, X, B, A).

Código: `src/bios.js`, `link.css`, chaves `ms*` do `i18n.js`. Telas: `index.html?tela=msx-bios` (disquete, faltam os três), `msx-bios-fita` (faltam dois), `msx-bios-um` (disquete, falta só o do disco); na `revisao.html`, o grupo "msx-core 2.3". As três usam dados de demonstração com um sistema `msx` de exemplo (criado só ali quando a lista de consoles não o tem): na lista, o 1º jogo é disquete, o 2º é fita e o 3º é cartucho, que abre.

**"O relógio está errado"** (`tamagotchi-core` D4, pedido do usuário, 2026-12-27): o mesmo painel, com as mesmas
medidas, no lugar de um jogo que vive pela hora do console quando ela nunca foi acertada ou se perdeu com a
bateria. Duas linhas: "Acertar a hora" em cima, que abre o item das Configurações já nos campos, e "Agora não"
embaixo, com o foco; B também fecha. Teste: `lume/lume-ui/tests/clock_sheet.rs`. O usuário ainda vai conferir.

| Chave | pt | en | es |
| :--- | :--- | :--- | :--- |
| `msT` | Faltam arquivos do MSX | MSX files are missing | Faltan archivos del MSX |
| `msT1` | Falta um arquivo do MSX | An MSX file is missing | Falta un archivo del MSX |
| `msDisk` | Jogos em disquete precisam da BIOS original. | Disk games need the original BIOS. | Los juegos en disquete necesitan la BIOS original. |
| `msTape` | Jogos em fita precisam da BIOS original. | Tape games need the original BIOS. | Los juegos en cinta necesitan la BIOS original. |
| `msCopy` | Copie estes arquivos para a pasta **bios/** do cartão: | Copy these files to the **bios/** folder of the card: | Copia estos archivos en la carpeta **bios/** de la tarjeta: |
| `msCopy1` | Copie este arquivo para a pasta **bios/** do cartão: | Copy this file to the **bios/** folder of the card: | Copia este archivo en la carpeta **bios/** de la tarjeta: |
| `msOk` | OK | OK | OK |

O texto é `msDisk` ou `msTape`, um espaço e `msCopy` ou `msCopy1`, num parágrafo só.

### Régua a 640x480 (2026-12-26)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git, `cache/tmp/msx-sheet/ruler.mjs`), escala 1, retângulos do DOM relativos ao `#stage`: 3 telas × 4 temas × 3 idiomas = 36 telas, nenhum erro de script, nenhum texto cortado, nada fora da folha. Os retângulos são iguais nos quatro temas e nos três idiomas (o texto sempre ocupa 3 linhas). Valores em px: x; y; largura × altura.

| Elemento | `msx-bios` | `msx-bios-fita` | `msx-bios-um` |
| :--- | :--- | :--- | :--- |
| Folha | 96; 84,3; 448 × 311,4 | 96; 99,4; 448 × 281,2 | 96; 114,5; 448 × 251,0 |
| Título, 1 linha | 110,4; 98,7; 419,2 × 32,2 | y 113,8 | y 128,9 |
| Texto, 3 linhas | 110,4; 137,6; 419,2 × 90,7 | y 152,7 | y 167,8 |
| Arquivos, 30,2 cada | y 235,0, 265,2 e 295,5 | y 250,1 e 280,3 | y 265,2 |
| OK (foco) | 110,4; 339,1; 419,2 × 42,2 | y 324,0 | y 308,9 |

| Elemento | Fonte | Cor |
| :--- | :--- | :--- |
| Título | 28 px (1,75 em), peso 600, linha 1,15 | vermelho de aviso: `#f0503f` a 70% com `fg` |
| Texto | 22,4 px (1,4 em), linha 1,35 | `muted`; "bios/" em `fg`, peso 600, sem quebrar |
| Arquivos | 22,4 px, peso 600, linha 1,35; nome a 22,4 px da borda do texto (x 132,8) | `fg`; marcador "•" em `accent`, a 4,5 px da borda (x 114,9) |
| OK | 20 px (1,25 em) | `sel_fg` sobre `sel_bg` |

Espaços verticais: 14,4 de margem da folha; 6,7 entre título e texto; 6,7 entre texto e lista; 13,4 entre lista e OK.

| Aprovação do usuário | **pendente** |
| :--- | :--- |

## Controles por jogo no MSX, MSX2 e ColecoVision (change `msx-core`, tarefa 5.1, D11)

No menu do Fn (`jogo.html`) entra a linha **"Controles"**, só com um jogo de `msx`, `msx2` ou `colecovision` aberto. Ela fica depois de Reiniciar e de "Chamar outro console" e antes dos itens de save state; numa partida entre dois consoles também aparece, porque cada jogador usa o próprio mapa. São três telas, no painel do próprio menu:

1. **A lista** (`?tela=keys`): cada botão com a tecla dele. MSX e MSX2: A, B, X, Y, Start, L1, R1, L2, R2, L3 e R3. ColecoVision: os mesmos, mais o Select (depois do Start) e as quatro direções do analógico direito, no fim. "Só neste jogo" à direita do título. A barra de rolagem mostra que há mais linhas, e uma linha depois do foco fica sempre à vista; ▲▼ dão a volta. Botão trocado: um ponto e a tecla em destaque (a forma, além da cor, para valer também na linha em foco), e o rodapé ganha **X Padrão**, que desfaz só aquele botão. "Voltar ao padrão" é a última linha; sem nenhuma troca fica em cinza e não faz nada.
2. **A escolha da tecla** (`?tela=keys-pick`): um teclado desenhado em grade, aberto já na tecla atual. No MSX, as 88 teclas da matriz (os dois Shift são a mesma tecla), com os nomes do teclado na tela do core, e em cima "Botão 1 + espaço", "Botão 1", "Botão 2" e "Nenhuma"; a última linha é o teclado numérico ("Num"). No ColecoVision, o teclado numérico do controle, com os botões 1 a 4 ao lado e "Nenhuma" embaixo. A tecla em foco tem o fundo da seleção e um anel na cor de destaque, e o nome completo no alto à direita ("Num 7" não se confunde com "7"); a tecla em uso tem um traço embaixo. As setas dão a volta nas bordas; ▲▼ vão à tecla mais próxima da coluna de onde o movimento vertical partiu. A escolhe e volta à lista, B volta sem trocar. Escolher a tecla padrão desfaz a troca.
3. **A confirmação** (`?tela=keys-confirm`): "Voltar ao padrão?", Sim em cima e o foco em Não.

A troca vale ao fechar a tela; o Fn fecha tudo de qualquer uma das três e volta ao jogo, e o menu reabre em "Controles".

Código: `src/keys.js` (as grades, os padrões do D3 e do D10 e os movimentos são dados e funções sem DOM, para a `lume-run` copiar), `keys.css`, chaves `ks_*` do `i18n.js`. Parâmetros: `&sistema=msx|msx2|colecovision` (sem ele, a linha não aparece), `&trocas=1` (exemplo com botões trocados), `&foco=N`, `&botao=x`, e `?tela=menu-keys` (`&cabo=1` com outro console no cabo). Na `revisao.html`, o grupo "msx-core 5.1". A `jogo.html` passou a carregar o tema `lume-marcas`, que antes caía no Material escuro.

As teclas 取消 e 実行 dos MSX japoneses, fora da matriz comum, não entram.

### Apertos

`tools/check-keys.js` anda pela grade com os movimentos da tela e confere que **toda tecla é alcançável de qualquer outra**, que as 88 teclas estão lá uma vez cada, que cada botão abre na tecla dele e as regras das trocas.

| | MSX e MSX2 | ColecoVision |
| :--- | :--- | :--- |
| Escolhas | 92 | 17 |
| Setas na grade, da tecla padrão de um botão a outra qualquer | 4,2 em média, 8 no máximo | 2,2 em média, 4 no máximo |

Do jogo ao jogo, com o Fn para abrir e fechar, sem a linha do outro console (com ela, mais 1): B em "Nenhuma" 9 apertos; Start em Esc 12; X em Graph 13; X em Z 14; Start em Stop 15. No ColecoVision, X em 6 11; Start em `*` 13.

### Régua a 640x480 (2026-12-26)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git, `cache/tmp/keys-ruler.mjs`), escala 1, retângulos do DOM relativos ao `#stage`: 16 estados × 4 temas × 3 idiomas = 192 telas, nenhum erro de script, nenhum texto cortado, nenhuma sobreposição, nada fora do painel nem sobre as dicas. Os retângulos são iguais nos quatro temas e nos três idiomas. As 25 telas antigas conferidas da `jogo.html` (3 temas × 3 idiomas, 225 imagens) ficaram idênticas, ponto a ponto. Valores em px: x; y; largura × altura.

| Elemento | Medida |
| :--- | :--- |
| Menu com "Controles", 6 linhas | painel 128,7; 78,3; 382,7 × 323,3; a linha em y 228,9 |
| Menu com o outro console no cabo, 7 linhas | painel 128,7; 57,8; 382,7 × 364,5; a linha em y 249,5 |
| Lista | painel 100; 57,8; 440 × 364,5; 7 linhas à vista de 12 (MSX) ou 17 (ColecoVision), 409,6 × 41,2 cada, a 1ª em y 125,9 |
| Barra de rolagem | 524; 129,1; 6,4 × 281,9; a parte cheia tem 164,5 (MSX) ou 116,1 (ColecoVision) |
| Grade do MSX | painel 16; 45,9; 608 × 388,2; 8 linhas de 592 × 39, a 1ª em y 114,1 |
| Tecla do MSX | 35 de altura; letra 38,3 de largura; número do "Num" 27,7; 4 entre as teclas |
| Grade do ColecoVision | painel 100; 59,9; 440 × 360,1; 5 linhas de 424 × 56; número 80,3 × 51,5 |
| Confirmação | painel 100; 135,2; 440 × 209,6; Sim em y 230,4, Não em y 277,6, 47,2 cada |
| Dicas | y 440,5 |

| Elemento | Fonte | Cor |
| :--- | :--- | :--- |
| Botão, na lista | 20 px | `fg` |
| Tecla, na lista | 19,2 px | `fg`; trocada: `accent`, peso 600, com um ponto de 9,6 px |
| "Só neste jogo" | 19,2 px | `muted` |
| Tecla da grade | 20 px (MSX), 22,4 px (ColecoVision), peso 500; em foco, 700 | `fg` sobre `tile-bg-opaque`; em foco `sel-fg` sobre `sel-bg`, anel de 2,6 px em `accent` |
| Nome da tecla em foco | 22,4 px, peso 700 | `accent` |
| Texto da confirmação | 17 px (o das folhas do menu) | `muted` |

**A tela real (tarefa 5.3, 2026-12-26)** segue estas medidas (testes de régua no `lume-menu/src/keys.rs`) e difere do protótipo em:

- **Partida entre dois consoles:** a linha não aparece. Ali o menu é desenhado pelo RetroArch, que não sabe desenhar estas telas. O mapa escolhido antes vale na partida.
- **Jogo em `.7z`:** a linha não aparece. O core dá ao jogo o código do arquivo de dentro, que o menu não conhece, e a escolha se perderia.
- **A troca vale na hora:** o arquivo é gravado a cada A ou X, não ao fechar a tela.
- **Confirmação:** usa a folha que o menu já tem, cerca de 7 px mais alta.
- **Fonte e tema:** Roboto (a tecla trocada em negrito, sem o peso 600) e a paleta única do menu do Fn, sem os quatro temas.
- **Avisos que o protótipo não tinha:** a troca não gravada (cartão cheio ou só de leitura) e "Não foi possível ler o jogo".

Menor contraste dos textos do painel: 6,29 em `lume` e `lume-marcas`, 7,19 no Material escuro, 5,26 no Material claro; anel, traço e barra de rolagem, 5,26 ou mais. **Fora desta tarefa, já era assim em todo o menu do Fn:** no Material claro as dicas do rodapé ficam escuras sobre o jogo escurecido, difíceis de ler, e nos dois Material o fundo da linha em foco se distingue pouco do painel.

| Aprovação do usuário | **pendente** |
| :--- | :--- |

## Controle e botões (change `controller-profiles`, tarefa 1.3, D2, D5, D7)

Nas opções do console e do jogo entram duas linhas: **"Controle"** (só com mais de um tipo) e **"Botões"** (só com mais de um perfil). ◀▶ trocam o valor ali mesmo; A abre a tela com o desenho. No menu do Fn entra "Botões", com o nome do perfil à direita, que abre a mesma tela sobre o jogo.

A tela tem as mesmas duas linhas e um desenho do aparelho. Em cinza, o nome do botão do aparelho; em destaque, ao lado dele, o botão do console original. Um traço quer dizer que o botão não faz nada. Trocar o controle volta o perfil ao primeiro dele. A guarda e volta, B desfaz e volta. Com um jogo aberto, trocar o tipo de controle mostra "O controle novo vale na próxima vez que o jogo abrir".

Numa partida entre dois consoles o menu é desenhado pelo RetroArch, que não faz o desenho: ali a linha "Botões" só troca o perfil com ◀▶.

Código: `src/pads.js` (as tabelas da D5 e os apertos são dados e funções sem DOM), `pads.css`, chaves `pd_*`. Parâmetros: `index.html?tela=pads-sis|pads-jogo|pads&sistema=&controle=N&perfil=N` e `jogo.html?tela=menu-pads|pads&pads=<sistema>&controle=N&perfil=N`.

### Régua a 640x480 (2027-01-01)

Google Chrome sem tela, escala 1: 594 telas (todos os sistemas, controles e perfis, 2 temas, 3 idiomas), sem erro de script, texto cortado, rótulo sobre outro nem painel sobre as dicas. Valores em px: x; y; largura × altura.

| Elemento | Medida |
| :--- | :--- |
| Opções do console, com as linhas novas | painel 32; 62,3; 576 × 355,4 |
| Opções do jogo, com as linhas novas | painel 32; 62,3; 576 × 355,4 |
| Tela do desenho, no launcher | painel 32; 50,9; 576 × 378,1; desenho 48; 192,7; 544 × 222 |
| Tela do desenho, sobre o jogo | painel 32; 12,6; 576 × 411,7; desenho 48; 166,1; 544 × 222 |
| Menu do Fn com "Botões" | painel 128,7; 78,3; 382,7 × 323,3 |
| Nome do botão do aparelho | 16 px, `muted` |
| Botão do console original | 19 px, peso 700, `accent`; sem função, `muted` |

**Como ficou no launcher (tarefa 3.1,** `lume/lume-ui/src/app/pads_panel.rs`**, régua em** `tests/pads.rs`**).** As medidas da tela do desenho são as acima. Diferenças do protótipo:

- As linhas "Controle" e "Botões" das opções seguem as outras linhas: passam por **Padrão** e mostram "Padrão (valor herdado)". O valor herdado não é oferecido de novo. Quando o jogo tem um controle diferente do herdado, "Botões" só passa pelos perfis dele (o "Padrão" trocaria o controle; ele fica na linha "Controle").
- Nas folhas de opções, o passo das linhas é o do launcher (39,2), e a folha do console, com 8 linhas, rola.
- A tela do desenho não grava nada enquanto está aberta: A grava, B não. A sem mudança não cria exceção no jogo.
- □ △ ○ ✕ e as setas ◀▲▼▶ são desenhados (a Roboto não tem esses caracteres).
- Os dois consoles têm dois analógicos: o campo `right_stick` de um perfil ainda não esconde nada.

**Como ficou no menu do Fn (tarefa 3.2,** `lume/lume-menu/src/pads.rs`**, com a régua nos testes do arquivo).** Medido no protótipo a 640x480, só com a linha do perfil:

| Parte | Valor |
|---|---|
| Painel do desenho | 32; 45,7; 576 × 345,4; com a nota da próxima abertura, y 31,7 e altura 373,5 |
| Linha "Perfil" | 69,2 abaixo do topo do painel, altura 38,2 |
| Desenho | 48; 115,4 abaixo do topo do painel; 544 × 222 |
| Menu com a linha "Botões" | y 78,3 e altura 323,3; com outro console no cabo, y 57,8 e altura 364,5 |

- Não há a linha "Controle": o tipo só muda no launcher.
- Numa partida o RetroArch desenha o menu só com texto: a linha é `Botões: < Luta >`, e ◀▶ trocam o perfil nela.

## Cores da tela (change `launcher-adjustments`, tarefa 23.2, D14)

Pedido do usuário (2026-12-27): ajustes de cor na tela de configurações da tela, com predefinições de mais e de menos cor e um padrão, valendo para os menus e para os jogos; nomes "legais, tipo: vívido, filme", e o padrão com esse nome mesmo.

### Fluxo

1. **Configurações > Tela** ganha a linha **Cores**, a última, com a escolha atual à direita. As linhas que já existiam não mudam de lugar. A ou ▶ abre.
2. **Cores** abre no próprio painel, como "Todos os pacotes" no Sobre: a imagem de exemplo em cima e as predefinições embaixo. ▲▼ (ou ◀▶) passam por elas e **a tela inteira muda na hora**. A nota diz o que cada uma faz. B volta à linha Cores.
3. **Personalizado**, com A, abre os ajustes, com a mesma imagem no mesmo lugar: Saturação, Contraste e Temperatura, uma linha com barra cada, de −10 a +10, com o zero (a imagem de fábrica) no meio. ◀▶ mudam, B volta à lista.
4. **Voltar ao padrão**, a última linha de Personalizado: zera os três ajustes, escolhe Padrão e volta à lista com o foco nele. Sem confirmação.

**B mantém a escolha**, como nas outras telas das Configurações: o valor vale e é gravado na hora. Uma diferença do launcher de hoje: em Idioma e Tema, ▲▼ só movem o foco e A escolhe; aqui o foco já escolhe, para a cor aparecer enquanto se passa pela lista.

### Predefinições

Passos de saturação (10% cada), contraste (3% cada, em torno do cinza médio) e temperatura (+ quente, − fria). São valores de partida, vistos só no PC; os finais saem na 23.5, nos dois consoles.

| pt | en | es | id | Sat. | Contr. | Temp. | O que faz |
| :--- | :--- | :--- | :--- | ---: | ---: | ---: | :--- |
| Padrão | Default | Predeterminado | `std` | 0 | 0 | 0 | a imagem da tela, sem ajuste (nada é escrito no hardware) |
| Vívido | Vivid | Vívido | `vivid` | +5 | +2 | 0 | mais cor e mais contraste |
| Filme | Film | Cine | `film` | −2 | +2 | +5 | tons quentes, como no cinema |
| Aquarela | Watercolor | Acuarela | `water` | −5 | −4 | 0 | menos cor e menos contraste |
| Gelo | Ice | Hielo | `ice` | 0 | 0 | −6 | tons frios, mais azulados |
| Noir | Noir | Noir | `noir` | −10 | +3 | 0 | preto e branco |
| Personalizado | Custom | Personalizado | `custom` | livre | livre | livre | os ajustes do jogador; começa em zero |

Matriz de cada uma, sobre os valores de 0 a 1 como chegam ao painel (linhas R, G e B; o último número é a constante somada):

| id | R | G | B |
| :--- | :--- | :--- | :--- |
| `vivid` | 1,432 −0,311 −0,060 −0,030 | −0,158 1,279 −0,060 −0,030 | −0,158 −0,311 1,530 −0,030 |
| `film` | 0,911 0,124 0,024 −0,030 | 0,060 0,914 0,023 −0,028 | 0,051 0,100 0,698 −0,024 |
| `water` | 0,572 0,258 0,050 0,060 | 0,132 0,698 0,050 0,060 | 0,132 0,258 0,490 0,060 |
| `ice` | 0,760 0 0 0 | 0 0,880 0 0 | 0 0 1 0 |
| `noir` | 0,326 0,640 0,124 −0,045 | igual | igual |

A conta está em `matrix()`, no `src/colors.js` (no aparelho, em `lume-core/src/colors.rs`, com a luma BT.709, a única que o R36S aceita): saturação em torno da luma BT.601, depois contraste, depois temperatura. A temperatura só baixa canais, então o branco não estoura, mas a tela escurece um pouco no Filme e no Gelo.

### Se um console não fizer um dos ajustes

Cada ajuste é uma linha de `ADJ` no `src/colors.js`; ao sair uma, as outras só sobem.

- **Contraste precisa da constante.** A propriedade `CTM` do DRM (`struct drm_color_ctm`) é 3x3, sem lugar para ela; só com a matriz, "contraste" viraria brilho. A decidir na 23.1. Sem ele, todas as predefinições continuam diferentes entre si.
- **Temperatura é um ganho por canal.** O D14 lista no BCSH do R36S brilho, contraste, saturação e matiz, sem ganho por canal: também a conferir na 23.1. Sem ela, saem a linha, o Gelo e o Filme.

### Como abrir

`index.html?res=640x480&tema=lume&idioma=pt-BR&hora=14:35` mais:

| Estado | Parâmetro |
| :--- | :--- |
| Linha Cores em foco, no painel Tela | `&tela=cores` |
| Lista de predefinições | `&tela=cores-lista` (`&cores=vivid` põe o foco e a cor) |
| Personalizado, foco na saturação, no contraste, na temperatura ou em Voltar ao padrão | `&tela=cores-ajuste`, `cores-ajuste-con`, `cores-ajuste-temp`, `cores-ajuste-volta` |
| Valores de Personalizado | `&ajuste=3,-2,4` (saturação, contraste, temperatura) |
| Qualquer outra tela com uma cor | `&cores=<id>`, também na `jogo.html` (por exemplo `jogo.html?tela=menu&cores=film`) |

O filtro do protótipo é uma matriz SVG sobre o `#stage`. A imagem de exemplo é um desenho próprio: três tons de pele, céu em degradê, cores fortes, oito cinzas e a faixa de matizes.

### Régua a 640x480 (2026-12-27)

Google Chrome headless pelo protocolo DevTools (script de apoio fora do git), retângulos do DOM relativos ao `#stage`, na escala 1: 13 estados × 4 temas × 3 idiomas = 156 telas. Nenhum erro de script, nenhuma linha quebrada, nada fora do painel nem do rodapé. As imagens do tema Lume foram conferidas a olho nos três idiomas. Valores em px, com x 298,5 e largura 311,1 em todos.

| Elemento | y | altura | Observação |
| :--- | ---: | ---: | :--- |
| Linha "Cores", no painel Tela | 138 | 25,8 | passo 28,2; a nota em 171, "Vale no launcher, nos jogos e nos menus." só com o foco na linha |
| Título ("Cores", "Personalizado") | 53,7 | 22,1 | 19,2 px |
| Imagem de exemplo | 81,6 | 94 | cena 66, cinzas 14, matizes 14; canto 4 px; mesmo lugar nas duas telas |
| Predefinições, 7 linhas | 178,8 a 348 | 25,8 | passo 28,2; ✓ na escolhida |
| Nota da predefinição | 381 | 19 | uma linha nos três idiomas; termina em 400, e a área útil do painel em 423,5 |
| Saturação, Contraste, Temperatura | 178,8; 221,3; 263,9 | 25,8 | valor à direita: "+3", "−2", "Quente 4", "Fria 4" |
| Barra de cada ajuste | 207; 249,5; 292,1 | 8,8 | cresce do meio, com uma marca de 2 px no zero |
| "Voltar ao padrão" | 306,5 | 25,8 | nota em 339,5 |

### Perguntas para o usuário

1. **Os nomes e o conjunto:** Vívido, Filme, Aquarela, Gelo e Noir servem? Algum sai? Recomendo os cinco: no PC, cada um se distingue dos outros.
2. **Passar pela lista já escolhe, e B mantém.** Ou A escolhe e B volta à cor de antes? Recomendo **como está**: fica o que se vê, sem apertar mais nada.
3. **"Voltar ao padrão" zera os ajustes sem perguntar.** Ou pede confirmação? Recomendo **sem confirmação**: são só três valores.
4. **Personalizado começa em zero.** Ou a partir da última predefinição escolhida? Recomendo **zero**: o meio da barra é sempre a imagem de fábrica.

| Aprovação do usuário | **aprovado em 2026-12-27**, com as quatro recomendações |
| :--- | :--- |

## Cartão 2: sufixo, avisos e remoção segura (change `second-card`, tarefa 1.1)

Protótipo: `index.html?res=640x480&tema=lume&idioma=pt-BR&hora=14:35&relogio=b&tela=sd2-<estado>`, com dados de demonstração.

| Estado | `<estado>` |
| :--- | :--- |
| Jogo nos dois cartões; com o nome comprido; a folha dele | `grade`, `longo`, `menu` |
| Avisos: posto, posto sem jogos, verificando, retirado, retirado no meio do jogo, não lido, port do cartão 2 | `pos`, `vazio`, `verifica`, `tirado`, `jogo`, `ilegivel`, `port` |
| Painel Cartão: em uso, foco em remover, já pode tirar, formato não aceito, com defeito, identificador repetido | `cartao`, `remover`, `pode`, `formato`, `defeito`, `repetido` |

- **Sufixo:** "(SD1)" ou "(SD2)" depois do nome, na cor de destaque. O nome é cortado, o sufixo nunca. Um selo no canto da capa
  distingue os dois sem precisar do foco. Sem repetição, nem sufixo nem selo.
- **Painel:** "Remover cartão 2 com segurança" vem antes de "Instalar no cartão 2", que apaga tudo. Depois de liberado, a linha
  vira "Usar o cartão 2 de novo". "Instalar" continua oferecido para um cartão que não pôde ser lido, menos com o identificador repetido. "Pode tirar" só aparece com a resposta do serviço.
- **Avisos:** o toast do tema, 4 s. A linha "Cartão 2" do painel guarda o motivo depois que ele some.
- **Na `lume-ui` (3.2, testes em `lume/lume-ui/tests/card2.rs`):** as linhas seguem o passo do painel (28,3, não 25,8). Um aviso
  do cartão 2, e qualquer um que quebre em mais linhas, termina em y 413, como no protótipo, acima das dicas (os outros avisos
  seguem onde estavam); o que não cabe numa linha quebra e cresce para cima; o do reparo dura 10 s. Com as linhas do cartão 2 e o painel cheio, somem a
  última otimização, as linhas da expansão e o espaço sem uso, nesta ordem.

Medido no Chrome sem janela, 16 estados × 3 idiomas, em 2026-12-29. Nenhuma linha do painel quebra e nada sai dele. Px, origem no canto da tela.

| Elemento | x | y | largura | altura | Observação |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Nome do jogo repetido, cortado | 22,4 | 382,2 | 531,9 | 31 | 22,4 px; termina em reticências |
| Sufixo, com o nome cortado | 562,1 | 382,2 | 55,5 | 31 | a 7,8 px do nome; o conjunto fica centrado quando cabe |
| Selo na capa em foco | 412 | 178,5 | 52,5 | 25,7 | 19,2 px, peso 700, `panel-bg-opaque`; 0,35 em da borda do quadrado |
| Avisos | centrado | 361,7 | 211,8 a 531,8 | 51,2 | o mais largo é o "não lido" em português |
| Painel: linha do cartão 2 | 298,5 | — | 311,1 | 25,8 | logo abaixo de "Espaço livre" |
| Painel: "Remover cartão 2 com segurança" | 298,5 | 241,2 | 311,1 | 25,8 | uma linha nos três idiomas |
| Painel: nota da remoção | 298,5 | 302,4 | 311,1 | 38 | duas linhas |

| Aprovação | **provisória, da coordenadora, em 2026-12-29** (por delegação do usuário, que confirma no aparelho) |
| :--- | :--- |

## Armazenamento e "Formatar cartão 2" (change `second-card`, tarefa 1.3)

Protótipo: `index.html?res=640x480&tema=lume&idioma=pt-BR&hora=14:35&relogio=b&tela=<estado>`, com dados de demonstração
(`src/storage.js`; dá para navegar). `&cartoes=1` mostra o app sem cartão no slot 2.

| Tela | `<estado>` |
| :--- | :--- |
| Dock, início, consoles, lista, por tamanho, só o cartão 2 | `arm-dock`, `arm-inicio`, `arm-consoles`, `arm-jogos`, `arm-tamanho`, `arm-cartao2` |
| Listas de saves e de save states | `arm-saves`, `arm-states` |
| Opções de um jogo; de um save que tem um anterior guardado | `arm-opcoes`, `arm-opcoes-save` |
| Perguntas: copiar, mover, cópia numerada, save que não vai junto (copiando e movendo), save que troca, state | `arm-copiar`, `arm-mover`, `arm-numerada`, `arm-comum`, `arm-comum-mover`, `arm-save-troca`, `arm-state-copiar` |
| Perguntas: apagar o jogo (o quê, tudo, só o jogo), o save, voltar ao save anterior | `arm-apagar`, `arm-apagar-tudo`, `arm-apagar-jogo`, `arm-apagar-save`, `arm-voltar-save` |
| Progresso: copiando, conferindo, parar, pronto | `arm-copiando`, `arm-conferindo`, `arm-parar`, `arm-pronto` |
| Erros: não cabe, FAT32, sem segunda cópia, cópia diferente, cartão retirado, gravação | `arm-sem-espaco`, `arm-fat32`, `arm-recusa`, `arm-conferencia`, `arm-saiu`, `arm-gravacao` |
| Formatar: linha, pergunta, cartão ilegível, a pergunta dele, pronto, falha | `fmt2`, `fmt2-pergunta`, `fmt2-ilegivel`, `fmt2-ilegivel-pergunta`, `fmt2-ok`, `fmt2-falha` |
| Formatar: o progresso | `carregamento.html?tela=task&tarefa=format2` |

- **Nome e ícone:** "Armazenamento" (en "Storage", es "Almacenamiento"), com o desenho de um cartão, no Dock logo antes de
  Configurações. "Cartão" já é o painel das Configurações.
- **Caminho:** espaço dos cartões e o tipo (jogos, saves, save states) -> console -> lista -> opções de um item. Um item por vez.
- **Destino nas opções:** "Copiar para o cartão 2" já diz para onde vai, sem uma tela só para escolher. ◀▶ nas listas troca
  entre os dois cartões, o 1 e o 2; X ordena por tamanho. Sem cartão 2, somem o filtro, o SD1/SD2 e o que depende dele.
- **Toda ação pergunta antes,** com a ação em cima e Cancelar embaixo, com o foco. O aviso do que não vai como o esperado
  (save comum, nome com número, save que troca) fica numa faixa própria, logo acima das opções. Ao apagar um jogo, a opção
  mais perto de Cancelar é a que perde menos ("Só o jogo"), e uma segunda pergunta nomeia o que some, o que fica e diz que não
  dá para recuperar.
- **Mover:** a pergunta diz que o original só é apagado depois de a cópia ser conferida. Se a conferência falha, ele fica.
- **Progresso:** uma barra só, metade copiando e metade conferindo. B pergunta antes de parar, com o foco em Continuar; o
  trabalho segue enquanto a pergunta está na tela.
- **Save trocado:** o antigo fica guardado, e "Voltar ao save anterior" aparece nas opções daquele save. Os dois trocam de lugar.
- **Formatar cartão 2:** entre "Remover com segurança" e "Instalar". Aparece com qualquer cartão no slot 2, também o que não
  foi lido, menos o de identificador repetido. A opção diz "Formatar e apagar tudo". Uma falha avisa que o cartão pode ficar
  sem leitura até ser formatado de novo.

**Como ficou no launcher (tarefa 4.3).** O protótipo acompanha estas diferenças, já alinhadas nele:

- O cabeçalho é o de sempre (nome à esquerda, relógio e bateria), e a escolha do cartão ("◀ Os dois ▶") e a posição
  ("3 / 5") ficam na linha do contador, logo acima das dicas, como nas Fotos. No cabeçalho não cabiam com o relógio, a
  rede e a bateria.
- Na cópia, o botão que interrompe diz "Parar", e a frase é "Não desligue o aparelho.".
- Depois de "Parar", a linha diz "Parando…" até o cartão gravar o que já recebeu, e **B** não pergunta mais nada
  (visto no R36S em 2026-12-31: a tela seguia em "Copiando" por alguns segundos).
- Depois de mover, o foco vai com o item para o outro cartão, com o nome que ele tem lá.
- Uma leitura que passa de 0,25 s mostra "Lendo…". Antes disso a tela não muda.
- Um port aparece na lista, e A explica que ele se copia e se apaga pelo PC.
- Avisos que o protótipo não tinha: state sem slot livre, save que o console ainda não sabe achar, arquivo usado por
  outro jogo, cartão em uso, cópia de antes por terminar.

Google Chrome sem janela, em 2026-12-31: 41 telas × 3 idiomas, no tema Lume e, menos o progresso, em mais 3 temas (483
imagens). Nenhum erro de script, nada fora dos 640 × 480 nem do painel, nenhuma opção quebrada em duas linhas. Só o nome
comprido de um jogo é cortado, com reticências. Os retângulos não mudam com o tema. Px, origem no canto da tela.

| Elemento | x | y | largura | altura | Observação |
| :--- | ---: | ---: | ---: | ---: | :--- |
| Início: cartão 1, cartão 2 | 16 | 54,8 e 102,7 | 608 | 45,6 | nome e espaço em 19,2 px; barra de 8,8 |
| Início: jogos, saves, save states | 16 | 161,1; 205,6; 250,2 | 608 | 42,2 | |
| Listas: 8 linhas | 16 | 54,8 a 366,8 | 608 | 42,2 | a cada 44,6; nome em 22,4 px |
| Dicas | 0 | 439,6 | 640 | 40,4 | |
| Cartão escolhido e posição | 16 | 417 | 608 | 23 | na linha acima das dicas |
| Folha das opções de um jogo | 32 | 105,5 | 576 | 269 | 4 opções de 42,2, a partir de y 191,3 |
| Folha de copiar | 32 | 135,2 | 576 | 209,6 | em inglês, uma linha a mais: y 122,7 e 234,5 |
| Folha de mover | 32 | 122,7 | 576 | 234,5 | em inglês: y 110,3 e 259,5 |
| Folha mais alta (mover com save comum, em inglês) | 32 | 93,9 | 576 | 292,1 | |
| Folha de apagar um jogo | 32 | 114,1 | 576 | 251,8 | 3 opções, foco na de baixo |
| Segunda pergunta: tudo; só o jogo | 32 | 122,7; 110,3 | 576 | 234,5; 259,5 | tudo, em inglês e espanhol: y 106,6 e 266,7 |
| Progresso | 32 | 138,6 | 576 | 202,9 | barra em y 224,4, com 547,2 de largura |
| Painel: "Formatar cartão 2" | 298,5 | 269,4 | 311,1 | 25,8 | uma linha nos três idiomas |
| Painel: nota | 298,5 | 330,6 | 311,1 | 38 | duas linhas |
| Pergunta de formatar | 32 | 133,2 | 576 | 213,7 | Cancelar em y 290,3 |

| Aprovação | **provisória, da coordenadora, em 2026-12-31** (por delegação do usuário, que confirma no aparelho) |
| :--- | :--- |

Voltar: [Visão geral](visao-geral.md)
