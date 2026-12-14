# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor e o vigia
`cache/tmp/tempwatch.py 300 85`), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO.
Outras changes ativas no branch `feature/launcher-adjustments`: `launcher-adjustments`,
`lume-gpu`, `psp-n64-portmaster`, `r36s-baseline`, `r36s-usb-proof`, `glibc-port-isolation`
(completa, aguarda o arquivamento) e `lume-shaders` (estacionada). Nenhum nó TREE.

Executor: tudo pela sessão principal, em sequência, sem subagentes (pedido do usuário,
2026-12-13).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 1.2 | 1.1 | — | PR | — | 2 |
| 2.1 | — | — | PR | — | 2 |
| 2.2 | 2.1 | — | PR | — | 3 |
| 2.3 | — | — | PR | — | 3 |
| 3.1 | 1.2, 2.1, 2.2 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 4 |
| 4.1 | 3.1, 2.3 | GA36 | PR | — | 5 |
| 4.4 | 4.1 | CPU, ARCH:armv7, ARCH:aarch64, GA36 | PR | — | 6 |
| 1.3 | 1.1 | — | PR | — | 7 |
| 2.4 | 1.3 | — | PR | — | 8 |
| 3.2 | 1.3, 2.4 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 9 |
| 4.5 | 3.2 | GA36 | PR | — | 10 |
| 4.6 | 4.5 | GA36 | PR | — | 11 |
| 4.2 | 3.1, 2.3, 4.4, 4.5 | R36S | PR | — | 11 |
| 4.3 | 4.1, 4.2, 4.5 | GA36, R36S, USUARIO | PR | — | 12 |
| 5.1 | 4.3 | — | PR | — | 13 |

Modelos: nenhum nó AG (tudo na sessão principal), nada a aprovar.

```
1.1 (aport prboom) ─> 1.2 (gerador _lume, imagem) ─┐
2.1 (catálogo) ─> 2.2 (temas) ─────────────────────┼─> 3.1 (builds) ─> 4.1 (GA36) ─> 4.4 (opções do core) ─┐
2.3 (Freedoom no conjunto livre) ──────────────────┘                                                      │
1.1 ─> 1.3 (patch de idioma) ─> 2.4 (tradução do motor) ─> 3.2 (builds) ─> 4.5 (GA36, idioma) ──────────────┴─> 4.2 (R36S) ─> 4.3 (J1 usuário) ─> 5.1
```

Caminho crítico: 1.3 → 2.4 → 3.2 → 4.5 → 4.2 → 4.3 → 5.1.

Ondas (1 a 6 feitas):
- 1: 1.1.
- 2: 1.2 e 2.1.
- 3: 2.2 e 2.3.
- 4: 3.1.
- 5: 4.1.
- 6: 4.4.
- 7: 1.3 (idioma, revisão de 2026-12-13 pela P-141).
- 8: 2.4.
- 9: 3.2.
- 10: 4.5.
- 11: 4.2 (troca do cartão para o R36S).
- 12: 4.3.
- 13: 5.1.

Janelas de aparelho:
- GA36 no cabo, sem o usuário: 4.1, 4.4 e 4.5.
- R36S no cabo, sem o usuário: 4.2, com o idioma da 4.5 (o mesmo cartão; o usuário troca de
  console).
- J1 com o usuário: 4.3, alguns minutos de jogo em cada console (som e controle); pode
  juntar-se à janela do R36S da `r36s-usb-proof` e à `psp-n64-portmaster` 4.2/4.3.

## 1. Core: aport e build `_lume`

