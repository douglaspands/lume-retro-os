# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `saturn-emulator`, `emulator-code-tuning`,
`launcher-adjustments`, `gpu-driver-tuning`, `msx-core`, `wonderswan-core`, `neogeo-pocket-core`,
`game-integrity-effects`, `tamagotchi-core`, `picture-smoothing`, `battery-tracking`, `usb-link-stability`,
`release-pipeline`, `lume-link`, `lume-integration` e `lume-tennis`.

**Duas entregas** (usuário, pela coordenadora, 2026-12-29): a primeira é pequena, para ele testar cedo com um segundo cartão.
- **1ª entrega:** o cartão monta, os jogos aparecem e abrem, save, state e configurações ficam nele, suspender, pôr e tirar
  são seguros. Sem "Formatar cartão 2", sem BIOS no cartão 2, sem MTP e sem o app.
- **2ª entrega:** o resto.
- A 2.9 fica na primeira: sem ela, mudar um botão num jogo do cartão 2 mudaria o jogo igual do cartão 1.

| Nó | Depende de | Recursos | Executor | Modelo | Onda | Entrega |
|---|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 | 1ª |
| 1.2 | — | — | AG | opus | 1 | 2ª |
| 2.1 | — | — | AG | opus | 1 | 1ª |
| 2.2 | 2.1 | — | AG | opus | 2 | 1ª |
| 2.3 | 2.1 | — | AG | opus | 2 | 1ª |
| 2.4 | 2.1 | — | AG | opus | 2 | 1ª |
| 2.5 | 2.2 | — | AG | opus | 3 | 1ª |
| 2.9 | 2.1, 2.4 | — | AG | opus | 3 | 1ª |
| 2.11 | 2.2 | — | AG | opus | 3 | 1ª |
| 2.13 | 2.4 | — | PR | — | 3 | 1ª |
| 2.14 | 2.2 | — | PR | — | 3 | 1ª |
| 2.15 | 2.5 | — | PR | — | 3 | 1ª |
| 2.16 | — | R36S, USUARIO | PR | — | 8 | 1ª |
| 3.1 | 1.1, 2.2, 2.3 | — | AG | opus | 3 | 1ª |
| 3.2 | 1.1, 2.2, 3.1 | — | AG | sonnet | 4 | 1ª |
| 6.6 | 2.2 a 2.5, 2.9, 2.11, 2.13, 2.14, 2.15, 3.1, 3.2 | — | AG | opus | 5 | 1ª |
| 6.7 | 6.6 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR (coordenadora) | — | 6 | 1ª |
| 6.8 | 6.7 | R36S | PR | — | 7 | 1ª |
| 6.2 | 6.8 | GA36, R36S, USUARIO | PR | — | 8 | 1ª |
| 1.3 | 1.1 | USUARIO | PR | — | 5 | 2ª |
| 1.4 | 1.2 | — | AG | opus | 5 | 2ª |
| 2.6 | 2.2 | — | AG | sonnet | 5 | 2ª |
| 2.7 | 2.1, 2.4 | — | AG | opus | 5 | 2ª |
| 2.8 | 2.1 | — | AG | sonnet | 5 | 2ª |
| 2.10 | 2.2, 2.11 | — | AG | opus | 5 | 2ª |
| 2.12 | 2.4, 2.9 | — | AG | opus | 5 | 2ª |
| 4.1 | 1.2, 2.1 | — | AG | opus | 5 | 2ª |
| 5.1 | 2.3 | — | AG | sonnet | 5 | 2ª |
| 3.3 | 1.3, 2.10, 3.2 | — | AG | sonnet | 6 | 2ª |
| 4.2 | 1.4, 4.1 | — | AG | opus | 6 | 2ª |
| 4.3 | 1.3, 3.1, 4.2 | — | AG | opus | 7 | 2ª |
| 6.9 | 2.6 a 2.8, 2.10, 2.12, 3.3, 4.3, 5.1 | — | AG | opus | 8 | 2ª |
| 6.1 | 6.9, 6.2 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR (coordenadora) | — | 9 | 2ª |
| 6.10 | 6.1 | R36S | PR | — | 10 | 2ª |
| 6.3 | 6.10 | GA36, R36S, USUARIO | PR | — | 11 | 2ª |
| 6.4 | 5.1, 6.1 | GA36, R36S | PR | — | 11 | 2ª |
| 6.5 | 6.2, 6.3 | GA36, R36S, USUARIO | PR | — | 12 | 2ª |

