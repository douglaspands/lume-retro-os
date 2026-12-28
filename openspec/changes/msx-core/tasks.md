# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO,
MERGE. Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `lume-link`, `release-pipeline`,
`lume-tennis`, `lume-integration`, `launcher-adjustments` e `battery-tracking`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 2.1 | — | — | AG | sonnet | 1 |
| 2.3 | — | USUARIO | AG | opus | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 2.2 | 2.1 | — | AG | sonnet | 2 |
| 2.4 | 2.1, 2.3 | — | AG | opus | 2 |
| 2.5 | 2.4 | — | PR | — | 5 |
| 2.6 | 1.2 | USUARIO | PR | — | 5 |
| 1.4 | 1.2 | — | AG | opus | 3 |
| 1.3 | 1.4 | — | AG | sonnet | 4 |
| 3.1 | 1.3, 2.2, 2.4 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 5 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 6 |
| 3.3 | 3.2 | GA36, R36S | PR | — | 7 |
| 4.1 | 3.3 | GA36, R36S | PR | — | 8 |
| 4.2 | 4.1 | GA36, R36S, USUARIO | PR | — | 9 |
| 4.3 | 4.2 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S | PR | — | 10 |
| 4.4 | 4.3, 5.6 | — | PR | — | 16 |
| 3.4 | 3.3 | CPU, GA36, R36S, USUARIO | PR | — | 9 |
| 5.1 | 2.6 | USUARIO | AG | opus | 12 |
| 5.2 | 2.6 | — | AG | opus | 12 |
| 5.4 | 5.2 | — | AG | sonnet | 13 |
| 5.3 | 5.1, 5.2 | — | AG | opus | 13 |
| 5.5 | 5.3, 5.4 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, MERGE | PR | — | 14 |
| 5.6 | 5.5 | GA36, R36S, USUARIO | PR | — | 15 |

Modelos dos grupos 1 a 4 aprovados pelo usuário em 2026-12-26. Os do grupo 5
também, em 2026-12-26.

```
1.1 (aport) ─> 1.2 (controle) ─> 1.4 (BIOS, save state) ─> 1.3 (variantes) ─┐
2.1 (catálogo) ─┬─> 2.2 (LEIA-ME, temas) ───────────────────────────────────┼─> 3.1 (build) ─> 3.2 (A/B) ─> 3.3 (opções) ─> 4.1 ─> 4.2 ─> 4.3 ─> 4.4
                └─> 2.4 (aviso de BIOS) ────────────────────────────────────┘
2.3 (tela no protótipo) ─────┘
```

Caminho crítico: 1.1 → 1.2 → 1.4 → 1.3 → 3.1 → 3.2 → 3.3 → 4.1 → 4.2 → 4.3 → 4.4. Do que falta:
5.2 → 5.3 (com a tela da 5.1 aprovada) → 5.5 → 5.6 → 4.4.

Ondas:
- 1: 1.1, 2.1 e 2.3 em paralelo.
- 2: 1.2, 2.2 e 2.4 em paralelo.
- 3 e 4: 1.4 e depois 1.3 (os dois patches mexem no mesmo arquivo, então não vão em paralelo).
- 5 a 10: 3.1, 3.2, 3.3, 4.1, 4.2 e 4.3, um de cada vez.
- 12: 5.1 e 5.2 em paralelo. 13: 5.3 e 5.4 em paralelo. 14 a 16: 5.5, 5.6 e 4.4, um de cada vez.

Janelas de aparelho:
- **Sem o usuário, os dois consoles no cabo:** 3.2, 3.3 e 4.1.
- **Com o usuário:** 4.2 (jogar e avaliar os botões) e 5.6 (os controles por jogo); pode juntar-se às partidas do `lume-link`.

**ColecoVision (D10, usuário, 2026-12-26):** entra nos mesmos nós, com os mesmos modelos. Cada tarefa abaixo
vale também para ele: 1.1 (`config.ini` e `colecodb.xml`), 1.2 (o mapa do D10, com teste de cada botão),
1.4 (`coleco.rom` solta em `bios/`), 2.1 (sistema `colecovision`), 2.2 (LEIA-ME, cor, catálogo), 2.4 (o
aviso, para todo jogo dele), 3.2 e 3.3 (medir também um jogo dele), 4.1 (roteiro, logo e fotos do Dock) e
4.2. Uma tarefa só é marcada com os dois sistemas prontos.

## 1. Core e controle