- [x] 1.1 Aport `aports/libretro-prboom/` (D2, D4): commit mais recente do `master` do `libretro/libretro-prboom` fixado com o sha512 do tarball, `make -f Makefile platform=unix`, `package()` com `prboom_libretro.so` em `/usr/lib/libretro/` e o `prboom.wad` do tarball em `/usr/share/lume/bios-seed/prboom.wad`, `replaces="libretro-prboom-lume"`; comentário de cabeçalho no padrão dos aports locais. Conferir que o `libretro-core-info` do Alpine tem o `prboom_libretro.info`. Verificação: `.venv/bin/python -m pytest tests/unit -k aport` (testes de forma dos aports) sem erro.
- [x] 1.2 (2026-12-13: suíte de unidade 3267 testes passando depois dos builds; o `test_tuning` ganhou o `prboom_lume` entre os cores com prova própria, fora do `baseline.toml` das rodadas noturnas; `load_cores.sh` com os três builds do PrBoom) Gerador e imagem (D3): `libretro-prboom` em `CORES`, `libretro-prboom-lume` em `ADOPTED` e `libretro-prboom` em `UPSTREAM_ALSO_IN_IMAGE` (`src/lume_tool/cores_lume.py`); `lume cores-lume` gera `libretro-prboom-lume` e `libretro-prboom-lto-lume`, com o `prboom.wad` no seed e o `replaces` para o upstream (se o gerador não o produzir, ele ganha isso para aports com seed, com teste); os dois pacotes no `rootfs/packages.txt`; `tests/unit/test_prboom_in_image.py` no molde do `test_stella_in_image.py` (lista comum, catálogo, aports nos arches, `replaces` nos dois sentidos). Verificação: `.venv/bin/python -m pytest tests/unit` inteira passando.

- [x] 1.3 (2026-12-13. Feito como planejado, com cinco diferenças:
  - o espanhol é `es`, o `es_ES` do Lume, com `esm` como base;
  - as chaves dos menus vêm do texto em inglês (D11);
  - as perguntas de sim/não passam a aceitar o botão de confirmar do menu (A) como sim e o de voltar (B) como não, porque sem teclado não havia como responder sim;
  - as posições Latin-1 sem desenho na fonte recebem o desenho da letra de base ou do `?`, para um byte Latin-1 cru nunca chegar a uma posição vazia (lump 0, que derruba o core);
  - a pedido do usuário no mesmo dia, um segundo patch, `0002-lume-gamepad.patch`, com o layout de dois analógicos do Lume (R1 atira, R2 usa, L1 corre, L2 próxima arma, sem carregar/salvar rápido nos gatilhos), e a linha `input_libretro_device_p1=773` (Gamepad Modern) para os três builds no `retroarch-core.keys`, que vale só nas partidas do Doom. O modo analógico-como-direcional continua sendo escolha do usuário (game-experience-tuning D4).

  Correção depois do teste do usuário (2026-12-13: "nenhum dos botões deu certo"). O jogo seguia no Classic por dois motivos:
  - O RetroArch só toma o tipo de controle de um core do arquivo de remap e, sem ele, põe a porta no controle comum. A linha `input_libretro_device_p1=773` do `retroarch-core.keys` não fazia efeito e saiu.
  - O `I_Init` do core voltava a porta para o Classic durante o carregamento. O patch `0002` passou a só pôr o Classic quando nenhum tipo foi escolhido.

  O que entrou no lugar:
  - um remap de fábrica `factory/retroarch/config/remaps/PrBoom/PrBoom.rmp` com o tipo 773;
  - o frontend do RetroArch copia esse remap quando o cartão não tem um, sem nunca trocar o do usuário (testes em `test_retroarch_cfg.py`).

  Prova no GA36 (boot 365, com o Doom II):
  - o X trocou para a arma anterior, sem atirar;
  - o L2 trocou para a próxima arma;
  - o R1 atirou três vezes (munição de 50 para 47);
  - o `open-close-doom` passou 10 de 10 conferindo o remap carregado.

  A linha `Lume: pad 1 device` do `I_Init` saía antes de o remap valer e mostrava "classic". Ela foi para o `retro_set_controller_port_device`, e o `open-close-doom` confere `Lume: pad 1 device 773`.

  **Velocidade dos analógicos** (o usuário no mesmo dia: "a movimentação é devagar"):
  - `0003-lume-autorun.patch` liga o "correr sempre" de fábrica. O `prboom.cfg` dos jogos guarda a linha comentada, então o padrão novo vale sem tocar nos arquivos do usuário. Segurar L1 anda devagar.
  - O analógico esquerdo dá a velocidade cheia com 3/4 da inclinação, porque os analógicos pequenos não chegam ao fim do curso.
  - O direito gira 1,5 vez mais rápido (192 em vez de 128).
  - O motor não passa da velocidade de correr sem mudar a física do jogo, o que ficou de fora.
  - Builds GA36 `20261213-231606` e R36S `20261213-231946` no cartão, GA36 boot 366, `open-close-doom` 10 de 10. A sensação de velocidade fica para o usuário.

  Verificação: o core com os patches compila sem erro no `lume-builder` do x86_64; `tests/prboom/run_language_test.sh` passou 25 de 25, cobrindo as ordens de resolução, a seção de outro idioma descartada, um WAD sem seção igual ao de antes, o WAD vencendo o arquivo do Lume, o arquivo não lido em inglês, o UTF-8 com e sem desenho na fonte, e o arquivo real do repositório lido pelo scanner do motor; `lume cores-lume` só mudou os aports do PrBoom.) Patch de idioma no motor (D9, D10, D11, D12): `aports/libretro-prboom/0001-lume-language.patch` no `source=` do aport, com o sha512 no APKBUILD e o `pkgrel` subido; o `lume cores-lume` leva o patch aos `_lume`. O patch, em funções novas para tocar pouco no upstream:
  - lê o `LANG` uma vez ao carregar o jogo (`pt*` vira `ptb`, `es*` vira `esm`, o resto `enu`) e escreve o idioma escolhido no log do core;
  - torna o `Z_ParseLanguageLump` ciente das seções, resolvendo cada chave pela ordem idioma, idioma de base, `default`, `enu`;
  - lê `/usr/share/lume/prboom/language.txt` antes dos `LANGUAGE` dos WADs;
  - passa as legendas dos menus de opções de `m_menu.c` por chaves `LUME_M_*`, com o inglês original como padrão;
  - decodifica UTF-8 do `LANGUAGE`, estende a fonte até `0xFF` (`STCFN161` a `STCFN255` quando o WAD tiver), usa maiúsculas do Latin-1 e cai na letra de base quando falta o desenho.

  Verificação: `lume cores-lume` sem diferença além do patch nos `_lume`; o patch aplica limpo no commit fixado (build de pacote do x86_64 no `lume-builder`); e um teste do parser de seções compilado no PC, a partir do `u_zmapinfo.c` com o patch: as quatro ordens de resolução, um WAD só com `[enu]` e um sem seção iguais ao comportamento de hoje em inglês.

