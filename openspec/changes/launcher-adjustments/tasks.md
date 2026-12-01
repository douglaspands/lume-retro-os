# Tasks

Verificação desta change: testes de unidade (Rust do `lume/`, Python em `tests/unit`, suítes
de shell), o protótipo do launcher no navegador a 640x480 (telas novas aprovadas pelo usuário)
e o aparelho (GA36 e R36S, com um único cartão passado de um console ao outro: nunca os dois
ligados ao mesmo tempo). A imagem `vm` segue fora do ciclo (P-81).

**Escopo reduzido (decisão do usuário, 2026-11-18):** o menu do sistema pelo Fn, a dica do Fn
no rodapé do Dock, a dica dos atalhos e o reiniciar pelo código 66 (antigas 1.2, parte da 1.3,
3.1, 3.2, 3.3 e 3.4) passaram para a change `device-fixes` (D19 de lá, tarefas 3.5 e 9.10 a
9.13, junto com o Suspender e a saída do RetroArch das Configurações), com os mesmos modelos
aprovados. Esta change fica com as cores e os logos dos consoles.

## Grafo de execução

Regras do projeto em `openspec/config.yaml` (`rules.tasks`, `operations.apply`).

**Recursos exclusivos:** `CPU` (um build pesado por vez, sob a proteção de calor),
`ARCH:armv7` e `ARCH:aarch64` (um `lume pkg` por arquitetura), `GA36`, `R36S`, `USUARIO`
(ação física ou olho humano), `MERGE` (um merge por vez, seguido de `cargo test` do `lume/`,
`pytest tests/unit` e das suítes de shell).

**Executores:** `AG` = subagente em `out/worktrees/<nó>` (código e teste de unidade); `PR` =
sessão principal (merge, build, aparelho, aprovação do usuário).

**Depende da `device-fixes`:** o protótipo e o `lume-ui` desta change partem do launcher com o
menu do sistema da `device-fixes` já mesclado.

| Nó | Depende de | Recursos | Executor | Modelo | Onda | Janela |
|---|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 0 | |
| 1.4 | — | — | AG | opus | 0 | |
| 1.3 | 1.4 | USUARIO | AG+PR | opus | 1 | |
| 2.2 | 1.1 | — | AG | opus | 1 | J1, J2 |
| 2.1 | 1.1, 1.3, 1.4 | — | AG | opus | 2 | J1, J2 |
| 3.1 | — | USUARIO | AG+PR | opus | 0 | |
| 2.3 | 3.1 (protótipo) | — | AG | opus | 2 | J1, J2 |
| 2.4 | — | USUARIO | AG+PR | opus | 0 (protótipo), 2 (código) | J1, J2 |
| 3.2 | `device-fixes` 9.1 | — | AG | opus | 1 | J1, J2 |
| 3.3 | 3.1, 3.2 | — | AG | opus | 2 | J1, J2 |
| 5.1 | — | USUARIO | AG+PR | opus | 0 | |
| 5.2 | — | — | AG | opus | 1 | J1, J2 |
| 5.3 | 5.1, 5.2 | — | AG | opus | 2 | J1, J2 |
| 6.1 | — | USUARIO | AG+PR | opus | 0 | |
| 6.2 | — | GA36 | AG+PR | opus | 1 | J1 |
| 6.3 | 6.1, 6.2 | — | AG | opus | 2 | J1, J2 |
| 7.1 | — | USUARIO | AG+PR | opus | 0 | |
| 7.2 | `device-fixes` 3.4 | — | AG | opus | 1 | J1, J2 |
| 7.3 | 7.1, 7.2 | — | AG | opus | 2 | J1, J2 |
| 8.1 | — | USUARIO | AG+PR | opus | 0 | |
| 8.2 | 8.1, `device-fixes` 9.9 | — | AG | opus | 1 | J1, J2 |
| 9.1 | — | — | AG | opus | 1 | J1, J2 |
| 10.1 | — | — | AG | opus | 1 | J1, J2 |
| 11.1 | 5.1 | USUARIO | AG+PR | opus | 1 | |
| 11.2 | 5.1, 5.2, 11.1 | — | AG | opus | 2 | J1, J2 |
| 12.1 | — | USUARIO | AG+PR | opus | 1 | |
| 12.2 | 12.1 | — | AG | opus | 2 | J1, J2 |
| 12.3 | 12.1 | — | AG | opus | 2 | J1, J2 |
| 13.1 | — | USUARIO | AG+PR | opus | 2 | |
| 13.2 | 13.1 | — | AG | opus | 3 | J1, J2 |
| 14.1 | 1.4 | USUARIO | AG+PR | opus | 2 | J1, J2 |
| 14.2 | 14.1, 2.2 | USUARIO | AG+PR | opus | 3 | J1, J2 |
| 4.1 | 2.1, 2.2, 2.3, 3.3, 5.3, 6.3, 7.3, 8.2, 9.1, 10.1, 11.2, 12.2, 12.3, 13.2, 14.2 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 3 | |
| 4.2 | 4.1 | GA36, USUARIO | PR | — | 4 | J1 |
| 4.3 | 4.2 | R36S, USUARIO | PR | — | 5 | J2 |

