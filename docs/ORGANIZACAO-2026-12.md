# Organização do código — levantamento de 2026-12 (lume-integration 0.1)

Levantamento **só de leitura** feito na branch `feature/launcher-adjustments` (commit `217115a9`),
depois das semanas da `lume-link`, da `launcher-adjustments` e das changes vizinhas. Nada de
código mudou. Tamanhos medidos com `wc -l`; cada item aponta o arquivo e as linhas. A ordem é por
valor: primeiro o que dá mais ganho com menos risco. A seleção recomendada para a 0.2 está no fim.

Legenda de tamanho do trabalho: **P** (pequeno, até meio dia), **M** (um a dois dias), **G** (mais
de dois dias ou várias worktrees).

## 1. Panorama de tamanhos

Arquivos acima de ~1000 linhas nas áreas pedidas (código de produção e testes):

| Arquivo | Linhas | Observação |
|---|---:|---|
| `lume/lume-ui/tests/ui.rs` | 5774 | 146 testes num arquivo só |
| `lume/lume-ui/src/app.rs` | 5620 | `impl App` de 858 a 5312 (~4450 linhas) |
| `lume/lume-run/tests/run.rs` | 2787 | 66 testes; a parte de ligação começa por volta da 1700 |
| `tests/unit/test_lume_input.py` | 2656 | 116 testes |
| `tests/unit/test_power_service.py` | 2392 | 104 testes, por seções |
| `lume/lume-run/src/main.rs` | 2157 | `impl Run` de 384 a 2080 |
| `lume/lume-ui/src/app/wifi_panel.rs` | 1767 | painel + teclado de senha |
| `aports/lume-power/files/usr/bin/lume-power` | 1713 | serviço de energia em shell |
| `lume/lume-core/src/wifi.rs` | 1543 | cliente + backend falso + testes |
| `src/lume_tool/tuning.py` | 1538 | A/B de tuning + comparação de cores |
| `aports/lume-usb/files/usr/libexec/lume/usb-gadget` | 1532 | gadget, rede, SSH, ligação, console-host, sondas |
| `lume/lume-run/src/linkrun.rs` | 1522 | código 1–926, testes 927–1522 |
| `tests/unit/test_push.py` | 1563 | |
| `lume/lume-ui/src/bt.rs` | 1452 | painel Bluetooth, carregado por `#[path]` em `app.rs` |
| `tests/unit/test_lume_bootsel.py` | 1412 | |
| `lume/lume-core/src/bluetooth.rs` | 1310 | cliente + backend falso + testes |
| `src/lume_tool/push.py` | 1209 | `push()` sozinha tem ~210 linhas (990–1198) |
| `aports/lume-core/files/usr/libexec/lume/logd` | 1189 | |
| `src/lume_tool/glibc_base.py` | 1151 | |
| `lume/lume-core/src/progress.rs` | 1109 | |
| `lume/lume-core/src/link.rs` | 1096 | formato congelado, bem organizado |
| `tests/usb/test_usb_gadget.sh` | 1088 | |
| `lume/lume-ui/src/system.rs` | 1087 | |
| `lume/lume-link/src/node.rs` | 1073 | seções limpas, sem testes internos |
| `lume/lume-ui/tests/bt.rs` | 1068 | |
| `aports/lume-net/files/usr/libexec/lume/btd` | 1008 | duplica metade do `netd` |
| `lume/lume-core/src/powerconf.rs` | 1002 | |
| `aports/lume-net/files/usr/libexec/lume/netd` | 945 | |

Totais: `lume/` 60 083 linhas de Rust; `src/lume_tool/` 28 974 linhas de Python.

## 2. Itens, por valor

### 2.1 Pasta de execução e caminhos dos canais repetidos à mão (Rust) — **alto valor, risco baixo, P**

**Problema.** A expressão
`std::env::var_os("LUME_RUN").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/run/lume"))`
aparece 11 vezes no `lume-core` e de novo fora dele:

- `lume/lume-core/src/power.rs:95`, `powerstate.rs:257`, `progress.rs:58`, `events.rs:10`,
  `clock.rs:78`, `cardreq.rs:99`, `bluetooth.rs:490`, `wifi.rs:669`, `link.rs:554` e `link.rs:651`;
- `lume/lume-ui/src/app.rs:958` (o `usb/address`, lido à mão em `app.rs:2867-2870`);
- `lume/lume-run/src/main.rs:411` e `lume/lume-run/src/gameenv.rs:167` (`env_path("LUME_RUN", …)`).