Modelos da tabela original aprovados pelo usuário em 2026-12-29. Nós novos (2.10, 2.11, 3.3, 6.6 e 6.9): aprovados
pela coordenadora em 2026-12-29, por delegação do usuário. Onda 2 (2.2, 2.3 e 2.4 ao mesmo tempo) também, com 1 job por agente até
8h e 2 depois. A 6.7 e a 6.8 vêm depois da entrega do GA36 (8h30 de 2026-12-29). A 1.4 e a 2.12 (opus) também foram aprovadas por ela.
Onda 3 aprovada por ela em opus, com no máximo três agentes ao mesmo tempo: a 2.9 primeiro; a 2.5 e a 2.11 depois da 2.2; a 3.1
quando um deles terminar.

```
1ª: 2.1 -+-> 2.2 -+-> 2.5, 2.11 ----------+
         |        +-> 3.1 -> 3.2 ---------+-> 6.6 (revisao) -> 6.7 (build) -> 6.8 (falso) -> 6.2 (usuario)
         +-> 2.3 ---> 3.1                 |
         +-> 2.4 ---> 2.9, 2.13 ----------+
1ª: 2.2 -> 2.14 -> 6.6 ; 2.5 -> 2.15 -> 6.6
2ª: 1.2 -> 4.1 -> 4.2 -> 4.3 --+
    1.3 -> 3.3, 4.3            +-> 6.9 -> 6.1 -> 6.10 -> 6.3, 6.4 -> 6.5
    2.6, 2.7, 2.8, 2.10, 5.1 --+
```

Caminho crítico da 1ª: 2.1 → 2.3 → 3.1 → 3.2 → 6.6 → 6.7 → 6.8 → 6.2. O merge de cada nó no `wt/second-card` é um por vez.

**Portões, nesta ordem, nas duas entregas:** suítes de unidade, de shell e em Rust inteiras; leitura independente da
diferença, sem a conclusão de quem fez; build pela coordenadora; cartão falso no R36S; só então o usuário põe um cartão.

**Regras das provas:**
- O primeiro teste de cada etapa é o console com **um cartão só**: tem de se comportar igual a hoje.
- "Formatar" e "Instalar" no R36S só contra o falso, até o usuário pôr o cartão dele.
- Os saves do cartão 1 do R36S são de outra pessoa: cópia no PC antes do primeiro teste, `tests/device/kept_saves.py` em
  todos, e o mesmo sha256 no fim.

Janelas de aparelho:
- **Sem o usuário, R36S no cabo:** 6.8 e 6.10. A 6.4 também, nos dois consoles.
- **Com o usuário (pôr e tirar cartões):** 6.2, 6.3 e 6.5. Na 1ª entrega basta um cartão exFAT ou FAT32. Na 2ª, dois, sem
  nada que o usuário queira guardar.

## 1. Telas e estudo

- [x] 1.1 Protótipo do cartão 2 em 640x480, nos três idiomas: o sufixo SD1/SD2 na grade e na folha do jogo, os avisos, e o painel Cartão com o espaço, o motivo da recusa e "Remover cartão 2 com segurança" (D6, D11, D15). Verificação: imagens aprovadas (pela coordenadora, por delegação do usuário em 2026-12-29), e `docs/lume-launcher/design-das-telas.md` com as medidas.
- [x] 1.2 Estudo de onde cada emulador guarda saves e states e do que acontece na cópia numerada de arcade, CPS, Neo Geo, PSP, Saturn e ports; se dá para extrair do `backup.bin` do Saturn só os saves de um jogo; se um port abre a partir do cartão 2 (D7, D8). Verificação: uma tabela por sistema no `design.md`, com arquivos, regra e teste feito no PC, sem nomes de jogos.
- [ ] 1.3 Protótipo do app (lista, seleção, destino, progresso, perguntas e erros), o nome e o ícone dele, e "Formatar cartão 2" com a pergunta (D15, D16). Verificação: o usuário aprova as imagens, e `design-das-telas.md` tem as medidas.
- [ ] 1.4 Provar no PC a cópia numerada nos sistemas que a 1.2 deixou em aberto: N64, 32X, PC Engine CD, ColecoVision, disquete de MSX e Saturn do GA36. Verificação: cada linha da tabela passa a permitir ou recusar com teste, ou diz por que só o console prova.