Modelos aprovados pelo usuário em 2026-11-17; em 2026-11-30 o usuário pediu opus em todos os nós.

**Trilhas e caminho crítico:**

```
  1.4 (cores oficiais) --> 1.3 (protótipo, USUARIO) --+--> 2.1 (cores no Dock) --+
                                 ^                    |                          |
  1.1 (formato do tema) ---------+--------------------+--> 2.2 (logo colorido) --+--> 4.1 build
                                                                                       |
                                                                                       v
                                                                          4.2 GA36 (J1) --> 4.3 R36S (J2)

  caminho crítico: 1.4 -> 1.3 -> 2.1 -> 4.1 -> 4.2 -> 4.3
```

**Ondas:**
- Onda 0: 1.1, 1.4, 3.1, 5.1, 6.1, 7.1, 8.1 (AG, em paralelo; os protótipos terminam com a aprovação do usuário).
- Onda 1: 1.3 (termina com a aprovação do usuário), 2.2, 3.2, 5.2, 6.2, 7.2, 8.2, 9.1, 10.1, 11.1 e 12.1 (protótipos, terminam com a aprovação do usuário).
- Onda 2: 2.1, 2.3, 3.3, 5.3, 6.3, 7.3, 11.2, 12.2, 12.3, 13.1 e 14.1 (protótipos, terminam com a aprovação do usuário).
- Onda 3: 13.2 e 14.2, depois 4.1 (build dos pacotes, fila única de CPU).
- Onda 4: 4.2 (janela J1). Onda 5: 4.3 (janela J2).

**Janelas de aparelho:**
- **J1** (GA36, build da 4.1): o Dock contra o protótipo, as cores por console, as conferências
  da P-70 do GA36. O usuário navega e confere a tela.
- **J2** (R36S, o mesmo cartão): as mesmas provas e as medições da P-70 do R36S.

## 1. Interfaces congeladas e protótipo

- [x] 1.1 Congelar o formato do tema para as cores e os logos (D6, D7): tabela `[systems.<id>]` com `icon_bg`, `icon_fg`, `icon_sel_bg` e `icon_sel_fg`, resolução chave a chave (sistema no tema, na cadeia `extends`, depois o token geral), e `icons/<sistema>.color.png` com prioridade sobre a máscara do mesmo tema; parser e validação no carregamento do tema (sistema fora do catálogo é aviso, cor inválida é erro e cai para o herdado, chave desconhecida é aviso); `docs/lume-launcher/formato-de-tema.md` atualizado (tabela de tokens, exemplo, ordem de busca do logo colorido, "a distro não traz logos coloridos"). Verificação: testes de unidade do tema (herança de uma chave só, sistema sem tabela usa o geral, cor inválida cai para o herdado e registra erro, `.color.png` antes da máscara, busca na cadeia `extends`).
- [x] 1.3 (**Aprovada pelo usuário em 2026-12-01**, com o roxo do SNES mantido.) Tela nova no protótipo (`docs/lume-launcher/prototipo/`, D5): o Dock do tema Lume com as cores por console da 1.4, nos temas do protótipo e nos três idiomas; medidas a 640x480 numa tabela no `docs/lume-launcher/design-das-telas.md`. (O menu do sistema e as dicas do Fn estão no protótipo da `device-fixes` 4.1.) Verificação: o usuário aprova a tela no navegador a 640x480 (aprovação anotada na tabela com a data).
- [x] 1.4 Tabela das cores oficiais dos logos dos sistemas do catálogo (D6): para cada sistema com logo oficial conhecido, `icon_bg`/`icon_fg` e o par de foco, com a fonte de cada cor (guia de marca ou logo oficial publicado) e o contraste entre `icon_fg` e `icon_bg` de pelo menos 3:1; a tabela vai para o `theme.toml` do tema Lume como `[systems.*]`, com a fonte em comentário. Verificação: teste de unidade que lê o tema Lume e confere o contraste de cada sistema e que todo sistema da tabela existe no catálogo; a revisão das cores é a aprovação da 1.3.

## 2. Cores e logos no Dock

