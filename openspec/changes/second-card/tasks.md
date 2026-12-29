# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO, MERGE.
Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `saturn-emulator`, `emulator-code-tuning`,
`launcher-adjustments`, `gpu-driver-tuning`, `msx-core`, `wonderswan-core`, `neogeo-pocket-core`,
`game-integrity-effects`, `tamagotchi-core`, `picture-smoothing`, `battery-tracking`, `usb-link-stability`,
`release-pipeline`, `lume-link`, `lume-integration` e `lume-tennis`.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | USUARIO | PR | — | 1 |
| 1.2 | — | — | AG | opus | 1 |
| 2.1 | — | — | AG | opus | 1 |
| 2.2 | 2.1 | — | AG | opus | 2 |
| 2.3 | 2.1 | — | AG | opus | 2 |
| 2.4 | 2.1 | — | AG | opus | 2 |
| 2.5 | 2.2 | — | AG | opus | 3 |
| 2.6 | 2.2 | — | AG | sonnet | 3 |
| 2.7 | 2.1, 2.4 | — | AG | opus | 3 |
| 2.8 | 2.1 | — | AG | sonnet | 2 |
| 2.9 | 2.1, 2.4 | — | AG | opus | 3 |
| 3.1 | 1.1, 2.2, 2.3 | — | AG | opus | 3 |
| 3.2 | 1.1, 2.2, 3.1 | — | AG | sonnet | 4 |
| 4.1 | 1.2, 2.1 | — | AG | opus | 2 |
| 4.2 | 4.1 | — | AG | opus | 3 |
| 4.3 | 1.1, 3.1, 4.2 | — | AG | opus | 4 |
| 5.1 | 2.3 | — | AG | sonnet | 3 |
| 6.1 | 2.2 a 2.9, 3.1, 3.2, 4.3, 5.1 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 5 |
| 6.2 | 6.1 | GA36, R36S, USUARIO | PR | — | 6 |
| 6.3 | 6.1 | GA36, R36S, USUARIO | PR | — | 6 |
| 6.4 | 5.1, 6.1 | GA36, R36S | PR | — | 6 |
| 6.5 | 6.2, 6.3 | GA36, R36S, USUARIO | PR | — | 7 |

Modelos aprovados pelo usuário em 2026-12-29, menos os da 2.7, da 2.8 e da 2.9 (nós novos do mesmo dia): propostos, aguardando
aprovação do usuário.

```
2.1 (formato) -+-> 2.2 (montar) -+-> 2.5 (suspensao) ----------+
               |                 +-> 2.6 (MTP) ----------------+
               +-> 2.3 (indice) -+-> 5.1 (versao anterior) ----+
               |                 +-> 3.1 (lista) -> 3.2 -------+-> 6.1 -> 6.2, 6.3, 6.4 -> 6.5
               +-> 2.4 (abrir jogo) ---> 2.7 (BIOS), 2.9 ------+
               +-> 2.8 (copia pelo PC) ------------------------+
1.2 (estudo) ----> 4.1 (motor) -> 4.2 -> 4.3 (app) ------------+
1.1 (prototipo) -> 3.1, 3.2, 4.3
```

Caminho crítico: 2.1 → 2.3 → 3.1 → 4.3 → 6.1 → 6.2 → 6.5. O protótipo (1.1) espera o usuário e segura 3.1, 3.2 e 4.3.

Ondas:
- 1: 1.1, 1.2 e 2.1.
- 2: 2.2, 2.3, 2.4, 2.8 e 4.1, cada um na sua worktree.
- 3: 2.5, 2.6, 2.7, 2.9, 3.1, 4.2 e 5.1. A 2.7 e a 2.9 mexem na abertura do jogo: merge um por vez.
- 4: 3.2 e 4.3. Os dois mexem no `lume-ui`: merge um por vez.
- 5: 6.1, sozinho.
- 6 e 7: provas nos consoles.

Janelas de aparelho:
- **Com o usuário (pôr e tirar cartões):** 6.2, 6.3 e 6.5. Precisa de dois cartões além dos do sistema, um exFAT e um FAT32,
  sem nada que o usuário queira guardar.
- **Sem o usuário, os consoles no cabo:** 6.4.

## 1. Telas e estudo