- [x] 1.1 (2026-12-26, com o ColecoVision; compilado só no PC, a compilação ARM é da 3.1) Aport `aports/libretro-bluemsx/` (D1, D5): commit fixo com o sha512 do tarball; `package()` instala o core e, em `/usr/share/lume/bios-seed/`, só a lista fechada (as três C-BIOS com a licença, as nossas `config.ini` e os `Databases/` do MSX), e falha com qualquer outro arquivo de BIOS. Conferir que o `persist` semeia pastas com espaço e `+` no nome. Verificação: testes de forma dos aports passam; um teste novo recusa um pacote com um arquivo de BIOS a mais; um teste do `persist` semeia a árvore e preserva um arquivo do usuário.
- [x] 1.2 (2026-12-26; teste em C no PC com o core compilado: 811 conferências do MSX e 486 do ColecoVision, 0 falhas; nos consoles, 4.1 e 4.2, que devem apertar Fn+Select nas duas ordens) Patch `0001-lume-gamepad.patch` (D3, D4): opção `bluemsx_lume_pad` com os três perfis, trocável com o jogo aberto, descrição dos botões para o RetroArch e o teclado na tela ao soltar o Select. Verificação: teste em C com o core compilado no PC, no molde de `tests/prboom/`, que confere cada botão nos três perfis, o segundo jogador, o teclado na tela bloqueando os botões e a troca de perfil sem tecla presa.
- [x] 1.4 (2026-12-26; no PC: 1.098 conferências do core compilado, 0 falhas; um `.m3u` aceita disquetes em `.zip`, um por pacote; nos consoles, 4.1) Patch `0002-lume-machine.patch` (D5, D5b): BIOS original antes da C-BIOS, na ordem do D5, com os arquivos soltos em `bios/` ou na pasta do blueMSX; os opcionais não impedem o cartucho; o nome da máquina gravado no save state, que recusa o de outra com mensagem. Conferir se a `cbios_music.rom` serve com a BIOS original e se um `.m3u` aceita disquetes zipados (D2b). Verificação: teste em C no PC com arquivos falsos para cada combinação (tudo, só MSX2, sem disco, sem FM, nada), save state que volta igual e o de outra máquina recusado sem travar.
- [x] 1.3 (2026-12-26; a compilação ARM é da 3.1) Variantes `_lume` e `_lto_lume` pelo `cores_lume.py`, com o semeador e o `replaces` entre os builds, e `rootfs/packages.txt` com o `_lume` até o A/B decidir. Verificação: `.venv/bin/python -m pytest tests/unit` passa, com um teste de imagem no molde do `test_prboom_in_image.py`.

## 2. Catálogo, textos e aviso

- [x] 2.1 (2026-12-26) (código no branch em 2026-12-26; falta o `test_catalog.py` inteiro, que espera o pacote `_lume` da 1.3) Sistema `msx` no `systems.json` (D2) e o campo opcional `extensions` nos itens de `bios` (D6), com leitura e testes no Python e no `lume-core`. Verificação: `test_catalog.py` e `cargo test` do `lume-core` passam, e os outros sistemas são lidos igual a antes.
- [x] 2.2 (2026-12-26; MSX `#da0b17`, ColecoVision no âmbar do Lume, contraste de 3,01:1 ou mais) `LEIA-ME.txt` (pasta, extensões, a BIOS original e a reserva, os arquivos de cada geração e que vão em `bios/`), `docs/CATALOG.md` com o mapa dos botões e nota na P-24. **Tema do Lume (D9, pedido do usuário em 2026-12-26):** `[systems.msx]` nos temas `lume` e `lume-marcas`, com a fonte e o contraste anotados; o mesmo no protótipo (`src/data.js`, `temas/lume.js`, `temas/lume-marcas.js`) e nas tabelas de `docs/lume-launcher/design-das-telas.md`. Verificação: testes do `leiame` e `test_lume_theme_system_colors.py` passam, contraste de pelo menos 3:1 no normal e no foco. O logo no cartão e a foto do Dock ficam na 4.1.
- [x] 2.3 (**aprovada pelo usuário em 2026-12-26**; telas `msx-bios`, `msx-bios-fita` e `msx-bios-um`, medidas nos quatro temas e nos três idiomas) Tela "Faltam arquivos do MSX" no protótipo, em pt, en e es, com a lista, a pasta e o OK. Verificação: medida a 640x480 com a régua, e o **usuário aprova a tela**.
- [x] 2.4 (2026-12-26; régua a 1,1 px do protótipo, testes do `lume-ui` passam; no console, 4.1. Limite: disquete ou fita de MSX dentro de um `.7z` abre sem o aviso) Aviso no `lume-ui` (D6): confere as BIOS pela extensão antes de abrir, inclusive a de dentro do `.zip`, e fecha de volta no mesmo jogo. Verificação: testes do `lume-ui` com e sem BIOS, para cartucho, disquete, fita e `.zip`; teste de régua contra o protótipo.
- [ ] 2.5 Separar o MSX2 num sistema próprio, `msx2` (D2, pedido do usuário em 2026-12-26): catálogo, cores nos temas e no protótipo, `LEIA-ME.txt`, aviso de BIOS, documentação e roteiros de teste. Verificação: testes do catálogo, do `leiame`, das cores, da `lume-core` e da `lume-ui` passam, e os dois sistemas aparecem no Dock dos dois consoles, cada um com a sua lista.
- [ ] 2.6 Teclas de função no controle (D3, pedido do usuário em 2026-12-26): `0010-lume-function-keys.patch`, com F2 a F5 em L1, R1, L2 e R2, o 1 no L3 e o Enter no R3. Verificação: `tests/bluemsx/run_pad_test.sh` sem falhas, com cada botão lido pela máquina emulada, e o usuário confere os botões num jogo que use as teclas de função. **Em parte** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles"): os botões aprovados com os cores.