- [ ] 2.1 `lume-ui`, cores por console (D6): o tile, a máscara do logo e a sigla usam os tokens resolvidos do sistema, normal e em foco; temas sem `[systems.*]` desenham como hoje. Verificação: testes de tela em `lume/lume-ui/tests/ui.rs` com o tema Lume (cor do SNES e do Mega Drive no tile e no foco, conferidas contra a tabela da 1.3) e com o Material escuro (cor geral em todos); no aparelho, captura do Dock comparada com o protótipo (J1, J2). Feito (2026-12-01, código e testes; prova no aparelho J1/J2 pendente): o Dock resolve o par do tile e da sigla (normal e em foco) pelo `Theme::system_color` para cada console, e os itens do launcher (Favoritos, Recentes, Configurações) e os temas sem `[systems.*]` ficam com os tokens gerais; testes `dock_colors_per_console_in_the_lume_theme` (SNES `#ffffff`/`#4f43ae` em foco e `#4f43ae`/`#ffffff` ao lado, Mega Drive `#117bbd`/`#ffffff` e o par invertido em foco, Favoritos no foco geral) e `dock_in_one_color_without_a_systems_table` (Material escuro); o `FakeCanvas` passou a guardar a cor dos textos; os testes de logo e de régua do Dock procuram o tile pela cor do sistema. Com isto o Lume Marcas também mostra a sigla na cor da marca no aparelho.
- [ ] 2.2 `lume-ui`, logo colorido do cartão (D7): `icons/<sistema>.color.png` desenhado como imagem RGBA, reduzido ao tamanho do tile na decodificação, com prioridade sobre a máscara e a mesma busca na cadeia `extends`; o teto do cache de ícones vale para os dois tipos; teste do pacote que recusa qualquer PNG em `themes/` da imagem. Verificação: testes de unidade (um tema de teste com `snes.color.png` e `nes.png`: SNES colorido, NES em máscara; cache dentro do teto com logos grandes) e o teste do pacote; no aparelho, um tema do cartão com um logo colorido (J1).

- [ ] 2.3 (Protótipo feito e mesclado em 2026-11-18: o contador numa linha própria entre o nome em foco e as dicas, alinhado à direita, x da borda direita 620,8 e y 418,7; a grade perde 23 px e mantém 2 fileiras. Visto pelo usuário na captura da grade; falta a aprovação formal ao retomar a change.) Contador de jogos na lista (pedido do usuário, 2026-11-18): o contador sai do meio do rodapé e vai para o canto inferior direito, logo acima das dicas dos botões, sem cobrir as dicas nem o nome do jogo em foco; primeiro no protótipo (com a 3.1), depois no `lume-ui`. Verificação: o usuário aprova no navegador; teste de tela e de régua da grade (o `footer_centered_and_counter_in_the_middle` muda para a posição nova); no aparelho, J1 e J2.

- [ ] 2.4 Zona de risco do brilho na barra (pedido do usuário, 2026-11-18): o GA36 ficou com os 10 níveis liberados (sem o `backlight_max`, só o `backlight_boot 7` para o boot sem brilho salvo); a barra do brilho (a linha da borda esquerda do Fn + volume, desenhada pelo `lume-menu` e pelo patch 0011 do RetroArch, e a barra de Brilho das Configurações) mostra os níveis a partir de um limite do perfil (proposta: `backlight_warn 8` no `ga36.conf`) em outra cor (vermelho ou âmbar do tema), ou um ponto no limite; as duas variações no protótipo primeiro, para o usuário escolher. O aprendizado do limite por aparelho continua na change do P-95. Verificação: o usuário escolhe e aprova no navegador; testes de tela e do `lume-input` (a linha nova, a cor na zona); no aparelho, J1 e J2.

- [x] 2.5 Achados no GA36 em 2026-12-01 (pedido do usuário): (a) o contador dizia "1 jogos": singular para um jogo nos três idiomas (chave `game`), no Dock, nos Favoritos, nos Recentes e na busca, e no protótipo; (b) o serviço `lume-index` aparecia como `crashed` no `rc-status` a cada scan terminado (o scan é um trabalho único, mas rodava como daemon do OpenRC): agora roda em segundo plano sem ser registrado como daemon (`env -u RC_SVCNAME start-stop-daemon`), e o `stop` só termina um scan ainda vivo, sem linha de erro no log. Verificação: testes de tela do `lume-ui` e `tests/unit/test_lume_index_service.py`; no GA36, o script novo em `/etc` (RAM): dois `restart` seguidos, scan registrado no log, `rc-status` em `started` e nenhum `daemon.err`. O "1 jogo" na tela do aparelho fica para a J1.

## 3. Relógio na tela e acerto da hora (P-102, incluído pelo usuário em 2026-11-18)