## 2. Cartão 2 no sistema

- [x] 2.1 Congelar os formatos: a referência de jogo com o cartão, as raízes em `lume-core::paths`, o campo do cartão no `launch` e no `state` do launcher, o `.lume-card`, os caminhos do `system/` do cartão 2 (D19) e as chaves e pedidos novos do `lume-card` (D2 a D4). Verificação: testes de leitura e escrita, inclusive de arquivos antigos sem o campo; `docs/SERVICOS.md` e `docs/LAUNCHER.md` atualizados; o teste do inventário passa.
- [x] 2.2 `lume-card`: a função que diz qual é o cartão 2 (D20), montar em `/storage2` depois da primeira tela e ao pôr o cartão (D21), escolher a partição, verificar só o exFAT sujo, criar as pastas que faltam, remoção segura, usar de novo, retirada sem aviso (D11), desmontar no desligamento, e "Instalar no cartão 2" com o cartão em uso (D2, D14). Verificação: testes de shell com cartões em arquivo (Lume, exFAT, FAT32, outro formato, sujo, sem reparo, só leitura, contato ruim, retirado); os nomes `mmcblk0` e `mmcblk1` trocados e o mesmo CID, recusados sem nenhum byte gravado; a desmontagem que falha nunca diz que pode tirar; cada trava presa, e um processo que sobrou de um jogo, dão um motivo em tempo limitado, sem espera sem fim; `/storage2` sem o cartão não aceita gravação; o reparo que mexe num save fica no log e é avisado; com um cartão só, nada muda; o `test_card2.sh` inteiro passando, e os eventos em `docs/LOGS.md`.
- [x] 2.3 `lume-index` com duas raízes: índice e miniaturas por cartão, repetidos marcados, favorito e histórico no cartão do jogo (D1, D3, D6). Verificação: testes com um cartão, dois, repetidos, cartão ausente e de volta; com um cartão só, o índice é igual ao de antes.
- [x] 2.4 Abrir um jogo do cartão 2: save e states no cartão dele no RetroArch, no PPSSPP e no Saturn, `savesync` nas duas raízes, cópia do save antes de uma partida, o encerramento do jogo quando o cartão sai (D5, D11), o LÖVE com a pasta de dados no cartão 2, e a recusa de um port do cartão 2 (D19). Verificação: a recusa acontece antes de qualquer gravação, também com o mesmo port nos dois cartões; testes dos argumentos e do ambiente nos dois cartões, um teste em que o save do cartão 1 não muda, e um jogo que abre outro processo e termina antes dele: a trava não passa para o filho, e o cartão não é dado como livre com ele ainda usando. Com o `lume-card` parado, o jogo segue se o cartão está lá e é encerrado se não está (D11).
- [x] 2.5 Suspensão com dois cartões: só leitura, impressão pelo `.lume-card`, FAT32 no `lume-cardid`, e o cartão 2 trocado sem reiniciar o console (D12). Verificação: `tests/sleep/test_sleep.sh` e `test_cardid.py` com o cartão 2 igual, trocado, retirado e alterado por outro aparelho; suspender e acordar com a trava de um jogo presa, e a remoção segura pedida logo depois; a regra do cartão 1 sem mudança.
- [ ] 2.6 Cartão 2 como segundo armazenamento no MTP, também quando ele entra com o cabo ligado. Verificação: `tests/usb/test_usb_gadget.sh` com e sem o cartão 2; página do cabo na wiki atualizada.
- [ ] 2.7 BIOS nos dois cartões: a escolha da pasta a cada abertura, as BIOS opcionais no catálogo, e a mesma regra no `saturn-run`, no aviso de BIOS e nas partidas (D17). Verificação: testes com a BIOS só no 1, só no 2, nos dois, dividida e em nenhum, para jogos dos dois cartões; com um cartão só, os argumentos são os de antes; `docs/CATALOG.md` e a wiki atualizados.
- [ ] 2.8 `lume dev roms push` com o cartão 2 como destino: jogos, capas, listas, BIOS, saves, states e configurações dos jogos, só acrescentando e conferindo (D18). Verificação: os testes do `test_roms_push.py` nos dois destinos, um save existente que não muda, a recusa sem cartão 2, e nenhum nome de jogo na saída.
- [x] 2.9 Configurações e mapeamentos dos jogos no cartão 2: opções por jogo, opções e mapeamento dos cores, PPSSPP e Saturn, core de cada state, overclock e desempenho por jogo (D19). Verificação: testes de cada linha da tabela da D19 nos dois cartões, da primeira vez de um core, de um emulador que o console não tem (vale o padrão e a escolha fica), de um core posto no cartão 2 (ignorado), de um cartão do Lume com opções próprias e de uma partida entre consoles; os arquivos do cartão 1 iguais byte a byte; `docs/LAUNCHER.md` e a wiki atualizados.
- [ ] 2.10 "Formatar cartão 2" no `lume-card` (D16, D20). Verificação: a formatação de cada tipo de cartão em arquivo; recusas sem nenhum byte gravado: sistema (cada sinal da D20 sozinho), nomes trocados, cartão trocado depois da pergunta, em uso por jogo, cópia ou PC; o cartão do sistema igual no fim, por sha256; corte em cada etapa.
- [x] 2.11 Cartão 2 falso (D22): a chave de teste em `/run` e o `tests/device/card2_fake.py`, que cria, liga, falha e retira o cartão, sempre com `kept_saves`. Verificação: testes no PC de que a chave só aceita `/dev/loopN`, de que com ela nenhum `mmcblk` é usado, e de que sem ela nada muda; a limpeza no fim, também depois de um erro.
- [ ] 2.12 Ports do PortMaster a partir do cartão 2 (D19): `control.txt`, `port-run`, `pm_launch.txt`, `port-home` e `lume-glibc` pela raiz do jogo. Verificação: o mesmo port nos dois cartões abre cada um da sua pasta, e o outro cartão fica igual byte a byte.
- [x] 2.13 Dois testes do `lume-run` que falharam com o PC carregado (2026-12-29) e passaram ao repetir: `silent_retroarch_is_stopped_and_force_closed` e `key_and_signal_actions_and_undeclared_ones`. Achar se a corrida é do teste ou do programa, porque é ele que encerra o jogo quando o cartão sai. Verificação: a causa escrita aqui; a correção no programa, se for dele, ou o teste esperando pelo fato e não por um tempo fixo; os dois passam 50 vezes seguidas com o PC carregado. **Causa:** os testes, não o programa. O `SIGSTOP` sai antes do menu, mas o kernel só mostra o processo parado depois que ele roda; e o outro teste encerrava o jogo antes de o `lume-run` ler a última mensagem. Agora esperam pelo fato: 50 rodadas seguidas, carga de 22 a 25.
- [x] 2.14 Cópia dos saves e states do cartão 2 no cartão 1 antes de um reparo que tem erro a corrigir (pedido da coordenadora, 2026-12-29): em `recovery/`, inteira ou nada, só com espaço, comparada pelo conteúdo antes de qualquer gravação, e apagada só se nada mudou. O cartão 1 não muda: igualar os dois mexe no initramfs e fica como pendência, com o usuário. Verificação: `test_slot2.sh` com save corrompido do mesmo tamanho, arquivo sumido, sem espaço, leitura que falha ou trava, comparação que não termina e cartão sem reparo; a pasta de outra execução nunca apagada. Um cartão que não tem reparo, posto de novo com o mesmo conteúdo, fica só com a primeira cópia (coordenadora, 2026-12-29); com conteúdo diferente, ou sem identidade, fica mais uma.
- [x] 2.15 O botão de dormir com um trabalho no cartão 2 (coordenadora, 2026-12-29): o pedido fica guardado e a tela diz por quê, no launcher e no jogo; o desligamento não espera; o cartão que dormiu sem proteção conta como trocado; um cartão lento ao acordar tem 10 s antes de o jogo terminar. Verificação: `test_sleep.sh`, `test_slot2.sh`, `test_lume_input.py` e os testes do `lume-run` e do `lume-ui` nos três idiomas. O desligamento automático por bateria está desligado na imagem (P-127): o provado é que nada do cartão 2 o segura.
- [ ] 2.16 **BLOQUEIA a 6.2 e o uso de dois cartões no R36S:** os dois slots em 3,3 V, sem UHS-I (D23). Em 2026-12-29, 23h07, no primeiro boot com dois cartões do Lume, o cartão 2 subiu a SDR104, o `vccio_sd` foi a 1,8 V e o cartão 1 teve 12 escritas com erro. Feito no PC: `sd-uhs-*` fora dos dois nós, `vccio_sd` fixo em 3,3 V e o teste em `test_r36s_dts.py`. Falta, **com a aprovação do usuário (device tree)**: build; a instalação sem o cartão 2, com o console desligado de verdade antes de ele voltar; e a prova no R36S: 10 boots com os dois cartões, `ios` dos dois em 3,3 V, zero erros de mmc com os dois gravando ao mesmo tempo, e depois de dormir e acordar.

