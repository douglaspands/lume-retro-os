# Tasks

## Grafo de execução

Regras do projeto em `openspec/config.yaml` (`rules.tasks`, `operations.apply`).

**Recursos exclusivos:** `CPU` (um build pesado por vez, sob a proteção de calor), `ARCH:armv7` e `ARCH:aarch64` (um `lume pkg` por arquitetura), `GA36`, `R36S`, `USUARIO` (ação física ou olho humano), `MERGE` (um merge por vez). Sem nó `TREE`. Valem também para as outras changes ativas do branch: `lume-link`, `launcher-adjustments`, `battery-tracking` e `r36s-gpu-wake`.

**Executores:** `AG` = subagente em `out/worktrees/<nó>` (código e teste de unidade); `PR` = sessão principal (merge, build, aparelho, aprovação do usuário).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 0.1 | — | — | AG | opus | 0 |
| 0.2 | 0.1 | USUARIO | PR | — | 0 |
| 0.3 | 0.2 | — | AG | opus | 0 |
| 1.1 | 0.3 | — | AG | sonnet | 1 |
| 1.2 | 1.1 | — | AG | opus | 1 |
| 2.1 | 1.2 | — | AG | opus | 2 |
| 2.2 | 1.2 | — | AG | opus | 2 |
| 3.1 | 2.1 | — | AG | opus | 3 |
| 3.2 | 2.1 | — | AG | opus | 3 |
| 3.3 | 2.1 | — | AG | sonnet | 3 |
| 3.4 | 2.1 | — | AG | sonnet | 3 |
| 4.1 | 2.2, 3.1, 3.2, 3.3, 3.4 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, MERGE | PR | — | 4 |
| 4.2 | 4.1 | GA36, R36S, USUARIO | PR | — | 5 |

Modelos aprovados pelo usuário em 2026-12-21, com a change ("aprovo a change e os modelos"). Apply pedido no mesmo dia, com duas decisões dele: (a) cada nó AG roda num subagente **novo, sem o contexto da conversa** (só o repositório, este `tasks.md` e o design), "para evitar alucinação"; (b) uma **onda 0 de organização do código** antes, porque a branch cresceu muito (0.1 e 0.3 em opus, aprovados com a onda); worktrees separadas, como manda a regra.

**Trilhas e caminho crítico (`*`):**

```
*0.1 --> *0.2 --> *0.3 --> *1.1 --> *1.2 --+--> *2.1 --+--> *3.1 --+
                |           +--> 3.2 ---+
                |           +--> 3.3 ---+--> *4.1 --> *4.2
                |           +--> 3.4 ---+
                +--> 2.2 ----------------+
```

**Ondas:**

0. 0.1 (levantamento da organização), 0.2 (o usuário aprova a lista) e 0.3 (a reorganização, sem mudar comportamento).
1. 1.1 (inventário) e 1.2 (contrato congelado).
2. 2.1 (clientes no `lume-core` e teste do inventário) e 2.2 (`lume-ctl`).
3. 3.1 a 3.4 (migração por grupo de serviços, em paralelo: cada grupo mexe em serviços diferentes).
4. 4.1 (build e prova sem o usuário).
5. 4.2 (olho do usuário no `lume-ctl` e o uso normal dos consoles).

**Janelas de aparelho:** **J1 (onda 5):** os dois consoles no PC; o usuário usa o console normalmente (jogo, suspensão, Wi-Fi ou Bluetooth se houver, ligação entre consoles) e olha o `lume-ctl status` e o `watch`. Pode juntar as provas abertas da `lume-link`.

## 0. Organização do código antes da integração