- [ ] 3.1 (Protótipo feito e mesclado em 2026-11-18, `docs/lume-launcher/prototipo/` e a seção "Relógio e acerto da hora" do `design-das-telas.md`. **Decidido pelo usuário:** posição **B, canto superior esquerdo** (visto no Dock e na grade). **Respondido pelo usuário em 2026-11-30:** (a) unificar a altura do cabeçalho do Dock com a das outras telas (a bateria do Dock desce para o mesmo y; falta ajustar o protótipo e a régua); (b) data `AAAA-MM-DD` em todos os idiomas; (c) 24 h sempre; (d) relógio ligado de fábrica; (e) L1/R1 nos campos do acerto mantidos. Falta a aprovação final das telas no navegador, depois do ajuste (a).) Protótipo do relógio (`docs/lume-launcher/prototipo/`): 2 ou 3 variações de posição (ao lado da bateria no canto superior direito, no canto superior esquerdo, centralizado no topo) para o usuário escolher; formato de 24 h; nas Configurações, as linhas "Mostrar relógio" (interruptor) e "Acertar a hora" (seletores de data e hora pelo direcional, com confirmação vertical); o estado "hora nunca acertada" sem relógio; nos temas e nos três idiomas; medidas a 640x480 no `docs/lume-launcher/design-das-telas.md`. Verificação: o usuário escolhe a posição e aprova as telas no navegador (aprovação anotada com a data).
- [x] 3.2 Pedido de acerto da hora (o `lume-ui` roda como `game`): um pedido em `/run/lume/clock/` atendido por um serviço root que chama `lume-clock set <epoch> manual` (o `lume-clock` da `device-fixes` 9.1, que grava o sistema, o RTC e o `ROMS/system/clock`); a marca "hora já acertada por uma fonte real" guardada pelo `lume-clock` e lida pelo `lume-ui`. Verificação: testes do shell com relógio falso (pedido válido acerta e marca, pedido inválido recusado e registrado) e do leitor da marca.
- [ ] 3.3 `lume-ui`, relógio e Configurações: o relógio no lugar aprovado em todas as telas, redesenhado uma vez por minuto só com a tela acesa, escondido sem a marca da 3.2; as linhas "Mostrar relógio" e "Acertar a hora"; textos en/pt/es. Verificação: testes de tela (mesmo lugar em cada tela, desligado some, sem marca não aparece, acerto grava o pedido, régua igual à tabela da 3.1); no aparelho, J1 e J2.

## 5. Telas de carregamento com barra de progresso (P-100, incluído pelo usuário em 2026-11-18)

- [ ] 5.1 Protótipo das telas de carregamento (`docs/lume-launcher/prototipo/`): (1) inicialização do sistema; (2) carregamento do jogo, do A no launcher até o primeiro quadro; (3) finalização do jogo, da gravação da SRAM até a volta ao launcher; (4) encerramento e reinício do sistema; (5) tarefa demorada genérica (verificação e TRIM do cartão, indexação das listas, `push`, migrações). Todas com barra de progresso; **o tipo de barra de cada tela é decidido com o usuário tela a tela** (por etapas conhecidas, por bytes, ou indeterminada quando não há como medir); temas, três idiomas e medidas a 640x480 no `design-das-telas.md`. Verificação: o usuário aprova cada tela e o tipo de barra no navegador (aprovação anotada com a data).
- [ ] 5.2 Fonte do progresso: um protocolo único e barato para quem tem etapas publicar o andamento (por exemplo um arquivo em `/run/lume/progress/` com etapa, total e texto, lido pela tela), usado pelo boot (só as etapas que ele já registra: nada novo no caminho do boot, P-58), pelo `lume-run` (core carregado, conteúdo carregado, primeiro quadro pelo contador de quadros), pelo fim da sessão (gravar, `sync`, remontar, desligar) e pelos scripts demorados. Verificação: testes do formato e de cada publicador com relógio falso; o boot não fica mais lento (tempo de boot medido antes e depois na J1).
- [ ] 5.3 Desenho das telas no sistema (o `lume-ui` ou uma tela leve própria onde o `lume-ui` ainda não roda, como no fim da sessão e no desligar; a tela de inicialização é o splash da 11.2), no tema ativo, com a barra aprovada na 5.1. Verificação: testes de tela de cada uma com o progresso falso da 5.2 e a régua igual à tabela da 5.1; no aparelho, J1 e J2 (cada tela vista, sem piscar entre elas e o launcher ou o jogo).

## 6. Wi-Fi completo nas Configurações (P-66, incluído pelo usuário em 2026-11-18)

- [ ] 6.1 Protótipo do painel Wi-Fi: ligar e desligar, rede conectada (nome e endereço), procurar redes (nome, sinal, cadeado), redes salvas com Conectar e Esquecer, e o teclado da tela para a senha (maiúsculas, números e símbolos, mostrada como pontos); temas, três idiomas, régua a 640x480. Verificação: o usuário aprova no navegador.
- [ ] 6.2 Acesso à rede pelo usuário `game`: conferir no GA36 se o `nmcli` liga, procura, conecta e apaga sem polkit e se as redes sobrevivem ao reboot; senão, o ajudante root `lume-netd` (verbos fixos, socket em `/run/lume/`, senha por stdin ou arquivo `0600`, nunca em argumento nem log); autoconexão no boot e quando o adaptador aparece, fora do caminho do boot. Verificação: testes com backend falso (lista, conectar, senha errada, esquecer, argv sem a senha). Feito (2026-12-01): o `nmcli` funciona sem polkit, mas o perfil some no reboot (`/etc` na RAM), então entrou o `lume-netd`, com as redes em `ROMS/system/network/`; senhas em texto no cartão exFAT aceitas pelo usuário (opção a). Falta a prova com o dongle (J1).
- [ ] 6.3 `lume-ui`, painel Wi-Fi e teclado da tela, com as chamadas numa thread com tempo limite. Verificação: testes de tela com o backend falso; no aparelho (J1), conectar com o dongle RTL8821CU, reboot com a rede salva, e a prova do SSH pela rede (código novo derruba o antigo, `root` sem senha recusado).