O `lume_core::paths` (`lume/lume-core/src/paths.rs`) tem `storage()`, `share()`, `catalog()`,
`runtime()`, mas não tem `/run/lume`. Outras cópias da mesma ideia: `paths::runtime()` é refeito em
`lume-run/src/main.rs:386-389`; `env_path("LUME_STORAGE", "/storage")` em `main.rs:372` e `453`
repete `paths::storage()`; `LUME_INFO`/`libretro-info` aparece em `main.rs:463`, `532`, `859` e
`lume-ui/src/app.rs:959`; `/usr/share/lume/power` fixo em `app.rs:951` (em vez de
`paths::share().join("power")`); `/run/lume/audio/output` fixo em `lume-ui/src/system.rs:247` e
`/run/lume/input.sock` em `lume-ui/src/input.rs:398` e `lume-run/src/main.rs:409`.

**Proposta.** Em `lume/lume-core/src/paths.rs`: `run()` (`$LUME_RUN` ou `/run/lume`),
`service_dir(name)` (`run().join(name)`), `info_dir()` (`$LUME_INFO`), `input_sock()`. Todos os
`*_path()`/`request_dir()` dos clientes passam a chamar `paths::service_dir(..)`; o `lume-run` e o
`lume-ui` usam `paths::*` em vez de `env_path`. Isso é exatamente o ponto único que a 2.1 precisa
para o teste do inventário ("nenhum programa Rust nomeia um caminho do inventário fora dos
clientes").

**Risco.** Baixo: mesma variável e mesmo padrão; os testes que mudam `LUME_RUN` continuam valendo.
Cobertura: `cargo test -p lume-core` (power, powerstate, progress, clock, cardreq, bluetooth,
wifi, link), `lume-run/tests/run.rs`, `lume-ui/tests/ui.rs` (teste do endereço USB em
`ui.rs:1739-1765`).

### 2.2 Cliente de pasta de pedidos duplicado: `bluetooth.rs` e `wifi.rs` — **alto valor, risco baixo, P**

**Problema.** O mecanismo `req.<id>` / `reply.<id>` está copiado quase linha a linha:
`lume/lume-core/src/bluetooth.rs:486-597` e `lume/lume-core/src/wifi.rs:665-773` (`request_dir`,
`NEXT_ID` + `next_id`, `write_request` com temporário 0600 e rename, o laço de `call` com prazo e
retirada do pedido, `ok`). Só mudam o tipo de erro e o `Secret` do Wi-Fi.

**Proposta.** Módulo novo `lume/lume-core/src/reqdir.rs`: `struct ReqDir { dir, poll }` com
`call(body: &[u8], timeout) -> Result<String, ReqDirError>` (`NoService`, `Timeout`, `Io`) e
`read(name)`. `bluetooth::Client` e `wifi::Client` ficam só com os verbos e o mapeamento de erros.
Os backends falsos (`bluetooth.rs:661-1013`, `wifi.rs:838-1131`) podem ir para
`bluetooth/fake.rs` e `wifi/fake.rs` no mesmo passo, o que deixa os dois arquivos abaixo de 1000
linhas.

**Risco.** Baixo: o formato no disco não muda. Cobertura: testes `bluetooth` e `wifi` do
`lume-core` (incluindo os que imitam o helper com `.r{id}` → `reply.{id}`, `bluetooth.rs:1108`,
`wifi.rs:1254`), `tests/net/test_btd.sh`, `tests/net/test_netd.sh`, `lume-ui/tests/bt.rs`.

### 2.3 Escrita atômica de estado em RAM feita à mão (Rust) — **alto valor, risco baixo, P**

**Problema.** `lume_core::atomic::write` (`lume/lume-core/src/atomic.rs:15-36`) foi feito para o
cartão (fsync do arquivo e da pasta). Para arquivos de `/run` cada módulo refez o temporário +
rename do seu jeito:

- `lume/lume-run/src/linkrun.rs:495-499` (`write_cable`, temporário `link-cable.tmp` fixo, sem
  limpar em erro);
- `lume/lume-ui/src/system.rs:473`, `lume/lume-ui/src/app/shots_panel.rs:121`;
- `lume/lume-menu/src/main.rs:84`;
- `lume/lume-core/src/loading.rs:666`, `progress.rs:315`, `powerconf.rs:576`;
- os pedidos de `bluetooth.rs:527-540` e `wifi.rs:718-731` (cobertos pelo item 2.2).

Ao mesmo tempo `linkcall::ask_search` (`linkcall.rs:270-272`) e `linkrun::write_notice`
(`linkrun.rs:917-919`) usam o `atomic::write` com fsync para arquivos em RAM.

**Proposta.** Em `atomic.rs`: `replace(path, data, mode)` (temporário único com pid, rename, sem
fsync, limpeza em erro) para `/run`, e `write` continua para o cartão. Os pontos acima passam a
usar um ou outro conforme o lugar. É a base do "estado inteiro e atômico" da 1.2.

**Risco.** Baixo. Cobertura: `atomic` do `lume-core`, `linkrun` (`write_cable`,
`linkrun.rs:1276-1281` confere que o `.tmp` não fica), `shots`, `progress`, `loading`.

### 2.4 Sinais de jogo em `/run/user/<uid>/lume/` espalhados — **alto valor para a 2.1/3.1, risco baixo, P**

**Problema.** Os nomes e formatos de `link-auto`, `link-want`, `link-cable`, `link-search` e
`link-notice` só existem como constantes do `lume-run` e literais em outros componentes:

- `lume-run/src/linkrun.rs:429` (`AUTO_FLAG`), `472` (`CABLE_FILE`), `793` (`WANT_FLAG`),
  `875` (`NOTICE_FILE`); `lume-run/src/linkcall.rs:30` (`SEARCH_FLAG`);
- `lume-ui/src/app/link_panel.rs:358` lê `"link-notice"` como literal, sem a constante;
- `usb-gadget:705` (`LINK_AUTO=/run/user/1000/lume/link-auto`) e `usb-gadget:857`
  (`LINK_SEARCH`), com o uid 1000 fixo;
- a regra "o arquivo tem o pid de um processo vivo" existe em Rust (`linkrun.rs:801-805`,
  `link_wanted`) e em shell (`usb-gadget:790` e `860`).

Também `hud`: o comentário de `lume-run/src/hud.rs:430` diz `/run/lume/hud`, mas o arquivo real é
`$XDG_RUNTIME_DIR/lume/hud` (`lume-run/src/main.rs:1460-1461`) — um caso de documentação que já
divergiu do código, o que o inventário da 1.1 precisa pegar.

**Proposta.** Módulo `lume/lume-core/src/signals.rs` com as constantes, `read_pid_flag(path)`
(pid vivo, com o tratamento de `EPERM` de hoje), `write_pid_flag`, `cable_line`/`write_cable` e
`read_notice`/`write_notice`. O `lume-run` e o `lume-ui` passam a usá-lo; o `usb-gadget` só ganha
um comentário apontando o módulo (o formato não muda). Corrigir o comentário de `hud.rs:430`.

**Risco.** Baixo (mesmos nomes e formatos). Cobertura: testes de `linkrun.rs` (1367-1372,
1276-1281, 1016), `linkcall.rs:449-451`, `lume-ui/tests/link.rs:808`, `tests/usb/test_usb_gadget.sh`.

### 2.5 Funções de shell repetidas entre serviços (`btd`/`netd`, `uptime_cs`, FIFO, escrita atômica) — **alto valor, risco médio, M**

**Problema.**

1. **`btd` e `netd`** repetem o servidor da pasta de pedidos: `parse_fields`
   (`btd:97-121`, `netd:117-138`, só mudam os campos), `check_file` (`btd:145-161`,
   `netd:157-173`, idênticos salvo o nome das variáveis), `reply` (`btd:862-868`, `netd:807-813`),
   o esqueleto de `req_handle` (`btd:871-918`, `netd:816-865`) e `req_run` (`btd:980-995`,
   `netd:920-936`). São ~120 linhas em cada um.
2. **`uptime_cs` em quatro versões**: `lib.sh:39-43` (→ `LUME_UP`), `usb-gadget:1339-1343`
   (→ `USB_UP`), `lume-power:1597-1601` (`pw_uptime` → `PW_UP`) e `logd:244-251` (outra
   assinatura, → `CS`). O `usb-gadget` faz `. lib.sh` (linha 87) e **redefine** `uptime_cs` com outra
   variável de saída: qualquer função do `lib.sh` que dependa de `LUME_UP` (`progress`, a espera de
   `inotifyd` em `lib.sh:224-230`) receberia um valor velho se um dia for chamada do `usb-gadget`.
   Hoje não é (conferido com `rg`), então é uma armadilha, não um defeito ativo.
3. **FIFO própria lida com `read -t`**: `lume-power:1603-1609` (`pw_open_fifo`) e
   `usb-gadget:1350-1356` (`usb_open_fifo`) + `usb_wait`.
4. **Estado em RAM gravado com `printf > tmp && mv`**: `lume-power:1110-1113`, `1316`, `1357`,
   `1688`; `card-event:36`, `42`, `144`, `158`; `card2:62`; `lume-sleep:168`, `300`;
   `clock-request:39-40`. O `lib.sh` só tem `atomic_copy` (com fsync, para o cartão, `lib.sh:10-19`).

**Proposta.** No pacote `lume-core` (`aports/lume-core/files/usr/libexec/lume/`):

- `reqdir.sh` novo: `reqdir_init <dir> <work> <group>`, `reqdir_take <dir> <work> <name> <user>
  <max>` (valida o nome, move para a pasta de trabalho, `check_file`), `reqdir_reply <id> <text>`,
  e um `parse_kv` que preenche `F_<CAMPO>` a partir de uma lista de campos aceitos. O `btd` e o
  `netd` ficam só com os verbos.
- no `lib.sh`: `uptime_cs` com a variável de saída como argumento opcional (padrão `LUME_UP`),
  `run_write <path> <text> [group] [mode]` (temporário + `mv`, sem fsync), `fifo_open <path>
  <mode> <group> <fd>`. O `usb-gadget`, o `lume-power` e o `logd` deixam de ter cópias próprias.
- traduzir os comentários em português do `lib.sh` (linhas 1-36) ao tocá-lo, como manda a regra.

**Risco.** Médio: busybox `ash`, sem tipos; o custo por chamada importa no `logd` (orçamento de 1%
de um núcleo, `logd:240-241`) — manter tudo em builtins. Cobertura boa: `tests/net/test_btd.sh`,
`tests/net/test_netd.sh`, `tests/usb/test_usb_gadget.sh`, `tests/unit/test_power_service.py`,
`tests/logs/test_logs.sh`, `tests/card/test_card.sh`, `tests/card/test_card2.sh`,
`tests/sleep/test_sleep.sh`, `tests/clock/*.sh`, `tests/progress/test_progress.sh`. Os testes que
leem o texto dos scripts (por exemplo `tests/unit/test_usb_service.py:72-73`) podem precisar seguir
o código movido.

### 2.6 Duplicações de texto e de leitura do estado do `lume-link` — **médio valor, risco baixo, P**

**Problema.**

- "O nome do outro console" é calculado em quatro lugares: `lume-ui/src/app/link_panel.rs:270-278`,
  `lume-run/src/linkcall.rs:105-107`, `lume-run/src/linkrun.rs:731-733` (`Watch::observe`) e,
  com o texto de reserva "console"/"consola" fixo no código (fora do `gametext`),
  `linkrun.rs:701-707` e de novo `linkrun.rs:759-764`.
- Envio sem bloquear para FIFO repetido: `lume-core/src/power.rs:100-104` e
  `lume-core/src/link.rs:656-662` (mesmo `O_NONBLOCK` + `write_all`).
- Embrulhos sem conteúdo: `linkrun::cmd_path` e `linkrun::send` (`linkrun.rs:413-422`) só chamam
  `lume_core::link`; o `lume-ui` tem o seu `link_send` (`link_panel.rs:310-318`).
- O `lume-run` lê o `link/state` em pontos diferentes do mesmo segundo (`main.rs:498`, `547`, e no
  `call_tick`/`auto_tick`).

**Proposta.** `LinkState::other_model(n: Option<u8>)` em `lume-core/src/link.rs`; o texto de reserva
vira uma chave do `lume_core::gametext` (`Text::TheConsole`); `lume_core::fifo::send_line(path,
line)` usado por `power` e `link`; tirar `linkrun::cmd_path`/`send` e chamar `lume_core::link`
direto.

**Risco.** Baixo; atenção para não mudar texto de tela (a 0.3 proíbe). Cobertura:
`lume-ui/tests/link.rs` (textos nas três línguas, 641 e 820), testes de `linkrun`/`linkcall`,
`lume-core` `link` e `power`.

### 2.7 Hora local, eventos e slots com cópias divergentes — **médio valor, risco baixo, P**

**Problema.**

- `lume-run/src/events.rs:16-70` reimplementa `lume_core::events` (`lume-core/src/events.rs:14-41`):
  o mesmo `now()` e a mesma gravação em `logs/events.pending`, só com a pasta como parâmetro e a
  categoria fixa `game`.
- `localtime_r` com `libc::tm` aparece em sete lugares: `lume-ui/src/app.rs:266-275`,
  `lume-run/src/slots.rs:76-89`, `lume-run/src/events.rs:21-36`, `lume-run/src/main.rs:313-326`,
  `lume-core/src/events.rs:14-29`, `lume-core/src/states.rs:223-226`,
  `lume-core/src/savecopy.rs:281`.
- **Divergência real:** o nome do slot de um arquivo de estado é calculado por
  `lume-run/src/states.rs:13-21` (`slot_of`: aceita zeros à esquerda e até 3 dígitos, "007" → "7")
  e por `lume-core/src/states.rs:91-121` (`key_of`: só número canônico, até 9 dígitos). Um arquivo
  `Jogo.state010` seria registrado pelo `lume-run` como slot `10` e ignorado pelo launcher.

**Proposta.** `lume_core::events::append_in(dir, category, ok, detail)` e o `lume-run` usa ele;
`lume_core::time` (`local_tm(epoch)`, `iso_now()`, `day_time`, `time_of_day`); `lume-run/src/states.rs`
passa a usar `lume_core::states::key_of` (tornado público). Como a unificação do slot pode mudar o
que o `lume-index --touch` recebe num caso raro, ela entra com um teste novo dos dois lados e fica
registrada no commit; se o usuário preferir "sem mudar comportamento" estrito, só documentar a
divergência e deixar para uma tarefa à parte.

**Risco.** Baixo (eventos e hora); baixo-médio (slots). Cobertura: `lume-run/src/events.rs:88-113`,
`lume-run/tests/run.rs`, `lume-core` `states`, `savecopy`, `lume-ui/tests/ui.rs` (slots).

### 2.8 `lume-run/src/main.rs` — `impl Run` de ~1700 linhas — **alto valor, risco médio, M**

**Problema.** `main.rs` (2157) concentra o laço do jogo e toda a orquestração da ligação:
`link_session` … `call_end` ocupam `main.rs:426-1006` (~580 linhas, cinco tarefas da `lume-link`:
6.1, 5.3/5.4, 5.5, 5.7, 5.8, 8.3, P-150); `run_game` sozinho tem ~400 linhas (`1046-1443`); o menu,
a barra, os slots e a foto ficam em `1459-2027`. O catálogo é carregado até cinco vezes por jogo
(`main.rs:448`, `530`, `537`, `800`, `859`).

**Proposta.** Dividir o `impl Run` em arquivos por assunto, como o `lume-ui` já faz com `app/*.rs`:

- `lume-run/src/run/link.rs`: `link_session`, `no_game_refused`, `link_standby`, `auto_offer_of`,
  `auto_way_of`, `link_end`, `link_busy`, `auto_tick`, `link_rules_tick`, `join_*`, `relink_*`
  (426-791);
- `lume-run/src/run/call.rs`: `call_game_of` … `call_end` (792-1005);
- `lume-run/src/run/overlay.rs`: `hud_*`, `bar_text`, `level_line`, `server*`, `draw_menu`,
  `notice`, `open_sysmenu`/`close_sysmenu`, `screenshot`, `tick` (1459-1816);
- `lume-run/src/run/slots.rs` (ou junto ao `slots.rs` atual): `queue_state`, `slot_step`,
  `slot_work` (1599-1678);
- `main.rs` fica com `Run::from_env`, `run_ui`, `run_game`, `on_message`, `menu_effect`, `main`.
- O catálogo é lido uma vez por jogo e guardado em `Run` (um `Option<Catalog>` da partida).

**Risco.** Médio: código com muito estado compartilhado (`Overlay`, `Run`), mas a divisão é só de
`impl` em módulos (`pub(super)`), sem mudar lógica. Cobertura forte: `lume-run/tests/run.rs` (66
testes de ponta a ponta com RetroArch e `lume-link` falsos), testes de `linkrun`/`linkcall`. Fazer
depois dos itens 2.1, 2.4 e 2.6, que já tiram parte do código daqui.

### 2.9 `lume-run/src/linkrun.rs` — **médio valor, risco baixo, P**

**Problema.** 1522 linhas, das quais ~595 de testes (`927-1522`). O código mistura o plano da
partida (`plan`, `apply`, `options_*`, 264-375), o RetroArch em rede (`connect_command`, `Join`,
166-242), a ligação automática (`AutoLink`, `AutoFlag`, 424-622), a cópia do slot (`keep_slot`,
`restore_*`, 633-687), os avisos (`*_notice`, 689-785), o modo desempenho (`MatchPower`, 849-864) e
o P-150 (866-926). Código morto: `#[allow(dead_code)]` em `linkrun.rs:103`, `134`, `146` e `157`;
`ask_host`/`HOST_COMMAND` já são usados (`main.rs:612`, `936`), então o `allow` está velho;
`HostWay`/`host_way` só são usados pelo teste `linkrun.rs:1507-1509`.

**Proposta.** `lume-run/src/link/` com `plan.rs` (plano, opções, P-150), `netplay.rs` (comandos ao
RetroArch, `Join`), `auto.rs` (`AutoLink`, `AutoFlag`, `MatchPower`, `Watch`), `slotkeep.rs`
(`keep_slot`/`restore_*`), `notices.rs`; os testes ficam junto de cada módulo. Apagar `HostWay` e
`host_way` (ou passá-los para `#[cfg(test)]`) e tirar os `allow(dead_code)` velhos. As constantes
dos sinais saem para o `lume_core::signals` (item 2.4).

**Risco.** Baixo: funções puras, testadas. Cobertura: testes de `linkrun.rs` e `run.rs`.

### 2.10 `lume-ui/src/app.rs` — `impl App` de ~4450 linhas — **alto valor, risco médio, G**

**Problema.** `app.rs` tem 5620 linhas, apesar de já existirem `app/about_panel.rs`,
`app/link_panel.rs`, `app/shots_panel.rs` e `app/wifi_panel.rs`. Grupos que ainda moram nele:

- Configurações: `set_rows`, `panel_rows`, `choose`, `adjust`, `settings_input`, `set_row_texts`
  (2610-2700, 2823-2985, 3028-3118, 4709-4756) e `draw_settings` com ~516 linhas (`4757-5273`);
- Cartão: `CardPanel` (294-378) e `read_card` … `request_at_boot` (1653-1770);
- Energia: `Energy`/`EnergyLine` (380-492) e `energy_*` (1505-1590);
- Relógio: `TimeEdit` (199-281) e `time_input`, `request_time`, `poll_time`, `clock_text`,
  `draw_clock` (3119-3217);
- Grade, busca e teclado: `grid_input` (2035-2095), `draw_grid` (3773-3916), `draw_search_bar`,
  `draw_keyboard` (3917-3998);
- Menu do jogo e folha: `menu_rows`, `cycle*`, `slot_*` (2116-2373), `overlay_input` (2378-2511),
  `draw_sheet` (4027-4173), `draw_overlay` (4206-4284), `draw_slots` (4468-4654);
- Funções de desenho soltas: `triangle`, `dashed_frame`, `text_arrows`, `wrap`, `back_icon`,
  `cubic_bezier`, ícones (5350-5620), usadas também por `wifi_panel.rs:23`;
- `handle` sozinho tem ~275 linhas (1215-1490).

O painel Bluetooth fica em `lume-ui/src/bt.rs` e entra por `#[path = "bt.rs"] pub mod bt;`
(`app.rs:29-31`), fora do padrão `app/*_panel.rs` dos outros painéis.

**Proposta.** Seguir o padrão existente (`impl<S: SystemAdapter> App<S>` em arquivos de `app/`):
`app/settings_panel.rs`, `app/card_panel.rs`, `app/energy_panel.rs`, `app/time_panel.rs`,
`app/grid.rs` (grade, busca, teclado), `app/game_menu.rs` (menu do jogo, folha, slots),
`app/dock.rs`, `app/draw_util.rs` (funções soltas); mover `src/bt.rs` para
`src/app/bt_panel.rs` mantendo `pub mod bt` como reexportação, para os testes
(`lume-ui/tests/bt.rs:104` usa `lume_ui::app::bt::Panel`) não mudarem. Fazer em duas ou três
worktrees por grupo, porque o `app.rs` é o arquivo que mais muda na branch.

**Risco.** Médio: arquivo muito mexido pelas changes ativas (`launcher-adjustments`), conflito de
merge provável; a divisão é mecânica (mover `fn` entre blocos `impl`), mas toca a visibilidade de
campos privados de `App`. Cobertura forte: `lume-ui/tests/ui.rs` (146 testes, inclusive as réguas
do protótipo), `link.rs`, `bt.rs`, `shots.rs`. Texto de tela e medidas não mudam.

### 2.11 Testes do `lume-ui` e do `lume-run`: harness copiado e arquivos gigantes — **médio valor, risco baixo, M**

**Problema.** Cada arquivo de teste do `lume-ui` tem seu próprio `repo()`, `Card`, `card()`,
`app()`, `press()`, `draw()`/`drawn()` e `text()`/`at()`: `tests/ui.rs:32-91` e `2946`,
`tests/link.rs:23-113` e `159-166`, `tests/bt.rs:21-70` e `118-133`, `tests/shots.rs:19-116`. O
caminho do catálogo do repositório
(`aports/lume-games/files/usr/share/lume/systems.json`) está escrito em 15 arquivos de `lume/`
(testes e módulos `#[cfg(test)]`). `tests/ui.rs` tem 146 testes em 5774 linhas;
`lume-run/tests/run.rs` tem 66 testes em 2787 linhas, com a ligação a partir da ~1700.

**Proposta.** `lume/lume-ui/tests/common/mod.rs` com o harness; um binário de teste só com módulos
(`tests/ui/main.rs` + `tests/ui/{grid,settings,card,energy,slots,search,…}.rs`), para não multiplicar
o tempo de link de um binário por arquivo; o mesmo no `lume-run` (`tests/run/main.rs`,
`tests/run/{game,menu,link}.rs`). No `lume-core`, `testdir::repo_catalog()` e
`testdir::repo_share()` substituem o caminho repetido.

**Risco.** Baixo: nenhum teste muda de comportamento, só de lugar (exatamente o que a 0.3 permite).
Verificação: a contagem de testes antes e depois igual (`cargo test -- --list`).

### 2.12 `usb-gadget` (1532 linhas, oito responsabilidades) — **médio valor, risco médio, M**

**Problema.** Um script faz: o gadget e o MTP (`98-166`, `222-270`), a opção USB/SSH (`167-327`),
o `lume-link` (`328-359`), o papel de host (`360-418`), o console-host (`419-687`), a ligação
automática e as sondas (`688-848`), a busca do menu (`849-880`), o laço de observação
(`909-1329`), o tempo e a FIFO (`1329-1423`) e os comandos (`1423-1525`). A regra do endereço
(`addr_pair`, `98-111`) é a **única** fonte da conta serial → /30 (o PC deduz o endereço do
console do seu próprio, `src/lume_tool/push.py:145-160`); isso está certo e deve continuar assim.

**Proposta.** Dividir em arquivos de função carregados pelo principal, no mesmo pacote
(`/usr/libexec/lume/usb/`): `gadget.sh` (gadget, MTP, rede, SSH), `link.sh` (`lume-link`, host,
console-host, sondas, busca), `watch.sh` (laço). O `usb-gadget` fica com o ambiente, o
`case "$1"` e os `.`; o uso de `uptime_cs`/FIFO do `lib.sh` vem do item 2.5.

**Risco.** Médio: o serviço que liga a rede e o SSH do cabo (um erro deixa o console sem acesso por
USB); o custo de carregar mais arquivos no início é desprezível (uma vez, no `run`). Cobertura:
`tests/usb/test_usb_gadget.sh` (1088 linhas), `tests/unit/test_usb_service.py`; prova no aparelho
pela 4.1.

### 2.13 `lume-power` (1713 linhas) — **médio valor, risco médio, M**

**Problema.** O serviço junta perfis, controlador, prioridade, agendamento
(`456-711`, ~255 linhas), sysfs, registros, cenários, bateria (`1269-1324`), proteção de carga
(`1325-1593`, ~270 linhas) e o laço. Já existe `power-profiles.sh` (677) ao lado.

**Proposta.** `aports/lume-power/files/usr/libexec/lume/power-sched.sh` (seção de agendamento) e
`power-charge.sh` (proteção de carga), carregados pelo `lume-power`; `pw_uptime` e
`pw_open_fifo` saem para o `lib.sh` (item 2.5).

**Risco.** Médio (serviço do boot, desligamento por bateria). Cobertura muito boa:
`tests/unit/test_power_service.py` (104 testes) e `tests/unit/test_power_profiles.py`.

### 2.14 `lume-link/src/node.rs` (1073 linhas) — **valor baixo, risco baixo, P**

**Problema.** Tamanho no limite, mas as seções já são claras: envio (218-244), estado (245-275),
laço (276-400), centro (401-847), membro (848-1073). Os testes estão fora (`tests/session.rs`).

**Proposta.** Se o usuário quiser, `node/center.rs` e `node/member.rs` como blocos `impl Node`.
Não é urgente.

**Risco.** Baixo; cobertura `lume-link/tests/session.rs` (27 testes).

### 2.15 Python do PC — **valor baixo a médio, risco baixo, M**

**Problema.**

- `tests/device/link_match.py` (716) reimplementa regras do `lume-run`: `match_port`
  (`link_match.py:126-133`) é o `linkrun::cable_port` (`linkrun.rs:480-486`) com outra reserva
  (erro em vez de 56400), e `options_text` (`link_match.py:136-140`) é o `linkrun::options_text`
  (`linkrun.rs:366`). `tests/device/link_suite.py:166-189` (`link_core`, `link_systems`) refaz
  consultas de catálogo que caberiam em `src/lume_tool/catalog.py` (que já tem `link_modes`,
  `default_core`, `core_refs`, `catalog.py:340-401`). A classe `Console` de `link_match.py`
  (250-469) é o maior bloco.
- `src/lume_tool/tuning.py` (1538) junta o A/B de variantes e a comparação de cores da tarefa 10.2
  (`465-535` e `1195-1538`, ~410 linhas).
- `src/lume_tool/push.py` (1209): `push()` tem ~210 linhas (`990-1198`).
- `tests/unit/test_power_service.py` (2392) e `tests/unit/test_lume_input.py` (2656) são grandes,
  mas já organizados por seção com auxiliares compartilhados (`test_power_service.py:36-253`).

**Proposta.** `catalog.link_port(mode)` e `catalog.link_core(cat, system)` em
`src/lume_tool/catalog.py`, usados por `link_match.py` e `link_suite.py`, com um teste que confere
a mesma porta que o Rust para cada modo do catálogo; `src/lume_tool/tuning_cores.py` com a parte
da 10.2; `push.py` dividido em etapas (`_plan`, `_copy`, `_reboot_and_verify`) sem mudar a
interface. Os dois testes Python grandes podem virar pacotes (`tests/unit/power/` com
`conftest.py`), mas isso é opcional.

**Risco.** Baixo; cobertura `tests/unit/test_link_match.py`, `test_link_suite.py`,
`test_tuning.py`, `test_tuning_winners.py`, `test_push.py`, `test_catalog.py`.

## 3. Duplicação por mecanismo (resumo para a 2.1)

| Mecanismo | Onde se repete | Ajudante proposto |
|---|---|---|
| Pasta `/run/lume` e caminhos dos serviços | 11 vezes no `lume-core`, `lume-ui/app.rs:958`, `lume-run/main.rs:411`, `gameenv.rs:167` | `lume_core::paths::{run, service_dir, info_dir, input_sock}` |
| Estado em RAM gravado inteiro | `linkrun.rs:495`, `system.rs:473`, `shots_panel.rs:121`, `lume-menu/main.rs:84`, `loading.rs:666`, `progress.rs:315`, `powerconf.rs:576`; shell em 10 lugares (item 2.5) | `lume_core::atomic::replace`; `run_write` no `lib.sh` |
| Pedido por pasta `req.<id>`/`reply.<id>` | `bluetooth.rs:486-597`, `wifi.rs:665-773`; servidor em `btd`/`netd` | `lume_core::reqdir`; `reqdir.sh` |
| Pedido por FIFO sem bloquear | `power.rs:100-104`, `link.rs:656-662`; leitura com `read -t` em `lume-power:1603` e `usb-gadget:1350` | `lume_core::fifo::send_line`; `fifo_open` no `lib.sh` |
| Sinais de jogo (`link-*`) | `linkrun.rs`, `linkcall.rs`, `link_panel.rs:358`, `usb-gadget:705`, `857` | `lume_core::signals` |
| Endereço do cabo | só `usb-gadget:98-111` (fonte única) e leitura em `app.rs:2867-2870` | cliente `lume_core::usb::address()` na 2.1 |
| Catálogo | 5 leituras por jogo no `lume-run`; modos de ligação refeitos em Python (`link_match.py`, `link_suite.py`) | catálogo guardado em `Run`; `catalog.py` com `link_port`/`link_core` |
| Textos e avisos | nome do outro console em 4 lugares; "console"/"consola" fixo em `linkrun.rs:701-707`, `759-764` | `LinkState::other_model`; chave no `gametext` |
| Hora local e eventos | `localtime_r` em 7 lugares; `lume-run/events.rs` copia `lume_core::events` | `lume_core::time`; `events::append_in` |

## 4. Seleção recomendada para a 0.2

Para a 0.3 (sem mudar comportamento, cada grupo numa worktree):

1. **Ajudantes do `lume-core` que preparam a 2.1** — itens 2.1, 2.2, 2.3, 2.4, 2.6 e a parte de
   eventos e hora do 2.7 (P cada; juntos ~M). Maior ganho, risco baixo, testes já cobrem.
2. **`linkrun.rs` em módulos e código morto fora** — item 2.9 (P).
3. **`lume-run/main.rs` em módulos** — item 2.8 (M), depois do grupo 1.
4. **Ajudantes de shell** — item 2.5 (M): `reqdir.sh` para `btd`/`netd`, `uptime_cs`, `run_write`
   e `fifo_open` no `lib.sh`.
5. **Harness comum dos testes do `lume-ui` e do `lume-run`** — item 2.11 (M).

Deixar para depois (ou para uma change própria), salvo pedido do usuário:

- `app.rs` do `lume-ui` em painéis (item 2.10, G): alto valor, mas é o arquivo mais mexido pela
  `launcher-adjustments` ativa; melhor numa janela sem outras worktrees abertas nele.
- `usb-gadget` e `lume-power` em arquivos (itens 2.12 e 2.13, M): serviços críticos do boot e do
  cabo; ganham mais depois do item 2.5.
- `node.rs`, Python do PC e testes Python grandes (itens 2.14 e 2.15).
- A unificação do nome do slot (item 2.7, `states.rs`), que pode mudar um caso raro de
  comportamento: decidir à parte.