- [x] 0.1 Levantamento, só leitura: os arquivos e módulos grandes ou com responsabilidades misturadas que a `lume-link`, a `launcher-adjustments` e as changes da semana fizeram crescer (por exemplo `lume/lume-run/src/linkrun.rs` e `main.rs`, `lume/lume-ui/src/app.rs` e `app/*.rs`, `lume/lume-link/src/node.rs`, `aports/lume-usb/files/usr/libexec/lume/usb-gadget`, `tests/device/link_match.py`, `src/lume_tool/*.py` maiores), código duplicado entre eles (leitura de arquivos de estado, envio de pedidos, conversão de endereços, textos), testes repetidos e código morto. Para cada item: o problema, a proposta de divisão (módulos e nomes), o risco e o tamanho. Verificação: o relatório em `docs/ORGANIZACAO-2026-12.md` (português), com tamanhos medidos (`wc -l`) e cada proposta ligada a um arquivo real; nada de código mudado.
  - 2026-12-21: feito por um subagente novo (opus), relatório em `docs/ORGANIZACAO-2026-12.md`: 15 itens por valor (2.1 a 2.15), duplicação por mecanismo e a seleção recomendada.
- [x] 0.2 O usuário revisa o relatório da 0.1 e escolhe o que entra (ou corta). Verificação: a decisão anotada aqui com a data.
  - 2026-12-21, decisão do usuário ("sim, aprova os itens 1 a 5 com opus"): entram na 0.3 os cinco itens da seleção recomendada do relatório (seção 4): (1) ajudantes no `lume-core` (itens 2.1 a 2.4, 2.6 e 2.7 sem a parte do slot); (2) `linkrun.rs` em módulos e sem código morto (2.9); (3) `lume-run/src/main.rs` em módulos (2.8); (4) ajudantes de shell no `lib.sh` e `reqdir.sh` para `btd`/`netd` (2.5); (5) harness comum dos testes do `lume-ui` e do `lume-run` (2.11). Ficam fora: divisão do `app.rs` (2.10), `usb-gadget` (2.12), `lume-power` (2.13), `node.rs` (2.14), Python do PC (2.15) e a unificação do número do slot (muda comportamento).
- [x] 0.3 A reorganização escolhida na 0.2, sem mudar comportamento: divisão em módulos, código duplicado juntado (de preferência no `lume-core`, preparando a 2.1), código morto fora. Verificação: todas as suítes passam antes e depois sem mudar nenhum teste de comportamento (só caminhos de import), o build de pacotes dos dois consoles compila, e o diff não muda texto de tela nem formato de arquivo.
  - 2026-12-21: feito por um subagente novo (opus), branch `li-0.3`, um commit por item: (1) `lume-core` ganhou `paths::{run, service_dir, info_dir, input_sock}`, `reqdir` (cliente `req.<id>`/`reply.<id>` do `bluetooth` e do `wifi`), `atomic::replace` (RAM, sem fsync), `signals` (nomes e formatos de `link-auto`, `link-want`, `link-cable`, `link-search`, `link-notice`), `fifo::send_line`, `link::send`, `LinkState::other_model`, `gametext::Text::TheConsole`, `time` e `events::append_in`; os chamadores do `lume-core`, `lume-run` e `lume-ui` passaram a usá-los; (2) `linkrun.rs` dividido em `linkrun/{netplay,auto,slotkeep,notices,testutil}.rs`, `allow(dead_code)` velhos fora e `HostWay` só em teste; (3) o `impl Run` do `lume-run/src/main.rs` dividido em `run/{link,call,overlay,slots}.rs`; (4) `reqdir.sh` no `lume-core` para o `btd` e o `netd`, `uptime_cs [var]`, `run_write` e `fifo_open` no `lib.sh` (usados por `card-event`, `card2`, `clock-request` e `watch_tree`), comentários do `lib.sh` em inglês; (5) harness comum `lume-ui/tests/common` e `lume-run/tests/common` e `testdir::{repo, repo_catalog, repo_runners, repo_share}`. Contagens antes → depois: Rust do workspace (`--no-default-features`) 834 → 836 passando (+2 testes novos do `atomic::replace` e do `signals`), 0 falha, 1 ignorado; suítes de shell no busybox (`tests/integration/test_shell_suites.py`) 29 → 29 passando, 1702 → 1702 checagens `PASS`; `tests/unit` 3552 → 3552 passando. Falhas que já existiam antes e continuam iguais: `test_playlists.sh` (segacd armv7), `test_lume_core.py` (2, `card2` fora do inventário) e `test_vendor_dtb.py` (1); `lume-link/tests/session.rs` falhou uma vez na linha de base por ordem de jogadores (intermitente). Clippy sem aviso novo. Ficaram fora (comportamento ou tamanho): catálogo lido uma vez por jogo no `lume-run`; cópias de `uptime_cs`/FIFO do `usb-gadget`, do `lume-power` e do `logd`; os temporários próprios de `progress`, `loading`, `powerconf`, `system.rs`, `shots_panel` e `lume-menu`; caminhos fixos do `lume-ui` (`audio/output`, `input.sock`, `power`); juntar os testes num binário só (o `link.rs` muda `LUME_RUN` no processo) e dividir `ui.rs`/`run.rs` em módulos. Sem `cargo check` para os alvos dos consoles (não há toolchain cruzada no PC); o build de pacotes fica para a 4.1.
  - 2026-12-21, conferido na sessão principal depois do merge: Rust do workspace e `tests/unit` inteiros passando (3594, com o `card2` posto no inventário do `test_lume_core.py` e o `test_vendor_dtb.py` passando); build de pacotes dos dois consoles sem erro (`lume-core lume-launcher lume-launcher-data lume-games lume-net`, builds 20261221-171609 e 20261221-171757), instalado nos dois (GA36 boot 458, R36S boot 59) com `lume-btd`, `lume-netd`, `lume-card`, `lume-power` e `lume-logd` de pé e nenhum erro novo no `events.log`.