## 7. Bluetooth nas Configurações, com foco em fone (P-67, incluído pelo usuário em 2026-11-18)

- [ ] 7.1 Protótipo do painel Bluetooth: ligar e desligar, pareados (Conectar, Desconectar, Esquecer), procurar só a pedido (15 s, fones primeiro), escolher = parear, confiar e conectar. Verificação: o usuário aprova no navegador.
- [ ] 7.2 Som no fone Bluetooth com `bluez-alsa` (sem PulseAudio nem PipeWire): o ALSA padrão vai para o fone enquanto conectado e volta ao alto-falante quando ele cai, sem reiniciar o jogo; as teclas de volume mexem no fone (uma saída a mais na escala da `device-fixes` 3.4); latência do A2DP medida. Verificação: testes com backend falso da troca de saída; no aparelho (J1), som do launcher e de um jogo no fone e a volta ao alto-falante.
- [ ] 7.3 `lume-ui`, painel Bluetooth; um controle pareado pelo painel continua virando o jogador seguinte. Verificação: testes de tela com backend falso; no aparelho (J1), parear um fone e um controle.

## 8. Modo avançado: acesso completo ao RetroArch (P-101, incluído pelo usuário em 2026-11-18)

- [ ] 8.1 Protótipo da opção "Modo avançado" nas Configurações (com confirmação vertical e aviso do que muda); o que o modo libera além do RetroArch fica decidido com o usuário no protótipo. Verificação: o usuário aprova no navegador.
- [ ] 8.2 Com o modo ligado, o script do frontend desliga a `lume_menu_lock` (patch da `device-fixes` 9.9) e mostra de novo os itens da tela principal do RetroArch; com ele desligado, volta a trava; o valor fica no cartão e vale a partir do próximo jogo. Verificação: testes do script (as chaves certas em cada modo, o valor sobrevive ao reboot); no aparelho (J1), entrar na tela principal do RetroArch só com o modo ligado.

## 9. Idioma do RetroArch igual ao do launcher (P-107, pedido do usuário em 2026-11-19)

- [ ] 9.1 O idioma do launcher manda; o RetroArch sempre segue. Hoje a troca em Configurações → Idioma já grava o `user_language` no `retroarch.cfg` do cartão (`set_retroarch_language`, `lume/lume-ui/src/app.rs`), mas só no momento da troca. Fazer: (a) reconciliar ao subir o launcher e antes de cada jogo do RetroArch: se o `user_language` do cartão não corresponde ao idioma do launcher (`retroarch_language` do `lume-core`), regravar com a mesma escrita atômica e uma linha no log; cobre o `retroarch.cfg` restaurado de fábrica (`user_language = "0"`), o cartão vindo de outro console e uma troca feita fora do Lume; (b) o idioma do RetroArch fora do menu dele: a opção de idioma escondida mesmo no "Modo avançado" (8.2), ou, se o usuário preferir mantê-la lá, uma troca feita no RetroArch é desfeita no jogo seguinte pela reconciliação (a), e o `docs/FRONTEND.md` diz que o idioma vem do Lume; (c) o `ui_lang` do `lib.sh` (mensagens de tela dos serviços) passa a ler o idioma do launcher, a mesma fonte, e não o `user_language`. Verificação: testes do `lume-ui` (launcher em `pt` com o cartão em `"0"` regrava `"7"` ao subir; já igual não escreve; a troca de idioma regrava como hoje) e do `lib.sh` (`ui_lang` igual ao idioma do launcher); teste do `retroarch-lume.cfg` (a opção de idioma escondida, se for o caminho escolhido); no aparelho, pelo cabo: trocar o idioma no launcher pelo `dev keys` e conferir o `user_language` e o menu do RetroArch no idioma novo pelo `dev shot`; restaurar o `retroarch.cfg` de fábrica e conferir a reconciliação no jogo seguinte (J1, J2).

## 10. RetroArch sem os comandos que ficaram sem uso (decisão do usuário, 2026-11-19)

- [ ] 10.1 O patch `aports/retroarch/0012-lume-hud-hint-menu.patch` (da `lume-hud-actions` 4.3 e 4.5) acrescentou os comandos `LUME_HUD` e `LUME_HINT` e os widgets da barra e da dica no RetroArch; desde a mudança de escopo de 2026-11-17/18 (tudo sobre o jogo vem do sistema) quem desenha a barra e a dica é o `lume-menu`, e o `lume-run` nunca manda esses comandos (`lume/lume-run/tests/run.rs` garante). Fazer: tirar do patch os comandos `LUME_HUD` e `LUME_HINT` e os dois widgets, mantendo o `LUME_MENU` (reserva do menu quando o `lume-menu` falha, D14 da `lume-hud-actions`); `pkgrel` novo do `retroarch`; os comentários do `lume-menu/src/bar.rs` e do `lume-run/src/menu.rs` que citam os comandos atualizados. Verificação: `tests/unit/test_retroarch_patches.py` (o patch aplica sobre a versão fixada, só o `LUME_MENU` registrado); o build do RetroArch nas duas arquiteturas entra na 4.1; no aparelho, pelo cabo, a barra e a dica do `lume-menu` continuam e o menu de reserva ainda abre com o `lume-menu` ausente (J1, J2).