## 3. Cartão 2 no launcher

- [x] 3.1 Lista única: sufixo nos repetidos, visível com o nome cortado, ordem SD1 e SD2, Favoritos, Recentes, busca, opções por jogo e volta ao mesmo jogo (D4, D6). Verificação: testes do `lume-ui`, inclusive o teste de régua contra o protótipo; wiki atualizada. Para o usuário conferir no console: a etiqueta sobre capas de verdade, e o convite de partida para um jogo que está nos dois cartões, que hoje abre o do SD1 sem perguntar.
- [x] 3.2 Painel Cartão com o cartão 2 (espaço, motivo da recusa, remoção segura, usar de novo, instalar com o cartão em uso ou não lido) e os avisos de cartão posto, verificado, recusado e retirado, e o do port. Verificação: testes do `lume-ui` por estado, com régua, nos três idiomas; "pode tirar" só com a resposta do serviço; página das Configurações na wiki atualizada. Decisões da coordenadora (2026-12-29): (a) aviso do `slot2-repair`, com quantos arquivos de saves e states sumiram ou mudaram e a pasta da cópia, ou que não há cópia (2.14); (b) o aviso da retirada no meio do jogo diz o motivo e que vale o último save gravado no cartão; (c) "Limpar opções dos jogos" passa a confirmar, com a contagem de cada cartão e "nos dois cartões" quando o 2 está em uso, a ação em cima e o foco em Cancelar; um teste prova que saves e states não mudam; (d) cartão recusado por `write`: dizer que está cheio e quanto liberar; (e) texto para o `card2_not_ready`; (f) os motivos novos do "Instalar no cartão 2" (`game`, `copy`, `pc`, `busy`, `samecid`, `gone`). Escolhas do nó: "pelo menos 100 MB" no cartão cheio; sem aviso de cartão posto no boot; "Usar o cartão 2 de novo" só quando tentar outra vez pode resolver; "Instalar" nunca com identificador repetido, cartão do sistema ou o que não é SD; o convite de um jogo repetido diz "(SD1)" e abre o do cartão 1. **Falta:** o convite mostrado por cima de um jogo aberto (`lume-run`) ainda não diz "(SD1)" (coordenadora: fica para a 2ª entrega, com a 3.3); um state que falha na hora por cartão cheio ainda diz "erro no cartão", texto dividido com o cartão 1 (coordenadora: também depois, com a 3.3); a imagem do painel novo na wiki sai do console (6.8).
- [ ] 3.3 "Formatar cartão 2" no painel, com a pergunta e o progresso. Verificação: testes por estado, com régua, nos três idiomas; o foco começa em Cancelar; wiki atualizada.