## 1. Inventário e contrato

- [x] 1.1 Inventário de todos os canais em `docs/SERVICOS.md` (português): por serviço, cada caminho em `/run/lume/` e `/run/user/<uid>/lume/`, quem escreve, quem lê, formato (com uma linha de exemplo), versão e quando existe, levantado do código (`aports/lume-*`, `lume/`, os patches dos cores em `aports/_lume_patches/`). `docs/LOGS.md`, `docs/LUME-LINK.md` e `docs/LAUNCHER.md` apontam para ele. Verificação: cada caminho achado por `rg` no código está na tabela, e a tabela não cita caminho que ninguém usa (conferido à mão nesta tarefa; o teste automático é a 2.1).
  - 2026-12-21: feito por um subagente novo (sonnet), branch `li-1.1`: `docs/SERVICOS.md` com 15 grupos de serviço e 106 linhas de canal (energia, sono, entrada, áudio, ligação entre consoles, sinais `link-*`, Bluetooth, Wi-Fi, cartão, relógio, progresso, logs, pasta do launcher, saves dos ports e ferramentas do PC), mais as seções "o que parece canal e não é", "sem cliente hoje" e o método repetível (`rg` por caminho literal, por variável de caminho em shell, por `paths::*` e `signals::*` no Rust, pelos patches dos cores e pelos pids do OpenRC). `docs/LOGS.md`, `docs/LUME-LINK.md` e `docs/LAUNCHER.md` apontam para ele. Conferência à mão (script descartável em `cache/tmp`): os 82 caminhos literais achados no código estão no documento (os que usam `<nome>` aparecem na forma `<id>`, `<chave>`, `<tarefa>`), e os caminhos das tabelas têm escritor e leitor no código, salvo os marcados "ninguém no código" na seção 17 (para decidir: `card/trim`, `card/check-next-boot` e `card/status`; `sleep/status`; `usb/console-host`; `ssh-wifi.wake`; `logs/boot/boot-<n>.log` na RAM; as tarefas `fsck`, `index`, `push` e `migrate` de `progress/`).