## 11. Splash de boot com saída pelo R2 (P-12, incluída pelo usuário em 2026-11-30; D9)

- [ ] 11.1 Protótipo do splash (`docs/lume-launcher/prototipo/carregamento.html`, a partir da tela de inicialização da 5.1): mostrar ou não a dica "R2: console"; a tela do console depois do R2 (o log desde o começo e as mensagens seguintes, como aparecem no painel a 640x480); a troca automática numa falha (etapa com erro, shell de emergência); temas e três idiomas, régua a 640x480 no `design-das-telas.md`. Verificação: o usuário aprova no navegador (aprovação anotada com a data).
- [ ] 11.2 Splash no sistema: o kernel sem texto no painel (o log continua no buffer, na serial e no arquivo do boot); o splash a partir do initramfs até o launcher desenhar, sem piscar, com as etapas da 5.2 e nada novo no caminho do boot (P-58); o R2 lido pelo evdev em qualquer momento do splash; no R2 ou numa falha (etapa com erro, shell de emergência) o splash sai e o console mostra o log desde o começo (`/dev/kmsg` e o log do boot) e segue até o launcher; o boot seguinte volta ao splash. Verificação: testes com entrada e boot falsos (R2 sai, falha sai, sem R2 fica até o launcher), o log do boot com as mesmas linhas com e sem splash; tempo de boot medido antes e depois (não aumenta); no aparelho, J1 e J2: splash do ligar ao Dock, R2 no meio do boot mostra o console, uma falha provocada mostra o erro sem o R2.

## 12. Mais slots de save state e avisos na tela (P-121, incluída pelo usuário em 2026-11-30; D10)

- [x] 12.1 Protótipo: (a) os save states do menu do jogo com mais slots (número máximo ou lista rolável, a decidir), cada um com a imagem, a data e a hora; (b) os avisos sobre o jogo (`jogo.html`, na camada do menu do Lume): estado gravado, carregado, slot trocado e falha (slot vazio, erro de gravação), com o slot e o tempo na tela; (c) o atalho do Fn para trocar de slot durante o jogo (proposta: Fn+direcional) e o lugar dele na dica dos acordes; temas, três idiomas, régua a 640x480 no `design-das-telas.md`. Revisão (usuário, 2026-12-01: "todas as opções de save state disponíveis"): (d) só a **lista rolável** (a grade sai do protótipo); (e) **apagar um slot** na lista (botão a decidir no protótipo, proposta X), com a confirmação "Sim" em cima e "Não" em foco embaixo; (f) o **menu do Lume no jogo** com Gravar estado, Carregar estado e ◀ Slot N ▶ (lugar na lista e textos nos três idiomas), na tela `jogo.html`. Verificação: o usuário aprova no navegador (aprovação anotada com a data). **Aprovada pelo usuário em 2026-12-01**, com as recomendações: numeração a partir de 1; "Novo slot" mantido; aviso no canto inferior esquerdo (2 s, 1,5 s na troca, 3 s na falha); Fn+◀▶ troca de slot (Fn+▲▼ livres); X apaga, com a confirmação; menu: Voltar ao jogo, Gravar estado, Carregar estado, ◀ Slot N ▶, Encerrar jogo, Reiniciar, Menu do RetroArch; Carregar num slot vazio fica ativo e mostra "Nada para carregar"; "Gravar estado" em todo lugar (a dica do Fn+R1 deixa de dizer "Salvar estado"); aviso "Slot N apagado" depois de apagar.
- [ ] 12.2 `lume-ui` e `lume-core`: os slots no menu do jogo como aprovados (lista rolável sem máximo, "Novo slot", imagem, data e hora do arquivo), dentro do registro de core (D7 da `lume-launcher`); apagar um slot com confirmação (o estado e a imagem saem juntos, só dentro da pasta de states do jogo); textos en/pt/es. Verificação: testes de unidade e de tela (vários slots, mais de uma página, slot vazio, data do arquivo, apagar confirmado e cancelado, régua igual à tabela da 12.1); no aparelho, J1 e J2. Feito (2026-12-01, código e testes; prova no aparelho J1/J2 pendente): `lume_core::states` lista os slots com a data do arquivo, apaga estado e imagem só dentro da pasta de states (recusa `..`, pasta fora de `states/`, link e pasta) e esquece o core do slot no registro; `lume-ui/src/slots.rs` (lista, teclas, rolagem, confirmação) e a tela em `app.rs` com a régua de 2026-11-30; o "Novo slot" usa o primeiro número livre de qualquer core (nunca sobrescreve o estado de outro core) e inicia com `state_slot=N`; a confirmação é a folha padrão do `lume-ui` (mesmos números da de Reiniciar, 576 × 177,7 em y 151,2), não os números do Chrome headless de 2026-12-01.
- [ ] 12.3 Avisos no jogo e o menu do Lume: os itens Gravar estado, Carregar estado e ◀ Slot N ▶ no menu do jogo (`lume-run/src/menu.rs`, desenhados pelo `lume-menu`; o menu fecha antes de gravar, para a imagem ser a do jogo; sem esses itens em runner sem save state e no menu reserva `LUME_MENU`); o `lume-run` confere o arquivo do slot depois de cada ação de estado (gravar, carregar, trocar de slot, pelo menu ou pelo Fn) e passa o resultado ao `lume-menu`, que desenha o aviso; o atalho de troca de slot na tabela do `lume-input` e o slot no RetroArch pelo comando de rede (nomes conferidos no RetroArch fixado); runner sem save state não mostra aviso. Verificação: testes com RetroArch falso (gravou: aviso de sucesso; slot vazio: aviso de falha; erro de escrita: falha; gravar pelo menu fecha o menu antes do `SAVE_STATE`), testes de tela do `lume-menu` (os itens novos nos três idiomas) e do `lume-input`; no aparelho, J1 e J2. Feito (2026-12-01, branch `la/12.3`, falta a prova no aparelho): `lume-run/src/slots.rs` (slot atual numerado a partir de 1, ciclo até um vazio depois do último, fila com 100 ms entre comandos, conferência do arquivo e os avisos), menu com os 7 itens (`menu.rs`; sem eles em port, "não responde" e `LUME_MENU`), `lume-menu` com a linha de valor e a dica "◀▶ Trocar de slot", passo de 41,2 px e o aviso `note` (`note.rs`), Fn+◀▶ = `slot_prev`/`slot_next` nas tabelas do `lume-input` (também o direcional em chapéu dos controles externos), "Gravar estado" no `gametext`, pop-up de save state do RetroArch desligado. Comandos conferidos no RetroArch 1.22.2: `STATE_SLOT_PLUS`/`STATE_SLOT_MINUS` (não há comando que escolha o slot pelo número). Aberto: o RetroArch mostra o seu "State slot: N" a cada passo (tirar pede patch, decisão do usuário).
## 13. A dica do Fn no meio da barra de baixo (P-106, incluída pelo usuário em 2026-12-01; D11)