## 3. Build e otimização

- [x] 3.1 (2026-12-26; builds `20261226-020514` e `20261226-020913`; o core abre nos dois consoles pelo launcher, o que cobre o `load_cores.sh`; na semente de BIOS só a C-BIOS) Merge e build dos dois consoles com os três builds do core disponíveis para o A/B. Verificação: build sem erro, os testes passam, o core abre no `load_cores.sh` nas duas arquiteturas e a imagem não tem BIOS além da C-BIOS.
- [x] 3.2 (2026-12-26; os três builds em velocidade cheia nos dois consoles, sem falha de som; venceu o LTO, o de menor clock no GA36: 636 MHz contra 654 e 659; o PGO não foi preciso) A/B dos três builds no GA36 e no R36S (D7, passo 1), nos dois sistemas: CPU, clock, quadros e falhas de som, sem nomes de jogos. Verificação: tabela em `docs/tuning/` com o vencedor; se nenhum der velocidade cheia, medir o PGO antes de seguir.
- [x] 3.3 (2026-12-26; as escolhas viraram o padrão do core no `0004-lume-picture.patch`, então não há `blueMSX.opt` de fábrica: imagem em 4:3 sem a moldura, conferida por captura nos dois consoles; limite de sprites ligado; som do disquete fica no padrão do core; os bancos de dados dos outros sistemas já não vão na imagem, sem o que medir) Opções de fábrica (D7, passos 2 e 3): bordas, som do disquete e limite de sprites, com captura de tela de cada opção, e o tempo de abertura com e sem os bancos de dados dos outros sistemas. Verificação: valores em `factory/retroarch/config/blueMSX/blueMSX.opt`, `test_retroarch_cfg.py` passa e as medições estão registradas.
- [ ] 3.4 TV de tubo (pedido do usuário em 2026-12-26): opção `bluemsx_tv_persistence` do core, ligada de fábrica (`0008-lume-tv-persistence.patch`), que mistura cada quadro com o anterior, meio a meio. É o que os jogos aproveitavam no fósforo do tubo: sprites que se revezam (o chip mostra no máximo 4 por linha), sombras e escudos desenhados quadro sim, quadro não, e duas cores alternadas no mesmo ponto. Vale para MSX e ColecoVision e só muda a imagem mostrada. Juntar os pontos vizinhos na horizontal, como um cabo de vídeo ruim, é outro efeito e fica fora até o usuário pedir. Verificação: teste no PC com cartucho gerado, pixel a pixel (feito em 2026-12-26, com os testes antigos do core); velocidade cheia nos dois consoles; o usuário confere a imagem. **Em parte** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles"): a imagem aprovada; falta a medição.

## 4. Provas nos consoles

- [ ] 4.1 Prova automática nos dois consoles por um roteiro em `tests/device/`: abrir e fechar, jogos zipados (cartucho com um texto junto, disquete que grava e fita; D2b), os botões nos três perfis, o teclado na tela, as combinações do Fn, save state pelos atalhos, pelo menu do Fn e pelo launcher (com o tempo de salvar), a BIOS original e a reserva, gravação que volta depois de fechar pelo menu e o aviso de BIOS faltando. Pôr o logo do MSX no cartão dos dois consoles, como os dos outros sistemas (D9). Verificação: o roteiro termina sem falha no GA36 e no R36S, e fotos do Dock nos quatro temas mostram o MSX legível, no normal e no foco, do tamanho dos vizinhos. *(Em parte, 2026-12-28: roteiro sem falha no GA36 e no R36S; faltam o logo no cartão e as fotos do Dock nos quatro temas.)*
- [x] 4.2 Prova do controle com o usuário (D3, D8): os jogos começam, jogam e pausam sem teclado na tela nem troca de opção. Verificação: a grande maioria, nos dois consoles; abaixo disso, ajustar o mapa e repetir; um jogo que peça outras teclas vai para a tabela da 5.4. **Aprovada** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles").
- [x] 4.3 (2026-12-26; builds `20261226-033157` no R36S e `20261226-033500` no GA36, só com o `bluemsx_lto_lume`; 5 minutos em velocidade cheia em cada um, a 59 °C e 50 °C, e o roteiro da 4.1 sem falha; se a 4.2 mudar o mapa, repetir) Build final com o mapa ajustado e só o build vencedor na imagem, instalado nos dois consoles. Verificação: 5 minutos de um jogo pesado em velocidade cheia em cada console, sem falha de som, e a 4.1 repetida sem falha.
- [ ] 4.4 (por último, depois da 5.6) Registro: `docs/CATALOG.md`, `docs/tuning/` e a P-24 com o resultado final, só com contagens. Verificação: `openspec validate msx-core` sem erro e nenhum nome de jogo nos arquivos da change.