- [x] 1.2 Contrato congelado no `lume-core` (D1, D2): o módulo do contrato (estado inteiro e atômico com `version <n>`, pedido de uma linha que não bloqueia, leitor que recusa versão desconhecida e registra uma vez), com testes de leitura e escrita, estado cortado no meio, versão nova e serviço parado; os formatos de linha `chave valor` e as exceções em JSON (`link/state`, `link/cmd`) descritos no `docs/SERVICOS.md`. Verificação: `cargo test -p lume-core` com os testes do contrato.
  - 2026-12-21: feito por um subagente novo (opus), branch `li-1.2`: `lume-core/src/contract.rs` (`Service` com `state_path`/`cmd_path`, `write_state` sobre `atomic::replace`, `send` sobre `fifo::send_line`; `State` com `format`/`parse` de `version <n>` e `chave valor`; `Reader` que recusa versão desconhecida e a registra uma vez; chave opcional `pid`, conferida pelo `link::running`, agora `pub(crate)`; `check_request`/`parse_request` do lado do serviço). 9 testes novos (formato congelado, escritor que recusa o que o shell leria diferente, entrada fora do formato, escrita e leitura, estado cortado em todo byte e leitor correndo contra o escritor, versão nova registrada uma vez, serviço parado sem FIFO, sem leitor e com `pid` morto, pedido de uma linha sem bloquear com FIFO cheia e arquivo comum no lugar da FIFO). `cargo test -p lume-core` 247 → 256; workspace (`--no-default-features`) 836 → 845 passando, 0 falha, 1 ignorado; clippy sem aviso novo. `docs/SERVICOS.md`: seção 19 (o contrato, as linhas `chave valor`, o leitor e a versão, o `cmd`, as exceções em JSON `link/state` e `link/cmd`) e seção 20 (decisões propostas para a seção 17 e a porta UDP 55355 do RetroArch como exceção fora do contrato de arquivos: proposta, a confirmar pelo usuário). Nenhum serviço migrado.

## 2. Clientes e ferramenta

- [ ] 2.1 Um cliente no `lume-core` para cada canal do inventário que ainda não tem (os sinais `link-want`, `link-auto`, `link-cable`, `link-search`, `usb/address`, `usb/console-host`, `match` do `lume-power`, `hud`, `audio/output` e o que mais o inventário mostrar), e os programas em Rust (`lume-run`, `lume-ui`, `lume-menu`, `lume-link`) passando a usar só os clientes. Teste do inventário (D5): falha com caminho fora da tabela, caminho da tabela que ninguém usa, ou programa Rust que nomeia um caminho do inventário fora dos clientes. Verificação: `cargo test` dos crates mexidos e o teste do inventário verdes.
- [ ] 2.2 `lume-ctl` (D4) no pacote `lume-launcher`: `status` (um bloco por serviço, ou "not running", em bem menos de 1 s), `watch` (inotify nas pastas do inventário e o `events.log`, mudança impressa em até 1 s, sem laço de sondagem) e `<serviço> <pedido>` (manda pelo cliente e diz onde ver o resultado), saída em inglês; o `lume dev` do PC ganha `lume dev ctl <args>` que roda o `lume-ctl` do console. Verificação: testes do `lume-ctl` com serviços falsos em pastas temporárias (estado ausente, versão desconhecida, pedido com o serviço parado), o `lume dev ctl` testado com o ssh falso, e a seção do `lume-ctl` no `docs/SERVICOS.md` e no manual de desenvolvimento da wiki (`docs/wiki/*/…-Desenvolvimento.md`).
  - 2026-12-21: feito por um subagente novo (opus), branch `li-2.2`. Crate novo `lume/lume-ctl` (binário `/usr/bin/lume-ctl` no `lume-launcher`, `pkgrel` 34, também em `lume_cross.BINARIES`; nenhum script do OpenRC, da sessão ou do boot o chama, conferido por teste). `status`, `watch` (um `inotify` nas pastas dos serviços, na pasta-mãe delas e na de `logs/events.pending`, preso no `poll`), `list`, `<serviço>` e `<serviço> <pedido>`; códigos de saída 0, 1 (recusado/ocupado), 2 (uso), 3 (serviço parado). Tabela de serviços em `lume-ctl/src/views.rs`: `power`, `sleep`, `link`, `bt`, `net`, `card`, `clock`, `progress`, só pelos clientes do `lume-core` (`events::pending_path` novo); um `state`/`cmd` do contrato tem precedência, então as migrações 3.1 a 3.4 não pedem código novo no `lume-ctl`, e os clientes da 2.1 (`usb/address`, `audio/output`, sinais `link-*`) entram como linhas novas. Testes: 4 de unidade e 6 de ponta a ponta com árvores falsas em `TestDir` (todos os blocos em menos de 1 s, versão desconhecida registrada uma vez, serviço parado e `state` deixado por processo morto, pedido a serviço parado em menos de 1 s com código 3 e sem criar pasta, pedido entregue em cada serviço, `watch` com mudança, evento e serviço subindo e parando em menos de 1 s); workspace (`--no-default-features`) 845 → 855 passando, 0 falha, 1 ignorado; clippy do `lume-ctl` sem aviso. `lume dev ctl <args>` com `tests/unit/test_dev_ctl.py` (ssh falso: aspas, código de saída, `watch` com `-tt`, recusa do outro console). Documentação: `docs/SERVICOS.md` seção 21 e `docs/wiki/pt/pt-Desenvolvimento.md`. O `Cargo.lock` mudou (só o pacote local, sem crate externo novo): o tarball de vendor ganha outro nome no próximo build (4.1).