- [x] 13.1 (**Aprovada pelo usuário em 2026-12-01**: a dica inteira "Fn Menu" centrada, só no Dock.) Protótipo: na tela principal (a lista de consoles, o Dock) a dica do Fn fica no centro da barra de dicas de baixo, sob o meio da tela, alinhada ao botão Fn dos dois consoles; as outras dicas dos lados ("◀▶ Navegar" à esquerda, "A Selecionar" à direita); o texto mais longo dos três idiomas não encosta na dica do centro; decidir se a regra vale também nas outras telas que mostram o Fn (grade de jogos, Configurações). Temas claro e escuro, três idiomas, régua a 640x480 no `design-das-telas.md`. Verificação: o usuário aprova no navegador (aprovação anotada com a data).
- [ ] 13.2 `lume-ui`: a barra de dicas como aprovada na 13.1 (a dica do Fn centrada nas telas decididas), com a régua igual à tabela da 13.1; a referência `home` do `lume dev shot` (`tests/device/shots/<console>/home.png`) regravada na J1/J2. Verificação: testes de tela (posição do centro da dica do Fn = 320 px, nos três idiomas, sem sobrepor as outras dicas); no aparelho, J1 e J2. Feito (2026-12-01, código e testes; a referência `home` do `lume dev shot` e a prova no aparelho J1/J2 pendentes): o `draw_hints` centra na tela a dica que tem o Fn e divide as outras em duas metades, a primeira à esquerda e o resto à direita, com o espaço de sempre (1,44 em); sem o Fn, a barra continua centrada como antes; só o Dock mostra o Fn (escopo aprovado). Teste `dock_footer_shows_the_fn_hint_in_the_middle` (en, pt, es: centro da dica inteira a 320 ± 1, espaço de 23 px dos dois lados, nada fora da tela).

## 14. Cores dos demais consoles e o tema "Lume Marcas" (pedido do usuário em 2026-12-01; D12)