## 4. App de arquivos

- [ ] 4.1 Motor: os arquivos de um jogo, copiar com conferência, mover, remover, cópia numerada, diário e recuperação (D7 a D10). Verificação: testes com falta de espaço, limite do FAT32, conferência que falha, cancelamento, corte em cada etapa e número já usado por outro jogo; em nenhum deles a origem se perde antes de a cópia estar conferida.
- [ ] 4.2 Saves e states sozinhos: cópia do save antigo antes de substituir, slot livre, foto e registro do core, e as regras por sistema da 1.2. Verificação: testes por sistema da tabela da 1.2, inclusive o save que não pode ser separado.
- [ ] 4.3 Telas do app no `lume-ui`: item no Dock, listas, destino, perguntas com o foco em Cancelar, progresso, cancelar, e o bloqueio da suspensão durante o trabalho. Verificação: testes de cada fluxo da spec `library-manager`, com régua, nos três idiomas; página nova na wiki.

## 5. Listas de jogos protegidas (P-111)

- [ ] 5.1 Versão anterior do `gamelist.xml` e volta automática nos dois cartões, com evento no log (D13). Verificação: testes com lixo no arquivo, com e sem versão anterior, e com um corte entre as duas gravações.

## 6. Build e prova

- [ ] 6.1 Merge e build dos dois consoles, 2ª entrega. Verificação: as suítes de unidade, de shell e em Rust passam inteiras, e o build termina sem erro.
- [ ] 6.2 Cartão 2 real, 1ª entrega, nos dois consoles: pôr, remover com segurança e tirar no launcher e no meio de um jogo; suspender e trocar; dormir e acordar com o cartão no lugar (o tempo a mais, em exFAT e em FAT32) e remover logo depois de acordar; o aviso do sono que espera o cartão e o cancelamento pelo botão; por último, e com o usuário avisado, desligar com o slot 2 travado; cartão do Lume no slot 2 com outro no slot 1. Verificação: cada cenário da 1ª entrega das specs `second-card` e `system-sleep` conferido, os cartões limpos no `fsck` no fim, os saves do cartão 1 com o mesmo sha256, e o tempo da primeira tela igual com e sem o cartão 2. **Primeira rodada em 2026-12-29 (R36S, imagem 20261229-120923), com um cartão FALSO: não fecha a tarefa, que se repete com um cartão bom.** A embalagem é de marca, de 64 GB; o cartão responde manfid 0xfe, oemid 0x3432, nome "SD", 50,0 GiB, com um FAT32 de fábrica de 58,4 GiB. O `slot2` o aceitou e mostrou um espaço livre que não existe: por isso o motivo `size` (D11). Com essa ressalva passou: posto com o console ligado, `ready`; três jogos copiados com o mesmo sha256 na releitura; jogo aberto, state gravado no cartão 2 e carregado depois de reabrir; remoção recusada com o jogo aberto e aceita pelo menu, com "Já pode tirar o cartão 2"; saves do cartão 1 iguais, menos o do bichinho. Capacidade: uma marca em cada GiB e uma no último bloco, 51 de 51 certas; depois, 38 GiB com cada setor diferente, gravados a 11 MiB/s. Os primeiros 8 foram relidos inteiros (16 MiB/s) e os 38, juntos no cartão, por amostra de 1 MiB a cada 16, direto do cartão: 2432 de 2432 certas, nenhuma em dois lugares. Nada indica que falte memória: o cartão parece ter os 50 GiB que declara, e o que mente é a etiqueta e o FAT32 de fábrica. Pelo log, no uso do dia com o cartão 2 dentro: suspensão de 2h15 e de 2m43 com volta, dois desligamentos limpos ("unmounted: the console ends") e três boots com ele `ready` 4 s depois do launcher. **Recusa por tamanho provada no R36S** (imagem 20261229-145529, boot 229): `refused size`, "Tamanho errado" com a nota na tela, os jogos dele fora da lista, 65 de 65 somas do cartão iguais às de antes da instalação e 0 setores gravados nele desde o boot. Com o ok do usuário, que apertou, "Instalar no cartão 2" refez este cartão no R36S em 6 min 35 s (2026-12-29, 22h57): partição de jogos de 51,5 GB, no tamanho real, montada sozinha em exFAT como cartão 2 (cartão do Lume no slot 2, provado); os três jogos copiados de novo com o mesmo sha256, e os saves e states do cartão 1 idênticos. **O primeiro boot com um cartão do Lume em cada slot ainda não foi feito:** com o usuário por perto. Falta com a mão: tirar e pôr, tirar com um jogo dele aberto, tirar dormindo, e o que a tela diz em cada um.
- [ ] 6.3 2ª entrega nos dois consoles. Cartão 2: formatar um ilegível e um em uso, instalar num em uso, copiar a coleção pelo PC, abrir um jogo com a BIOS só nele, e o cartão formatado legível no PC. App: copiar, mover e remover um jogo de cartucho, um de CD, um de PSP e um de arcade, um save e um state, nos dois sentidos; cortar a energia no meio de uma cópia. Verificação: os jogos abrem com o progresso certo, os hashes batem e nenhum save do usuário muda (cópia feita antes e comparada depois).
- [ ] 6.4 Recuperar as listas danificadas em 2026-11-19 (P-111): ver primeiro se ainda estão ruins nos cartões atuais, guardar cópia no PC e refazer da cópia mais completa. Verificação: os seis sistemas com nomes e capas no launcher, ou o registro de que já estavam bons.
- [ ] 6.5 Ida e volta (P-47, item 9.2) e conferência do usuário: o cartão 2 sai de um console e entra no outro, com save e botões mudados em cada um. Verificação: o save e o mapeamento de um aparecem no outro nos dois sentidos, e o usuário aprova o uso do cartão 2 e do app.
- [x] 6.6 Leitura independente da diferença da 1ª entrega, por quem não a escreveu e sem as conclusões de quem escreveu. Verificação: cada achado corrigido ou respondido, e as suítes de unidade, de shell e em Rust inteiras. **Feito em 2026-12-29** (um revisor `opus`, quatro leituras, até não sobrar achado importante): (a) 1ª leitura, 8 achados: um cartão 2 que não responde segurava o desligamento, o sono, os saves do cartão 1 e o launcher (83174d08, f1fb0b7c); (b) 2ª, o desligamento direto (`poweroff -n -f`) podia cortar uma gravação do cartão 1, e um cartão só ocupado contava como travado; `persist` e `logd` ainda faziam o `sync` de tudo (66f4369e); (c) 3ª, o desligamento reserva do `lume-sleep` não esperava o `slot2 stop` da sessão, e um cartão lento contava como travado em 15 s (2fb146ab); (d) 4ª, nada importante. Respondidos, sem mudança: o tamanho do arquivo do jogo é lido ao abrir o menu de um jogo do cartão 2 (D21.6); com muito dado por gravar, o desligamento pode levar minutos, como o comum. Suítes: unidade, as onze de shell que tocam na mudança e os seis crates em Rust, sem falha. Tudo no PC, com o cartão, o travamento e a retirada simulados. **Depois da revisão** (lidos só pela coordenadora): a tela de desligar que diz que está gravando no cartão 2 (46f53ba9), o cancelamento do sono pelo botão (1dc4d791) e os textos dele, que saíam cortados dentro do jogo (9d9eb1bc). **Para a 6.2:** ver se o kernel termina de desligar com o slot 2 travado (`poweroff -n -f`), o que nenhum teste no PC mostra.
- [ ] 6.7 Merge e build dos dois consoles, 1ª entrega. Verificação: as suítes passam inteiras no branch principal, e o build termina sem erro.
- [ ] 6.8 Cartão 2 falso no R36S, 1ª entrega, sem o usuário (D22): primeiro com um cartão só; depois exFAT, FAT32, cartão do Lume, ilegível e sujo; montar, listar, abrir um jogo, save e state no cartão certo, SD1 e SD2, a recusa de um port do cartão 2, remoção segura (também com um jogo aberto), retirada no launcher e no meio de um jogo. Verificação: cada cenário registrado, os saves do cartão 1 com o mesmo sha256, a primeira tela no mesmo tempo da imagem anterior, e a lista do que o falso não prova. Passos, tempos e volta ao estado de antes: `roteiro-6.8.md`. Decisão da coordenadora (2026-12-29): nenhum teste suspende o console sem o usuário por perto; dormir e acordar passou para a 6.2. **Rodada em 2026-12-29 (R36S, imagem 20261229-065408): tudo passou, menos o passo 12.** Passaram: o boot com o slot vazio e a primeira tela em 9,99 s (10,03 s antes, mediana de 5); a lista com SD1 e SD2 só no jogo repetido; save e state no cartão 2, com o cartão 1 igual; a recusa do port, a da remoção com o jogo aberto; remover, usar de novo, tirar e pôr; a retirada no launcher e no meio do jogo (exFAT e FAT32); os cartões do Lume, sujo, de outro formato, ilegível e só leitura. **Falhou o passo 12** (o cartão fica no slot e nada é lido nem gravado): o `slot2` seguiu `ready`, o painel mostrou o espaço livre, o state não foi gravado, o jogo foi morto ao fechar e o launcher não disse nada; a remoção foi recusada, como devia. **Conserto:** o exame do cartão em uso (`check-card2`, D11), provado só no PC com as falhas simuladas; um processo preso no kernel não dá para simular aqui. Nos saves do cartão 1, 1 arquivo mudou, o do bichinho, que o próprio launcher mantém em dia; a ferramenta agora só aceita essa diferença com a linha do log. O aviso do port passou de 1,8 s para 4 s. **Repetido às 9h08 (imagem 20261229-084435):** o passo 12 passou ao fechar o jogo, duas vezes: volta em 2,2 s, o aviso do último save na tela, `refused read` e o painel sem espaço livre. O exame leva de 0,24 a 0,31 s (cartão em RAM). Volta com o cartão bom, o mesmo jogo livre: 3,28 e 1,77 s no cartão 1; 2,32 e 1,82 s no cartão 2. **Falha achada:** com o jogo aberto, um state num cartão que falha não avisou nada em 30 s; a causa provável é o arquivo aparecer na memória. Conserto: o `savesync` pede o exame quando o `sync` dá erro; se o cartão responde, o jogo continua e o jogador é avisado para gravar de novo. Provado só no PC. **Repetido às 10h54 (imagem 20261229-095500): o conserto não funcionou.** Com o cartão falhando, o arquivo aparece com o tamanho certo, o kernel registra a gravação perdida e o `sync -f` sai com 0; o state salvo com o jogo aberto não gerou exame nem aviso em 26 s. O teste no PC passava porque o `sync` falso devolvia erro. Causa, provada no PC com um `syncfs` que falha: o `sync -f` do busybox não olha a resposta dele. A remoção segura usava o mesmo `sync` e podia dizer "pode tirar" com dado perdido. **Segundo conserto:** `lume-cardid --sync` no `savesync`, na remoção, no desligamento e no sono (D11); os testes agora usam um `sync` falso que sai com 0 e um erro contado uma vez só. Lido duas vezes por um revisor independente (`opus`): a primeira leitura achou que um `sync` que falha depois do limite de tempo perdia a resposta, e a remoção liberava o cartão; corrigido, com teste. Fica sem marca só o que o `lume-run` descobre depois dos 10 s dele, fora de `saves/` e `states/`. Para a falha de um instante, o cartão falso ganhou o `nowrite` (a gravação se perde, a leitura funciona, e ele volta a gravar quando o sistema anota a perda). **Repetido às 12h32 (imagem 20261229-120923, boot 224): o segundo conserto funciona.** `lume-cardid --sync` sai com 1 na perda e com 0 na vez seguinte, com o arquivo visível e do tamanho certo. "Remover" com a perda pendente: `fail write` e o aviso na tela; depois de gravar de novo: `safe`, e o arquivo com o mesmo sha256 ao voltar. State perdido com o jogo aberto, 4 vezes: percebido no segundo seguinte, 4 avisos no log para 4 perdas, a camada do aviso ligada e desligada em até 7 s (lida no kernel, porque a foto da tela não pega essa camada; o texto sobre o jogo não foi visto), nada repetido no launcher na vez em que ele foi fotografado, e o state gravado de novo inteiro. Numa das 4, com a pasta de states recém-criada, a perda levou também a FAT: o kernel pôs o cartão em só leitura, o state gravado de novo (12:34:21) se perdeu, e 5 s depois o cartão saiu de uso e a tela disse que ele falhou na leitura e o jogo foi fechado: é a olhada que o `lume-card` já dá a cada 10 s num cartão em uso (`TICK`), com teste em `test_slot2.sh`; o `boot-224.log` confirma ("card 2 came out: killing the game"). Não depende de fechar o jogo; o pior caso é cerca de 10 s. Reinício com uma perda pendente e o cartão morto: parada limpa, a perda no log, console de volta à tela. Nos saves do cartão 1, só o do bichinho mudou (a ferramenta acusou, porque o log daquele boot não estava mais na RAM; a linha está em `logs/frontend/boot-224.log`). No `nowrite` o kernel quase sempre diz "sem espaço", e o aviso sai como "cartão cheio"; uma das vezes saiu como erro de gravação. **Sem prova:** o desligamento de verdade (só o reinício), porque ninguém estava ao lado para ligar o console. **O falso não prova:** dormir e acordar, desligar com o slot travado, um cartão de verdade e o GA36.
- [ ] 6.9 Leitura independente da diferença da 2ª entrega. Verificação: como na 6.6.
- [ ] 6.10 Cartão 2 falso no R36S, 2ª entrega: formatar, instalar, BIOS, MTP e o app inteiro, com cortes no meio. Verificação: como na 6.8.