## 3. Migração por grupo de serviços (D6)

Cada tarefa: escritor (shell ou Rust), leitores e cliente no mesmo merge; testes de contrato dos dois lados (a mesma linha de exemplo lida e escrita pelos dois); o `docs/SERVICOS.md` atualizado. Um canal que já segue o contrato só ganha a versão e os testes.

- [ ] 3.1 Ligação entre consoles: os sinais `link-*` de `/run/user/<uid>/lume/` (formato e versão declarados, D3), `usb/*` do `usb-gadget` e o `match` do `lume-power`. Verificação: suíte do `usb-gadget` e testes do `lume-run` e do `lume-link` com as linhas de exemplo do contrato; nenhum leitor à mão no teste do inventário.
- [ ] 3.2 Energia e sono: `power`/`power.state`, `powerctl.state` e `sleep/` no contrato (estado em `/run/lume/power/state` e `/run/lume/sleep/state`, os caminhos antigos mantidos como ligação simbólica até nenhum leitor depender deles). Verificação: `tests/unit/test_power_service.py`, a suíte do `lume-sleep` e os testes do `lume-core` (`power`, `powerstate`, `sleep`) verdes com as linhas do contrato.
- [ ] 3.3 Bluetooth e Wi-Fi: `bt/` e `net/` (os verbos e respostas de hoje viram `cmd` e `state` com versão). Verificação: `tests/net/test_btd.sh`, `tests/net/test_netd.sh` e os testes `bluetooth` e `wifi` do `lume-core`.
- [ ] 3.4 Cartão, relógio, áudio e progresso: `card/`, `clock/`, `audio/output` e `progress/`. Verificação: `tests/card/test_card.sh`, `tests/clock/*.sh`, `tests/audio/*.sh`, `tests/progress/test_progress.sh` e os testes do `lume-core`.

## 4. Build e prova

- [ ] 4.1 Build dos dois consoles com tudo mesclado (incluindo `lume-launcher-data` quando um texto mudar) e instalação; sem o usuário: `lume-ctl status` e `watch` nos dois consoles por ssh, o launcher parado sem processo novo (`ps`) e CPU zero em 30 s, tempo de boot dentro do ruído do build anterior, e o `lume-link` ligando pelo cabo como antes (se os dois consoles estiverem no cabo direto). Verificação: os números anotados aqui.
- [ ] 4.2 Uso normal com o usuário (J1): um jogo, a suspensão e o despertar, Wi-Fi ou Bluetooth se houver adaptador, a ligação entre consoles, e o `lume-ctl status`/`watch` acompanhando. Verificação: nenhum erro de versão desconhecida nem de canal ausente nos `events.log` dos dois consoles, e o usuário aprova.

## Workflow follow-up

- Arquivar a change depois da 4.2.