- [x] 14.1 Tema Lume: `[systems.*]` para os sistemas do catálogo que ainda não têm cor: gb, gbc, gba, pcengine, pcenginecd e atari2600 na cor da marca (fonte anotada em comentário, como na 1.4: guia de marca ou logo oficial; cor não confirmada fica marcada como tal), arcade e ports (sem marca) com uma cor própria do Lume; contraste sigla/tile de 3:1 no mínimo (teste da 1.4); o `temas/lume.js` do protótipo igual ao `theme.toml`; a tabela "Cores por sistema" do `design-das-telas.md` com as linhas novas. Verificação: testes do tema (Rust e protótipo) e o usuário aprova no navegador (`&consoles=catalogo`, aprovação anotada com a data). **Aprovada pelo usuário em 2026-12-01** (gb `#e60012`, gbc `#009494`, gba `#13007c`, pcengine e pcenginecd `#ee3c20`, atari2600 `#e41b23`, arcade e ports na paleta do Lume).
- [ ] 14.2 Tema "Lume Marcas" (id `lume-marcas`; en "Lume Brands", es "Lume Marcas"), na imagem ao lado do Lume, que continua o padrão: herda do Lume, com os tiles no azul geral do Lume (sem o fundo colorido por console) e a sigla na cor da marca de cada sistema (tom mais claro da mesma marca quando a cor não dá 3:1 no tile azul, anotado); os logos reais vêm só do cartão, em `ROMS/themes/lume-marcas/icons/<sistema>.color.png` (o usuário coloca; nenhum logo de fabricante no repositório nem na imagem, D7), e um sistema sem logo no cartão mostra a sigla; o `LEIA-ME-temas.txt` explica onde pôr os logos desse tema; o protótipo mostra o tema (`tema=lume-marcas`, com as siglas) e um `catalog.js` local com logos continua fora do git. Verificação: testes de tela (tema carrega, herança, sigla na cor da marca, logo `.color.png` do cartão no lugar da sigla, sistema sem logo com a sigla, contraste), três idiomas no nome do tema, régua igual à do Dock; o usuário aprova no navegador; no aparelho, J1 com logos do usuário no cartão. Feito (2026-12-01): `themes/lume-marcas/theme.toml` (herda do `lume`; cada sistema com as quatro chaves: tile geral `#1A252F`/`#4DB3FF`, sigla na cor da marca ou tom derivado anotado), logos do cartão em `ROMS/system/lume/themes/lume-marcas/icons/` (pasta só com `icons/`, já suportada), `LEIA-ME-temas.txt`, `temas/lume-marcas.js` e `th_lume-marcas` no protótipo, tabela e URLs em `design-das-telas.md`; testes Rust (tema, herança, nomes, logo sintético no lugar da sigla, régua do Dock) e Python (contraste, tons derivados, tile geral). A cor por sistema no Dock do `lume-ui` veio com a 2.1 (mesclada em 2026-12-01). **Aprovado pelo usuário no navegador em 2026-12-01** (piso de contraste de 3:1 mantido); falta o J1.

## 4. Build e provas nos consoles

- [ ] 4.1 Build dos pacotes mudados (`lume-launcher`, `lume-core`, o `retroarch` da 10.1 e o pacote do tema, se separado) nas duas arquiteturas, um `lume pkg` por vez sob a proteção de calor, e, por causa da 11.2 (initramfs e linha do kernel), o build da imagem de cada console; `lume push` para o cartão. Verificação: os `.apk` novos com o `pkgrel` novo no repositório local, a imagem nova de cada console e o `push` terminando com `ok`.
- [ ] 4.2 Janela J1 no GA36 (D8): (a) o Dock com as cores por console contra o protótipo, com capturas pelo `lume-shot`; (b) a linha de volume e brilho sobre um jogo do RetroArch, nas cores do tema; (c) tempo até o primeiro quadro de um jogo; (d) um tema do cartão com um logo colorido; (e) o splash do ligar ao Dock, o R2 no meio do boot e uma falha provocada, com o tempo de boot antes e depois; (f) os slots no menu do jogo e os avisos ao gravar, carregar e trocar de slot, e os itens de estado no menu do Lume; (g) a dica do Fn no meio da barra de baixo, sob o botão Fn; (h) as cores dos demais consoles no tema Lume e o tema "Lume Marcas" com logos coloridos do usuário no cartão (e um sistema sem logo, com a sigla). Verificação: resultado anotado no `docs/BRINGUP-GA36.md`, sem nome de jogo; o que falhar vira tarefa aqui.
- [ ] 4.3 Janela J2 no R36S, com o mesmo cartão: as mesmas provas da 4.2, mais as medições da 9.6 da `lume-launcher` (CPU e memória com o launcher parado, tempo do fim do jogo até a grade, tempo de boot), o nome do sensor de temperatura no painel Sistema (`soc-thermal` esperado) e a mancha clara nas bordas num fundo liso (observar; se aparecer, captura e registro na P-70). Verificação: resultado anotado no `docs/BRINGUP-R36S.md`, sem nome de jogo; P-12, P-70, P-72, P-74, P-84, P-106, P-107 e P-121 movidos para "Concluídas" no `docs/PENDENCIAS.md` com o nome desta change (o que sobrar da P-70 vira P-NN nova).

## Workflow follow-up

- Arquivar a change depois das provas da J1 e da J2.