## 2. Catálogo, temas e conteúdo livre

- [x] 2.1 Sistema `doom` no `systems.json` (D5): `name` "Doom", `abbr` `DOOM`, `extensions` `["wad"]`, `screen_aspect` `4:3`, `core` `prboom_lume`, `alt_cores` `["prboom"]`, `bios` vazia, e os dois cores em `cores`; `tests/unit/test_catalog.py` (lista de sistemas e o bloco do Doom), `src/lume_tool/testdata.py` (sistema sem ROM gerada), testes do `lume-core` (`cargo test --manifest-path lume/Cargo.toml`) se a lista de sistemas for conferida lá; o `LEIA-ME.txt` gerado diz a pasta, a extensão e que o `prboom.wad` vem de fábrica; `docs/CATALOG.md` ganha o parágrafo do Doom. Verificação: `pytest tests/unit`, `cargo test` e `tests/test_playlists.sh` (ou o teste de shell das listas) passando.
- [x] 2.2 (2026-12-13: só os temas com cor por sistema, `lume` e `lume-marcas`, têm a tabela; o Material e o modelo pintam todo sistema com os tokens gerais, como o teste `test_every_catalog_system_is_covered_by_every_theme` exige. no início, o âmbar `caution` #ffb74d, sem marca. Revisto no mesmo dia (D6), a pedido do usuário: Lume com o vermelho do logo #e4000f e símbolo branco, 4,88:1; Lume Marcas com o vermelho como símbolo, 3,19:1, e #b5000c no foco, 3,10:1. Logo do tema Crystal do usuário só no cartão, como uma máscara branca sem o contorno preto e um logo colorido, os dois em 640x256 como os outros. Captura no GA36 boot 357 nos quatro temas, apagada depois de vista) Cor do sistema nos temas (D6): `[systems.doom]` com a paleta do Lume em `lume`, `lume-marcas`, `material-dark`, `material-light` e `theme-template`, com o comentário da fonte; sem logo. Verificação: testes de tema do `lume-ui` (`cargo test`) e o teste que confere que todo sistema do catálogo tem cor em todo tema, se existir.
- [x] 2.3 (2026-12-13: Freedoom 0.13.0, a última estável (2024-01-29); `freedoom-0.13.0.zip` com sha256 `3f9b264f3e3ce503b4fb7f6bdcb1f419d93c7b546f4df3e874dd878db9688f59`, igual ao do `freedoom-0.13.0-CHECKSUM` assinado da página de lançamento; `freedoom1.wad` `7323bcc168c5a45ff10749b339960e98314740a734c30d4b9f3337001f9e703d`, `freedoom2.wad` `a8772e088847032510d97ba2312406a6998f21cbab44d4ff10696faa9c0ecd4b`, com o `COPYING.txt` e um `gamelist.xml` sem capa; fora do git pelo `/var/`. O `var/roms_default` guarda os sistemas na raiz e o `lume dev roms push` pede `roms/<sistema>/`: o envio foi por uma cópia com links físicos em `cache/tmp/doom-set/roms/doom`; 3 arquivos copiados e conferidos, +2 entradas no gamelist do cartão) Freedoom no conjunto livre (D7): Freedoom Phase 1 e Phase 2 da última versão estável, conferidos pelo sha256 da página de lançamento, em `var/roms_default/doom/` com o `COPYING` e um `gamelist.xml` no padrão das outras pastas; nada no git. Verificação: sha256 anotado aqui e `lume dev roms` (ou a cópia do `release --roms`) leva a pasta ao cartão.

- [x] 2.4 (2026-12-13:
  - **Cobertura:** 298 textos do motor e 129 legendas e valores de menu, cada um em `[ptb]` e `[es]`. Ficam em inglês de propósito:
    - os dois textos que só aparecem no log de inicialização;
    - a dica de trapaça `STSTR_BEHOLD`, porque as letras são as teclas da trapaça;
    - os valores de menu que são números, taxas, proporções, siglas e nomes técnicos.
  - **Largura:** as legendas de menu, alinhadas à direita, têm até o inglês mais 6 caracteres ou mais 25%, com piso de 18. As mensagens, nomes de fase e nomes de monstros, que ocupam uma linha inteira, têm até 38. Textos de várias linhas têm até 40 por linha. Mensagens de porta e chave foram encurtadas ("A porta pede a chave azul").
  - **Perguntas:** dizem "A: sim   B: não" e "A: sí   B: no", conforme a 1.3.
  - **Teste:** `tests/unit/test_prboom_language.py` com 11 testes passando; a suíte de unidade inteira passou depois de pôr o `PrBoom.opt` da 4.4 na lista do `test_lume_core` e as opções do PrBoom e o tipo de controle nas exceções do `test_tuning_winners` (padrões de core novo e escolha do usuário).) Tradução dos textos do motor (D11): `aports/libretro-prboom/language.txt` no formato do `LANGUAGE` (`[enu default]`, `[ptb]`, `[esm]`), instalado pelos dois pacotes em `/usr/share/lume/prboom/language.txt` com `replaces` nos dois sentidos. Cobre todas as chaves de `deh_strlookup` que aparecem na tela (mensagens, HUD, trapaças, nomes das fases no mapa, textos da história, perguntas) e as `LUME_M_*` da 1.3, escritas por nós em `pt-BR` e `es`, com acentos em UTF-8. Teste `tests/unit/test_prboom_language.py`, que lê o `d_deh.c` e o patch do commit fixado:
  - toda chave mostrada tem `[ptb]` e `[esm]`, e nenhuma chave sobra;
  - os marcadores de formato (`%s`, `%d`, `\n`) são iguais aos do inglês;
  - todo caractere é ASCII ou está na tabela Latin-1 da D12;
  - nenhuma linha passa da largura que o inglês já ocupa na mesma tela por mais que uma margem, conferida por contagem de caracteres.

  Verificação: o teste passando e a suíte de unidade inteira.

## 3. Builds

- [x] 3.1 (2026-12-13: GA36 build 20261213-183605, 8 min 45 s, pico 72,6 °C; R36S build 20261213-184457, 9 min, pico 73,9 °C; NEON confirmado no `_lume` e no LTO do armv7; pacotes armv7 2,5 MB upstream, 3,0 MB `_lume`, 2,8 MB LTO; aarch64 3,6/3,6/3,2 MB; slot `runtime` GA36 283,6 → 285,9 MiB, R36S 285,4 → 287,9 MiB) Builds de fragmento dos dois consoles com `libretro-prboom`, `libretro-prboom-lume`, `libretro-prboom-lto-lume` e `lume-games` (e `lume-launcher-data` pelos temas), um por vez com o vigia de temperatura. Verificação: `lume build --console ga36 ...` e `--console r36s ...` sem erro; no armv7 o `package()` gerado confirma NEON no `_lume`; tamanho do slot de jogos anotado antes e depois.

- [x] 3.2 (2026-12-13. Os dois patches aplicaram nos três pacotes dos dois arches.
  - **Primeira rodada:** GA36 `20261213-213238` (4 min 44 s, pico 70,6 °C), slot `runtime` 286,0 MiB.
  - **Segunda rodada**, com os avisos dos menus traduzidos: GA36 `20261213-215816` (3 min 24 s, 68,5 °C) e R36S `20261213-220145` (3 min 40 s, 68,5 °C, `runtime` 287,9 MiB). As duas foram ao cartão num só push pelo GA36 (boot 362).
  - **Terceira rodada:** só os valores encurtados da tradução.) Builds de fragmento dos dois consoles com os três pacotes do PrBoom (patch da 1.3 e tradução da 2.4), um por vez com o vigia de temperatura. Verificação: `lume build --console ga36 ...` e `--console r36s ...` sem erro; `language.txt` presente nos pacotes; o tamanho do slot anotado.

## 4. Provas no aparelho

- [x] 4.1 (GA36, 2026-12-13, build 20261213-183605, boot 355, frontend em 19,8 s: `open-close-doom.toml` 9/9.
  - `bios/prboom.wad` igual ao de fábrica do seed (sha256 `b4dd3642…1d1d`); o cartão já tinha esse arquivo, de 2025-05-10, e o boot o manteve com a mesma data: o `persist` não sobrescreve o do usuário.
  - O primeiro WAD abre no `prboom_lume` pelo launcher e roda a 59,8–60,4 fps contra 60,00 nominal, CPU a 912–1008 MHz, um núcleo a 63–79%, 46–47 °C, nenhum evento `slow`.
  - Fn+Start fecha com `game OK doom retroarch prboom_lume exit=0 end=quit-combo`.
  - O push regravou também dois DTBs de outros consoles que estavam diferentes no cartão, conferidos pelo sha256 no console.) GA36 no cabo (sem o usuário): `lume push`, Freedoom no cartão, roteiro novo `tests/device/scripts/open-close-doom.toml`: `bios/prboom.wad` criado pelo `persist` depois do boot, o primeiro WAD abre no `prboom_lume` pelo launcher, o FPS entra nas métricas e fica no nominal do core (velocidade cheia), Fn+Start fecha com `game OK doom retroarch prboom_lume exit=0`. Um `bios/prboom.wad` marcado antes do boot continua igual depois. Verificação: o roteiro passando e as métricas anotadas aqui, sem nome de jogo.
- [x] 4.4 (2026-12-13, pedido do usuário: "os melhores gráficos e as melhores otimizações e desempenho") Opções de fábrica do PrBoom, `factory/retroarch/config/PrBoom/PrBoom.opt` mais três linhas no `new-defaults`, para valerem uma vez nos cartões que já tinham o `.opt` salvo: resolução interna `640x400` (o dobro da clássica, a largura inteira do painel 640x480), `render_threads` `Auto` (até 4 threads), `mmap_wads` ligado e cor de `16bits`. Medido no GA36 com a demo da tela-título por 40 s: com cor de 24 bits, 56,9 a 60,4 FPS e a CPU presa em 1200 MHz, o máximo do A33, sem folga; com 16 bits, 59,5 a 60,4 FPS a 1008-1104 MHz. Os 24 bits ficam no menu do core. Builds 203714 (GA36) e o do R36S no cartão; GA36 boot 359: o `.opt` antigo do cartão recebeu os quatro valores pelo `new-defaults`, o `factory-applied` registrou os quatro, e a prova deu 59,8 a 60,4 FPS a 912-1104 MHz, 48 a 51 °C, sem evento de lentidão. Este PrBoom abre também IWADs de outros jogos do mesmo motor, além dos do Doom (IWAD reconhecido, demo do jogo na tela). Verificação: `pytest tests/unit/test_retroarch_cfg.py` e o `open-close-doom` passando.
- [x] 4.5 (2026-12-13, GA36 boot 362, build `20261213-220145`.
  - **Roteiro:** `doom-language.toml` passou 24 de 24 nos três idiomas.
    - O RetroArch roda com `LANG=pt_BR.UTF-8`, `es_ES.UTF-8` e `en_US.UTF-8`.
    - O core escreve `Lume: language ptb`, `es` e `enu`; em inglês o arquivo de tradução não é lido.
    - Cada jogo fecha com `exit=0`, e o idioma do cartão volta no fim.
    - Ajustes no roteiro: espera de até 15 s pela linha do log e 20 s de jogo antes de fechar, por causa da 4.6.
  - **Capturas, vistas e apagadas:**
    - Durante o jogo a mensagem saiu em português ("PEGOU UM BONUS DE ARMADURA"), com a letra de base no lugar do acento, que a fonte do WAD não tem.
    - Os títulos do menu principal e do Options continuam em inglês, porque são imagens do WAD.
    - A tela General do PrBoom saiu inteira em português e em espanhol: o aviso de cima ("APERTE A PARA MUDAR" / "PULSA A PARA CAMBIAR"), as legendas e os valores.
    - Só o valor "DESACTIVADO" foi cortado na beira da tela. Virou "NO", e o teste ganhou a regra da coluna de valores (até o tamanho do inglês ou 9 caracteres), que encurtou mais três valores.
  - **O WAD de teste só com `LANGUAGE` ficou no teste em C** (WAD vencendo o arquivo do Lume), não no aparelho.) GA36 no cabo (sem o usuário), idioma: `lume push` do build da 3.2 e um roteiro `tests/device/scripts/doom-language.toml`. Para cada idioma (`pt`, `es`, `en`), o roteiro:
  - troca o idioma no `settings.toml` do cartão e devolve o original no fim;
  - abre o primeiro WAD livre;
  - confere o `LANG` no `/proc/<pid>/environ` do RetroArch e o idioma escolhido no log do core;
  - abre a pergunta de sair do menu do jogo e o menu de opções, e captura a tela.

  As capturas são vistas e apagadas, sem nome de jogo. Em `en` os textos são os de antes; em `pt` e `es` estão traduzidos, sem corte na tela, com a letra de base onde a fonte do WAD não tem acento. Um WAD de teste nosso, só com um `LANGUAGE` `[enu]`/`[ptb]` de uma chave, carregado junto, mostra o texto do WAD por cima da tradução do core. Verificação: o roteiro passando e o resultado anotado aqui.
- [x] 4.6 (2026-12-14, causa achada no GA36, boot 370, build `20261214-091530`: no `doom-quick-close` a segunda abertura de 5 s falhou de novo com `exit=sig9 end=killed secs=9`. O log do frontend mostra a ordem. Nos fechamentos bons, o `quit-combo` vem depois de `loading: first frame`. No ruim, o pedido veio **antes** do primeiro quadro, que só chegou aos 5,7 s. O `QUIT` por UDP se perdeu no carregamento do core, e o `lume-run` matou o jogo 3 s depois. Não é do motor: qualquer jogo fechado no carregamento passa por isso. Correção no `lume-run`: a tela de saída aparece na hora, o `QUIT` só vai no primeiro quadro (no máximo 20 s, `QUIT_LOADING_WAIT`) e os 3 s do tempo de saída contam a partir dele. O teste `an_end_asked_while_loading_waits_for_the_first_frame` passa, e os 113 do `lume-run` também. **Prova no GA36, build `20261214-092832`, boot 371:** `doom-quick-close` passou 30 de 30, todos com `exit=0`. Em 2 fechamentos o pedido chegou ainda no carregamento (`still loading, the end is asked at its first frame` no log) e terminou limpo. Os 20 e 40 s já fechavam limpos antes) Fechar o Doom logo depois de abrir (achado na 4.5, GA36 boot 361, 2026-12-13): com Fn+Start uns 7 s depois de o jogo abrir, o RetroArch não saiu sozinho e o `lume-run` o encerrou com `sig9` (`game FAIL doom retroarch prboom_lume exit=sig9 end=killed secs=10`); com 20 s ou 40 s de jogo ele fecha com `exit=0`. Investigar se já acontecia antes dos patches (o build `20261213-203714`, sem os patches, está no histórico), onde o core para na saída durante o carregamento (o log do frontend e o `trace`), e corrigir no patch se for do motor. Verificação: abrir e fechar com 5 s, 10 s e 40 s de jogo, três vezes cada, todas com `exit=0`.
- [x] 4.2 (2026-12-13, R36S build `20261213-231946`.
  - `open-close-doom` passou 10 de 10, com o remap de dois analógicos e `Lume: pad 1 device 773`; 58,4 a 59,2 FPS, CPU de 600 a 1296 MHz, 48 a 53 °C.
  - `doom-language` passou 24 de 24, com 297 textos aplicados em `pt`; a captura mostrou "PEGOU A ARMADURA." durante a demo.
  - `doom-quick-close` passou 30 de 30: fechar com 5 s e com 10 s de jogo, três vezes cada, todas com `exit=0`. A falha da 4.6 é só do GA36: lá, o fechamento com 9 s ainda terminou em `sig9`, mesmo no build `20261213-231606`.) R36S no cabo (sem o usuário): o mesmo da 4.1 no R36S, já com as opções da 4.4, mais o roteiro de idioma da 4.5. Verificação: os roteiros passando e as métricas anotadas aqui.
- [x] 4.3 (GA36 **completo**: em 2026-12-13 o usuário aprovou os dois analógicos e a velocidade no build `20261213-231606`; em 2026-12-14, no build `20261214-094057`, "doom testado e todos os itens conferidos, estão ok", com som, save state e os textos em português e espanhol. **R36S aprovado pelo usuário em 2026-12-14, build `20261214-121406`, boot 380: "os 3 pontos do R36S estão OK"**, com o `prboom_lto_lume` e o filtro bilinear) J1 com o usuário: alguns minutos de jogo em cada console, com som, controles (andar, atirar, trocar de arma, abrir portas, menu do jogo) e save state pelo menu do Lume, e a leitura dos textos em português e em espanhol. Verificação: impressões do usuário anotadas aqui; problema encontrado vira tarefa desta change, e um texto que soe mal vira correção na tradução da 2.4.

- [x] 4.7 Filtro na imagem do Doom (pedido do usuário, 2026-12-14: "esconder um pouco os quadradinhos").
  - Medido no GA36, boot 373, 60 s de demonstração cada.
    - Sem filtro: 60,2 FPS, CPU com média de 1061 MHz, núcleo mais ocupado a 42%.
    - Filtro linear do motor em paredes e pisos (`filter_wall`/`filter_floor` 2 no `prboom.cfg`): 58,0 FPS de média, 53,2 no pior momento, CPU presa em 1200 MHz, núcleo a 74%. O som piorou (o usuário ouviu). **Recusado no GA36**; os arquivos do cartão voltaram ao original.
  - Escolha do usuário: o filtro bilinear da GPU do RetroArch só no Doom (`video_smooth=true` para `prboom`, `prboom_lume` e `prboom_lto_lume` no `retroarch-core.keys`). Custo zero de CPU; suaviza a imagem final, menos que o filtro do motor.
  - Mandado ao GA36 a quente (`lume-retroarch-cfg` r26, até o reboot).
  - FXAA e outros shaders ficam para a sessão dos shaders (P-89: no GA36 o `lima` não aguentou nem o shader do GBA).

  Verificação: o usuário olha o Doom com o bilinear e aprova ou recusa. **Aprovado em 2026-12-14** no GA36, build `20261214-104930`: "está ótimo o doom".
- [x] 4.8 Um core só na imagem (pedido do usuário, 2026-12-14: "eu quero apenas 1 core no console, o melhor dos 3"; "se no GA36 funcionar, no R36S também vai com folga").
  - A/B no GA36: `tests/device/tuning/doom-cores.toml`, com o `prboom_lume` (padrão) contra o `prboom` e o `prboom_lto_lume`. O LTO não está na imagem: o `.so` r6 foi copiado para a camada em RAM do GA36, com o sha256 conferido. São 4 jogos, A, B, A, 30 s de aquecimento e 60 s de medida.
  - **Resultado (GA36, boot 373, 27 min, `docs/tuning/ga36.md`).** Os três rodam na velocidade cheia nos 4 jogos (99,7 a 100,4%), então decide o clock médio:
    - jogo #1: `prboom_lume` 1042/1042 MHz, `prboom` 1020, **LTO 948**;
    - jogo #2: 1143/1126, 1146, **LTO 1121**;
    - jogo #3: 1197/1199, 1199, LTO 1197 (CPU no máximo, empate);
    - jogo #4: 1082/1176 (A1 e A2 com ruído alto), 1176, **LTO 1080**.

    O **`prboom_lto_lume` vence** e nunca fica atrás.
  - **Feito:** ele é o único core do Doom. No `rootfs/packages.txt` só fica o `libretro-prboom-lto-lume`. No catálogo, `core` é `prboom_lto_lume` e `alt_cores` fica vazio. No `cores_lume`, o LTO entra no `ADOPTED` e o `libretro-prboom` sai do `UPSTREAM_ALSO_IN_IMAGE`. O gerador dá a um LTO adotado todas as arquiteturas do upstream, como ao PGO, porque a `vm` também precisa do core. Os roteiros do aparelho e os testes passam a esperar o novo core.
  - **`alsathread` (pedido do usuário), GA36, build `20261214-104930`, 20 min, `doom-alsathread.toml` com o `prboom_lto_lume`: recusado nos 4 jogos.**
    - #1: 1020/1020 MHz contra 1008, com mais CPU ocupada.
    - #2: 4/4 falhas de áudio contra 5, e 1113/1121 MHz contra 1146.
    - #3: 3/2 falhas contra 3, sem ganho.
    - #4: sem ganho acima do ruído.

    O Doom fica com o áudio padrão. As falhas dos jogos #2 e #3 aparecem igual nos dois modos: vêm da CPU perto do teto de 1200 MHz.
  - GA36, build `20261214-104930`, boot 374: o `open-close-doom` passou em todos os passos. O único `.so` do Doom no console é o `prboom_lto_lume`. O remap de dois analógicos carregou (mesmo nome de core `PrBoom`), e não houve evento de lentidão. **R36S, build `20261214-121406`, boot 380: o `open-close-doom` passou nos 10 passos**, com o mesmo remap e sem evento de lentidão. As duas provas estão feitas; falta só a 4.3 no R36S, o teste de jogo do usuário.

  Verificação: o relatório do A/B, o build e a abertura do Doom nos dois consoles com o core que ficou.

## 5. Fechamento

- [x] 5.1 (2026-12-13: P-24 com o Doom no estado; P-124 sem mudança, com o `dsda-doom` como port; P-141 já anota a parte do motor e o WAD do usuário; `docs/CATALOG.md` com o idioma e o controle do Doom; `openspec validate doom-core --strict` passou) `docs/PENDENCIAS.md`:
  - a P-24 anota que o Doom (`prboom`) entrou pela `doom-core`;
  - a P-124 continua com o `dsda-doom` como port;
  - a P-141 anota que a parte do motor do Doom saiu na `doom-core` e que o conteúdo do WAD (imagens, fonte acentuada, `DEHACKED`) fica para o projeto de tradução do WAD do usuário, pelo `LANGUAGE` com `[ptb]`/`[esm]`.

  `docs/CATALOG.md` ganha uma linha sobre o idioma do Doom. Verificação: `openspec validate doom-core --strict`.

## Workflow follow-up

- Arquivar a change depois da 4.3.