- [ ] 1.1 Protótipo em 640x480, em inglês, português e espanhol: o app (lista, seleção, destino, progresso, perguntas e erros), o nome e o ícone dele, o sufixo SD1/SD2 na grade, o painel Cartão com "Formatar cartão 2" e a pergunta dela, e os avisos (D15, D16). Verificação: o usuário aprova as imagens, e `docs/lume-launcher/design-das-telas.md` tem as medidas.
- [ ] 1.2 Estudo de onde cada emulador guarda saves e states e do que acontece na cópia numerada de arcade, CPS, Neo Geo, PSP, Saturn e ports; se dá para extrair do `backup.bin` do Saturn só os saves de um jogo; se um port abre a partir do cartão 2 (D7, D8). Verificação: uma tabela por sistema no `design.md`, com arquivos, regra e teste feito no PC, sem nomes de jogos.

## 2. Cartão 2 no sistema

- [ ] 2.1 Congelar os formatos: a referência de jogo com o cartão, as raízes em `lume-core::paths`, o campo do cartão no `launch` e no `state` do launcher, o `.lume-card`, os caminhos do `system/` do cartão 2 (D19) e as chaves e pedidos novos do `lume-card` (D2 a D4). Verificação: testes de leitura e escrita, inclusive de arquivos antigos sem o campo; `docs/SERVICOS.md` e `docs/LAUNCHER.md` atualizados; o teste do inventário passa.
- [ ] 2.2 `lume-card`: montar em `/storage2` depois da primeira tela e ao pôr o cartão, escolher a partição, verificar só o exFAT sujo, criar as pastas que faltam, remoção segura, retirada sem aviso, desmontar no desligamento, "Formatar cartão 2" e "Instalar no cartão 2" com o cartão em uso (D2, D11, D14, D16). Verificação: testes de shell com cartões em arquivo (Lume, exFAT, FAT32, outro formato, sujo, retirado), a formatação de cada um deles, as recusas sem nenhum byte gravado, o cartão do sistema igual no fim, o `test_card2.sh` inteiro passando, e os eventos em `docs/LOGS.md`.
- [ ] 2.3 `lume-index` com duas raízes: índice e miniaturas por cartão, repetidos marcados, favorito e histórico no cartão do jogo (D1, D3, D6). Verificação: testes com um cartão, dois, repetidos, cartão ausente e de volta; com um cartão só, o índice é igual ao de antes.
- [ ] 2.4 Abrir um jogo do cartão 2: save e states no cartão dele no RetroArch, no PPSSPP e no Saturn, `savesync` nas duas raízes, cópia do save antes de uma partida, e o encerramento do jogo quando o cartão sai (D5, D11). Verificação: testes dos argumentos e do ambiente nos dois cartões, e um teste em que o save do cartão 1 não muda.
- [ ] 2.5 Suspensão com dois cartões: só leitura, impressão pelo `.lume-card`, FAT32 no `lume-cardid`, e o cartão 2 trocado sem reiniciar o console (D12). Verificação: `tests/sleep/test_sleep.sh` e `test_cardid.py` com o cartão 2 igual, trocado, retirado e alterado por outro aparelho; a regra do cartão 1 sem mudança.
- [ ] 2.6 Cartão 2 como segundo armazenamento no MTP, também quando ele entra com o cabo ligado. Verificação: `tests/usb/test_usb_gadget.sh` com e sem o cartão 2; página do cabo na wiki atualizada.
- [ ] 2.7 BIOS nos dois cartões: a escolha da pasta a cada abertura, as BIOS opcionais no catálogo, e a mesma regra no `saturn-run`, no aviso de BIOS e nas partidas (D17). Verificação: testes com a BIOS só no 1, só no 2, nos dois, dividida e em nenhum, para jogos dos dois cartões; com um cartão só, os argumentos são os de antes; `docs/CATALOG.md` e a wiki atualizados.
- [ ] 2.8 `lume dev roms push` com o cartão 2 como destino: jogos, capas, listas, BIOS, saves, states e configurações dos jogos, só acrescentando e conferindo (D18). Verificação: os testes do `test_roms_push.py` nos dois destinos, um save existente que não muda, a recusa sem cartão 2, e nenhum nome de jogo na saída.
- [ ] 2.9 Configurações e mapeamentos dos jogos no cartão 2: opções por jogo, opções e mapeamento dos cores, PPSSPP e Saturn, core de cada state, overclock e desempenho por jogo (D19). Verificação: testes de cada linha da tabela da D19 nos dois cartões, da primeira vez de um core, de um emulador que o console não tem (vale o padrão e a escolha fica), de um core posto no cartão 2 (ignorado), de um cartão do Lume com opções próprias e de uma partida entre consoles; os arquivos do cartão 1 iguais byte a byte; `docs/LAUNCHER.md` e a wiki atualizados.