## 5. Controles por jogo (D11, pedido do usuário em 2026-12-26)

- [x] 5.1 (2026-12-26, **tela aprovada pelo usuário**; medida em 192 telas, quatro temas e três idiomas) Protótipo da tela "Controles": a linha no menu do Fn, a lista dos botões, a escolha da tecla no MSX e no ColecoVision e a confirmação de "Voltar ao padrão", em pt, en e es, nos quatro temas. Verificação: medida a 640x480 com a régua, todas as teclas alcançáveis pelo direcional, e o **usuário aprova a tela**.
- [x] 5.2 (2026-12-26, provado no PC; a prova nos consoles é a 5.5) Patch do core `0011-lume-key-map.patch`: as três camadas botão a botão, a leitura do arquivo do jogo e da tabela da imagem pelo conteúdo, a releitura com o jogo aberto sem tecla presa, os nomes dos botões e a tradução antes do envio na partida, com a versão do protocolo aumentada. Verificação: `tests/bluemsx/run_pad_test.sh` cobre cada botão com um mapa trocado, a troca com um botão apertado, um arquivo ilegível e o conteúdo num `.zip`; o teste da partida roda 10.000 quadros com mapas diferentes e o mesmo hash; sem arquivo nem tabela, os testes de hoje passam iguais.
- [x] 5.3 (2026-12-26, provado no PC; a prova nos consoles é a 5.5) A tela no `lume-run` e no `lume-menu`: o campo no catálogo que liga a linha (só `msx`, `msx2` e `colecovision`), a gravação segura do arquivo do jogo, "Voltar ao padrão" e os textos. Verificação: testes do `lume-core`, do `lume-run` e do `lume-menu` passam, com a régua contra o protótipo; um sistema sem o campo não mostra a linha; cortar a energia durante a gravação deixa o arquivo antigo ou o novo, nunca um pela metade.
- [x] 5.4 (2026-12-26, 72 jogos; a prova nos consoles é a 5.5) Tabela de mapas prontos na imagem, com a fonte de cada entrada, e um teste que recusa código repetido, tecla desconhecida e entrada sem fonte. Verificação: o teste passa, os códigos existem na base pública do blueMSX e a tabela cobre jogos dos três sistemas.
- [x] 5.5 (2026-12-27: o roteiro da tela Controles passou 33 de 33 em cada console; numa partida de MSX de 2 minutos, com três botões diferentes em cada console e apertados nos dois, nenhuma divergência, 14 de 14) Build dos dois consoles e prova automática: trocar um botão pela tela, conferir o efeito, fechar e abrir de novo, "Voltar ao padrão", um segundo jogo que não muda e uma partida entre os consoles com mapas diferentes. Verificação: o roteiro termina sem falha nos dois consoles, com a velocidade de antes.
- [ ] 5.7 Teclado e mouse de verdade nos sistemas que são computadores (pedido do usuário em 2026-12-27: "os cores de pc (msx por exemplo), se eu plugar um teclado e/ou mouse, eu preciso que seja compativel"). **Hoje (lido na fonte, falta provar no console):** as teclas de um teclado USB ou Bluetooth chegam ao core, mas o RetroArch também as lê como botões do controle e como atalhos; o mouse não chega ao jogo (`Src/Libretro/Mouse.c` do upstream é vazio, embora o blueMSX emule o mouse do MSX). **Fazer:** com um teclado ligado, cada tecla vale só como tecla do computador, sem perder o controle, o Fn e o menu; ligar o mouse real ao mouse do MSX, sem tirar o controle de quem não usa mouse; ligar e desligar o aparelho com o jogo aberto; decidir o que acontece numa partida entre consoles. Vale também para o Doom e para todo sistema de computador que entrar depois. Verificação: teste em C no PC com o core compilado (cada tecla e o mouse lidos pela máquina emulada); nos dois consoles, um roteiro com teclado e mouse virtuais, sem atalho nem botão disparado por engano; o usuário confere com um teclado e um mouse de verdade (no GA36, com hub alimentado, P-54).
- [x] 5.6 Prova com o usuário: um jogo da tabela, um jogo ajustado por ele e um do ColecoVision. Verificação: o usuário aprova a tela e os botões nos dois consoles. **Aprovada** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles").