## 3. Cartão 2 no launcher

- [ ] 3.1 Lista única: sufixo nos repetidos, visível com o nome cortado, ordem SD1 e SD2, Favoritos, Recentes, busca, opções por jogo e volta ao mesmo jogo (D4, D6). Verificação: testes do `lume-ui`, inclusive o teste de régua contra o protótipo; wiki atualizada.
- [ ] 3.2 Painel Cartão com o cartão 2 (espaço, motivo da recusa, remoção segura, formatar com a pergunta e o progresso, instalar) e os avisos de cartão posto e retirado. Verificação: testes do `lume-ui` por estado, com régua, nos três idiomas; página das Configurações na wiki atualizada.

## 4. App de arquivos

- [ ] 4.1 Motor: os arquivos de um jogo, copiar com conferência, mover, remover, cópia numerada, diário e recuperação (D7 a D10). Verificação: testes com falta de espaço, limite do FAT32, conferência que falha, cancelamento, corte em cada etapa e número já usado por outro jogo; em nenhum deles a origem se perde antes de a cópia estar conferida.
- [ ] 4.2 Saves e states sozinhos: cópia do save antigo antes de substituir, slot livre, foto e registro do core, e as regras por sistema da 1.2. Verificação: testes por sistema da tabela da 1.2, inclusive o save que não pode ser separado.
- [ ] 4.3 Telas do app no `lume-ui`: item no Dock, listas, destino, perguntas com o foco em Cancelar, progresso, cancelar, e o bloqueio da suspensão durante o trabalho. Verificação: testes de cada fluxo da spec `library-manager`, com régua, nos três idiomas; página nova na wiki.

## 5. Listas de jogos protegidas (P-111)

- [ ] 5.1 Versão anterior do `gamelist.xml` e volta automática nos dois cartões, com evento no log (D13). Verificação: testes com lixo no arquivo, com e sem versão anterior, e com um corte entre as duas gravações.

## 6. Build e prova

- [ ] 6.1 Merge e build dos dois consoles. Verificação: as suítes de unidade, de shell e em Rust passam inteiras, e o build termina sem erro.
- [ ] 6.2 Cartão 2 nos dois consoles: exFAT, FAT32 e cartão do Lume no slot 2 com outro no slot 1; pôr, remover com segurança e tirar no launcher e no meio de um jogo; suspender e trocar; formatar um cartão ilegível e um em uso; instalar no cartão 2 em uso; copiar a coleção pelo PC e abrir um jogo com a BIOS só no cartão 2. Verificação: cada cenário das specs `second-card`, `card-maintenance` e `system-sleep` conferido, o cartão formatado legível no PC, os dois cartões limpos no `fsck` no fim, e o tempo da primeira tela igual com e sem o cartão 2.
- [ ] 6.3 App nos dois consoles: copiar, mover e remover um jogo de cartucho, um de CD, um de PSP e um de arcade, um save e um state, nos dois sentidos; cortar a energia no meio de uma cópia. Verificação: os jogos abrem com o progresso certo, os hashes batem e nenhum save do usuário muda (cópia feita antes e comparada depois).
- [ ] 6.4 Recuperar as listas danificadas em 2026-11-19 (P-111): ver primeiro se ainda estão ruins nos cartões atuais, guardar cópia no PC e refazer da cópia mais completa. Verificação: os seis sistemas com nomes e capas no launcher, ou o registro de que já estavam bons.
- [ ] 6.5 Ida e volta (P-47, item 9.2) e conferência do usuário: o cartão 2 sai de um console e entra no outro, com save e botões mudados em cada um. Verificação: o save e o mapeamento de um aparecem no outro nos dois sentidos, e o usuário aprova o uso do cartão 2 e do app.
