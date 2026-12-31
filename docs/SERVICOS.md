# Serviços e canais entre componentes (inventário)

Inventário de todo canal pelo qual um componente do sistema fala com outro no console: arquivos de
estado, FIFOs, sockets, pastas de pedidos e sinais de jogo, em `/run/lume/` e em
`/run/user/<uid>/lume/` (o uid do usuário `game` é 1000). Change `lume-integration`, tarefa 1.1.
Levantado **do código** (não das docs) em 2026-12-21; o método, repetível, está no fim.

As seções 1 a 18 são o inventário. O contrato comum (`/run/lume/<serviço>/state` e `cmd`, versão,
cliente no `lume-core`) está congelado na seção 19 (tarefa 1.2) e as migrações vêm pelo grupo 3; até
lá cada canal está **como é hoje**. As tabelas dizem o que existe, não o que deveria existir. A seção
20 traz as decisões para os itens da seção 17, aprovadas pelo usuário, e a seção 21 o `lume-ctl`, o comando
que mostra o estado de cada serviço, segue os eventos e manda pedidos.

## Como ler

- **Escreve / Lê:** o componente e, quando muda, a função ou o arquivo. `lume-core` é a biblioteca Rust
  (`lume/lume-core/src/`), compartilhada por `lume-ui`, `lume-run`, `lume-menu` e `lume-link`.
  "PC" é uma ferramenta do `lume` no PC que age no console por ssh (`src/lume_tool/`).
- **Versão:** "não tem" quer dizer que o formato não carrega número de versão (a maioria); onde há,
  vem escrita (`v`, `v=1`).
- **Existe quando:** quando o caminho aparece e some. Tudo aqui é RAM (`/run` é tmpfs): nada
  sobrevive ao reboot.
- **Dono:** `/run/lume/` é do root; `game` escreve só onde a tabela diz (pastas `root:game`).
  `/run/user/1000/lume/` é do usuário `game` (a sessão a cria com `0700`), e o root a lê onde a
  tabela diz.
- Variável entre parênteses é a que move o caminho nos testes (`LUME_RUN` move toda a árvore).
- Cada formato tem uma linha de exemplo, copiada do código ou do teste que a congela.

## Resumo

| # | Serviço | Pasta ou caminho | Canais |
|---|---|---|---|
| 1 | Energia (`lume-power`, `lume-powerctl`) | `/run/lume/power/`, `powerctl/`, `power.*`, `powerctl.*`, `powersched.saved` | 13 |
| 2 | Sono (`lume-sleep`) | `/run/lume/sleep/`, `sleep.*` | 12 |
| 3 | Entrada (`lume-input`) | `/run/lume/input.sock` | 1 |
| 4 | Áudio (`jack`, `btaudio`) | `/run/lume/audio/state`, `audio-work/` | 4 |
| 5 | Ligação entre consoles (`usb-gadget`, `lume-link`) | `/run/lume/usb/`, `/run/lume/link/` | 11 |
| 6 | Sinais de jogo (`lume-run`, os cores, `usb-gadget`) | `/run/user/1000/lume/link-*` e vizinhos | 8 |
| 7 | Bluetooth (`lume-btd`) | `/run/lume/bt/` (`state`, `cmd`) | 3 |
| 8 | Wi-Fi (`lume-netd`, `ssh-wifi`) | `/run/lume/net/`, `/run/lume/ssh-wifi/` (`state`, `cmd`), `ssh-wifi.*` | 10 |
| 9 | Cartão (`lume-card`, `card2`) | `/run/lume/card/{state,cmd}`, `card-work/` | 5 |
| 10 | Relógio (`lume-clock`) | `/run/lume/clock/{state,cmd}` | 2 |
| 11 | Progresso das telas de carregamento | `/run/lume/progress/` | 1 |
| 12 | Logs e diagnóstico (`lume-logd`, `logs.sh`) | `/run/lume/logs/`, `hwsummary`, `bootlog` | 8 |
| 13 | Pasta de execução do launcher e do `lume-run`; o launcher como serviço | `/run/user/1000/lume/`, `/run/lume/ui/{state,cmd}` | 10 |
| 14 | Saves e home dos ports | `/run/lume/*.dirty`, `/run/user/1000/lume/porthome.*` | 10 |
| 15 | Ferramentas do PC e autoteste | `/run/lume/{retroarch-extra.cfg,bench,tuning,...}` | 13 |
| | **Total** | | **111** |

A contagem é de linhas de tabela: uma linha pode juntar arquivos irmãos do mesmo formato (por exemplo
`udhcpd.*` ou `umtprd.*`). (108 depois das tarefas 3.1 a 3.4; 110 com a pasta do launcher, tarefa 4.3; 111 com o `power.scenario`.) As seções 16 a 21 ficam fora da conta: o que parece canal e não é, o que não
tem cliente hoje, o que mora ao lado de `/run/lume/`, o contrato e as decisões propostas.

---

## 1. Energia: `lume-power` e `lume-powerctl`

Serviço em shell `/usr/bin/lume-power run` (OpenRC, runlevel boot, root, sob `supervise-daemon`).
Cliente Rust: `lume-core` `power.rs` (escritor do `cmd`, `Message::parse` confere um pedido),
`powerstate.rs` (leitor do `state` pelo `contract::Reader`, `powerstate::VERSIONS`), `powerconf.rs`.
Protocolo detalhado em [`LOGS.md`](LOGS.md#energia-fifo-perfis-e-powerstate-game-governor).
Variável do caminho: `PW_RUN` (a árvore usa o `LUME_RUN` por baixo). **Segue o contrato desde a tarefa 3.2**
(seção 19): a pasta `/run/lume/power/` com o `cmd` e o `state`; o controlador de carga tem a sua,
`/run/lume/powerctl/`. Os arquivos internos (`power.manual`, `.default`, `.early`, `powersched.saved`,
`powerctl.out`) ficam onde estavam (seção 16).

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/power/` | pasta `root:game` `0750` | `lume-power` (`pw_layout`, no start: apaga antes a FIFO que um serviço anterior à 3.2 deixou nesse caminho) | quem pede e quem lê o estado (atravessa a pasta) | a pasta do serviço (seção 19.1) | não tem | do primeiro start do boot até o reboot; não some ao parar |
| `/run/lume/power/cmd` | FIFO `root:game` `0620` | `lume-ui` (`menu`, `idle`, `reload`, `loading on`), `lume-run` (`game`, `end`, `match on\|off`, `loading on\|off`), `lume-sleep` (`suspend`, `resume`; `SL_POWER_FIFO`), o próprio serviço (`controller <chave>`, `manual`), `lume-power set\|auto\|reload`, `lume-ctl power <pedido>` (conferido por `power::Message::parse`), PC (`tests/device/link_match.py`: `match on\|off`) | `lume-power` (`read -t 60`, aberta leitura e escrita) | uma linha por pedido (`verbo [argumentos]`, seção 19.4): `game snes snes9x 1a2b3c4d5e6f7a8b` (`game <sistema> <core> [<chave>]`; num jogo do cartão 2, `[overclock=off] [performance=on\|off]` no lugar da chave); `menu`, `idle`, `end`, `reload`, `suspend`, `resume`, `match on`, `controller <chave>`, `manual` | não tem (o `cmd` do contrato não leva versão) | do start do serviço até parar (o `stop_post` apaga); refeita (`rm`, `mkfifo`) a cada start. Escrita sem criar a FIFO e sem bloquear (`fifo::send_line`) |
| `/run/lume/power/state` | arquivo, `root:game` `0640` | `lume-power` (`pw_state_write`: `.state.tmp` na pasta e `mv`, a cada carga e troca de perfil) | `lume-ui` (tela Energia, `idle_config`, painel de ligação), pelo `powerstate::PowerState::read`; `lume-ctl status power`; `lume-power set` e `status`; PC (`tuning.py`, `gpu_precompile.py`, `tests/device/link_match.py`, `gpu_wake.py`, com volta ao `power.state` de uma imagem anterior) | `version 1`, `pid 812`, depois `<chave> <valor...>` por linha: `console ga36`, `scenario game`, `current heavy`, `battery default warn=10 critical=5 critical_mv=3450 ir_mohm=110`, `charge default limit=80 cap=on`, `performance image off`; chaves desconhecidas são ignoradas. As linhas do cartão saem arrumadas para o contrato (`pw_tidy`: sem `\r`, sem espaço sobrando; linha com outro caractere de controle fica fora) | `version 1` (`powerstate::VERSIONS`); outra versão = serviço indisponível, registrado uma vez por processo | a primeira escrita marca "o serviço subiu"; não é apagado ao parar (o `pid` morto diz que o serviço parou) |
| `/run/lume/power.state` | ligação simbólica para `power/state` | `lume-power` (`pw_layout`, no start) | nenhum leitor deste build; um pacote de build anterior instalado por fragmento, e o PC com uma imagem anterior à 3.2 (onde é o arquivo de verdade) | o mesmo texto de `power/state` | a de `power/state` | do start; sai quando nenhum leitor depender dele (ver "Transição" abaixo) |
| `/run/lume/power.manual` | arquivo | `lume-power set` (temporário e `mv`); `auto` o apaga | `lume-power` (na mensagem `manual` e no start) | `heavy` (um nome de perfil, ou `default`) | não tem | enquanto o modo manual (medição) vale; sobrevive a um respawn |
| `/run/lume/power.default` | arquivo | `lume-power` (`pw_defaults`, no primeiro start do boot) | `lume-power` (um respawn o reaproveita) | `schedutil 120000 1512000 520000000 144000000 -` = `<governor> <min kHz> <max kHz> <gpu max Hz> <gpu min Hz> <rate_limit_us>`, `-` = sem valor | não tem (um arquivo mais curto de serviço antigo é aceito) | do primeiro start do boot até o reboot |
| `/run/lume/power.early` | arquivo | `lume-power` (`pw_event`, antes de o `lume-logd` numerar o boot) | `lume-power` (`pw_events_flush`, joga em `events.pending`) | `1766340000 OK profile: boot -> default` = `<epoch> <OK\|FAIL> <detalhe>` | não tem | do start até o `logs/boot-n` existir |
| `/run/lume/power.scenario` | arquivo | `lume-power` (`pw_state_write`, em `menu`, `idle` e `game`; nunca no boot) | `lume-power` (`pw_recover`, num start depois de uma queda, conferido com o status do `lume-run`) | `game 0 gba gpsp 0123456789abcdef - -` = `<cenário> <partida 0\|1> <sistema> <core> <chave> <overclock> <desempenho>` (`-` = sem valor) | não tem | do primeiro `menu` ou `game` até o reboot |
| `/run/lume/powersched.saved` | arquivo | `lume-power` (`sched_save`) | `lume-power` (`sched_undo`; um start após queda o restaura) | `irq 45 f`, `task 812 f`, `uclamp 812 0 1024` | não tem | só durante um jogo cujo perfil tem chaves de agendamento |
| `/run/lume/powerctl.out` | arquivo | `lume-powerctl` (stdout e stderr, redirecionados por `lume-power`) | `lume-power` (a última linha vira o evento `controller`) | texto livre; a linha final `cpu: 1008000=12.0s ... end=stop` | não tem | enquanto o controlador de carga vive (`controller=load`) |
| `/run/lume/powerctl/` | pasta `root` `0755` | `lume-power` (`controller_start`, no primeiro jogo com controlador do boot, nunca no boot) | `lume-logd` (atravessa) | a pasta do controlador (seção 19.1; sem `cmd`: o `lume-power` o comanda por sinal) | não tem | do primeiro jogo com controlador até o reboot |
| `/run/lume/powerctl/state` | arquivo | `lume-powerctl` (`--state`, reescrito a cada 1 s: `.state.tmp` na pasta e `rename`) | `lume-logd` (`POWERCTL_STATE`: só a linha `fps`, e só se o arquivo tem menos de 10 s) | `version 1`, `pid 4321`, `mode auto`, `cpu_khz 912000`, `cpu_load 63`, `gpu_hz 240000000`, `gpu_busy 41`, `fps 59.9`, `fps_target 60.0`, `bottleneck gpu`, `mem_avail_kb 412000` | `version 1` | enquanto o controlador vive; apagado ao parar |
| `/run/lume/powerctl.state` | ligação simbólica para `powerctl/state` | `lume-power` (`controller_start`, com a pasta) | nenhum leitor deste build; um `lume-logd` de build anterior instalado por fragmento | o mesmo texto de `powerctl/state` | a de `powerctl/state` | da primeira partida do controlador; sai com o `power.state` |

**Transição (tarefa 3.2).** `/run/lume/power` era a FIFO e passou a ser a pasta: um caminho não pode ser os
dois, então a FIFO **não** tem ligação antiga. A ordem que não quebra nenhum leitor:

1. Escritor, leitores e cliente mudam no mesmo build (D6): `lume-power` e `lume-sleep` (pacote `lume-power`),
   `lume-ui`, `lume-run` e `lume-ctl` (pacote `lume-launcher`, pelo `lume-core`), `usb-gadget` (`lume-usb`),
   `lume-logd` e `lume-powerctl`. Esses pacotes vão **juntos** no mesmo push: um `lume-ui` ou `lume-run`
   antigo com o `lume-power` novo escreveria na pasta (`EISDIR`, a mensagem se perde em silêncio) e os
   perfis deixariam de seguir os cenários.
2. Tudo em `/run` é RAM: o layout novo vale a partir do primeiro boot do build novo (o `lume push` reinicia o
   console). Se o serviço novo subir sem reboot, o `pw_layout` apaga a FIFO velha antes de criar a pasta, e o
   `lume-sleep` apaga o `sleep/status` velho.
3. Os estados mudam de lugar com uma ligação simbólica no caminho antigo (`power.state` → `power/state`,
   `powerctl.state` → `powerctl/state`), feita pelo `lume-power`: um leitor de pacote anterior (fragmento) ou
   um script de fora continua lendo, e vê a linha nova `version 1` no topo (os leitores antigos ignoram
   chave desconhecida). As ferramentas do PC leem o caminho novo e voltam ao antigo numa imagem anterior à 3.2.
4. As ligações saem numa change futura, quando nenhum console tiver imagem anterior à 3.2 e as voltas do PC
   saírem junto. Até lá o teste do inventário as mantém nas tabelas, porque o `lume-power` e o PC as nomeiam.

## 2. Sono: `lume-sleep`

Serviço em shell `/usr/libexec/lume/lume-sleep run` (OpenRC, root, depois do frontend), com
`inotifyd` na pasta de pedidos. Formato congelado em `lume-core` `sleep.rs` e espelhado em
`aports/lume-input/input.c`; ver [`LAUNCHER.md`](LAUNCHER.md#suspender-e-desligar-pelo-botão-de-energia).
Variáveis: `LUME_SLEEP_DIR` (a pasta), `SL_RUN` (os arquivos privados). O `lume-core` lê a pasta por
`paths::sleep_dir()` (`LUME_SLEEP_DIR`, senão `paths::SLEEP` sob o `LUME_RUN`; tarefa 2.1). **O estado segue o
contrato desde a tarefa 3.2** (seção 19, decisão 2 da seção 20): `sleep/state`, escrito por
`sleep::Status::to_state` no Rust e por `sl_status` no shell, com as mesmas linhas; os pedidos continuam
arquivos vazios na pasta (o `lume-input` os cria em C com `O_EXCL`), sem `cmd`.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/sleep/` | pasta `root:game` `1770` | `lume-sleep` (cria) | `lume-input`, `lume-ui` (para a existência) | pasta de pedidos e respostas | não tem | do start do serviço; a falta da pasta = "sem serviço de sono" |
| `/run/lume/sleep/suspend` | arquivo (pedido), vazio ou com `button` (o botão: só ele cancela uma espera pelo cartão 2) | `lume-input` (toque no botão, `O_EXCL`), `lume-ui` (`sleep::request_in`, "Suspender ao ficar parado"), PC (`dev_run.py`, a suspensão de teste) | `lume-sleep` (`inotifyd`, apaga ao pegar) | arquivo vazio, o nome é o pedido | não tem | do pedido até o serviço o apagar |
| `/run/lume/sleep/poweroff` | arquivo vazio (pedido) | `lume-input` (botão seguro 2 s) | `lume-sleep` (apaga ao pegar) | idem | não tem | idem |
| `/run/lume/sleep/phase` | arquivo | `lume-sleep` (temporário em `/run/lume/.sleep.phase.tmp` e `mv`) | `lume-input` (inotify) | `suspend 3` ou `resume 3` (o número é a sequência); `wait 4711` ou `stay 4712` (o pedido espera o cartão 2, ou foi cancelado; o número só distingue um do outro) | não tem | do primeiro pedido; um `suspend` deixado por um serviço que morreu vira `resume` no start |
| `/run/lume/sleep/clients` | arquivo | `lume-input` (`.clients.tmp` e rename) | `lume-sleep` (`sl_clients`, espera até 3 s) | `suspend 3 ok 2/2` ou `suspend 3 timeout 1/2` | não tem | uma resposta por sequência; apagada no start do serviço |
| `/run/lume/sleep/state` | arquivo, root, `0644` | `lume-sleep` (`sl_status` → `sl_put state`: temporário privado `/run/lume/.sleep.state.tmp` e `mv`, nunca um caminho em que `game` plante uma ligação) | `usb-gadget` (`sleep_phase`, em `gadget_watch` e `sleep_holds_usb`), `lume-power` (`pw_sleep_awake`, só enquanto suspenso: `awake` sem o `resume` ter chegado é mensagem perdida), PC (`dev_run.py`, antes da suspensão de teste, com volta ao `sleep.status` de uma imagem anterior), `lume-ctl status sleep` | `version 1`, `phase suspended`, `seq 3`, `mode freeze`, `pid 812`: `phase awake\|suspending\|suspended\|resuming\|poweroff`; `seq` enquanto uma sequência corre, `mode` só em `suspended`, `pid` do serviço (o `inotifyd`, `SL_PID`) | `version 1` (`sleep::VERSIONS`); o `usb-gadget` trata outra versão como "sem serviço" (console acordado) e registra uma vez | do start do serviço; some com a pasta ao parar |
| `/run/lume/sleep.status` | arquivo (privado, fora da pasta que `game` escreve) | `lume-sleep` (`sl_status`) | `lume-sleep` (admissão: `sl_current`); PC (`dev_run.py`) só numa imagem anterior à 3.2 | `awake`, `suspending 3`, `suspended 3 freeze`, `resuming 3`, `poweroff` (`sleep::Status::line`) | não tem | do start do serviço |
| `/run/lume/sleep.seq` | arquivo | `lume-sleep` | `lume-sleep` | `7` (a última sequência) | não tem | do primeiro `suspend` |
| `/run/lume/sleep.awake` | arquivo | `lume-sleep` (ao acordar) | `lume-sleep` (guarda de 1 s contra o toque que acordou) | `123456` (uptime em centésimos de segundo) | não tem | depois do primeiro despertar |
| `/run/lume/sleep.card2-wait` | arquivo | `lume-sleep` | `lume-sleep` (um pedido de dormir guardado enquanto o cartão 2 está em uso) | `4711` (o pid de quem espera) | não tem | do pedido até o trabalho no cartão 2 terminar |
| `/run/lume/sleep.card2-busy` | arquivo | `lume-sleep` | `lume-sleep` (há quanto tempo o mesmo trabalho no cartão 2 impede a suspensão) | `1798500000 123456` (a data do `card-slot2/job` e o uptime em centésimos) | não tem | da primeira recusa até a próxima suspensão que pega a trava |
| `/run/lume/sleep.copy-busy` | arquivo | `lume-sleep` | `lume-sleep` (desde quando a cópia do Armazenamento não avança; depois de 10 min ela deixa de impedir a suspensão) | `1798500000 123456` (a data do `card/use/copy` e o uptime em centésimos) | não tem | do primeiro pedido de dormir durante a cópia até o seguinte sem ela |
| `/run/lume/sleep.usb` | arquivo | `lume-sleep` (o nome do UDC a religar) | `lume-sleep` (religação do gadget em segundo plano) | `ff300000.usb` | não tem | de `suspend` até a religação ~1 s depois do despertar |
| `/run/lume/sleep.usb.pid` | arquivo | `lume-sleep` | `lume-sleep`, `usb-gadget` (`gadget_watch`: só confere que existe) | `3412` | não tem | idem |
| `/run/lume/sleep.test-wake` | arquivo (`root`, `0600`, regular) | PC (`dev_run.py`, a suspensão de teste com despertar pelo RTC; grava `.sleep.test-wake.tmp.<pid>` e renomeia) | `lume-sleep` (confere dono e modo, arma o RTC e apaga) | `30` (segundos, inteiro positivo) | não tem | só no modo de teste; apagado ao ser lido |

## 3. Entrada: `lume-input`

Daemon em C (`aports/lume-input/input.c`), root, antes do frontend. Protocolo em
`lume-core` `input.rs` e no cabeçalho do `input.c` (os dois mudam juntos).
Variável: `LUME_INPUT_SOCK` (Rust) / `LUME_INPUT_SOCKET` (C: `persona.c`, `gptk.c`).

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/input.sock` | socket `SOCK_SEQPACKET`, uma mensagem por pacote | `lume-input` (cria; manda `fn_tap`, `fn_hold <botão>=<ação>...`, `volume 45`, `brightness 80`, `nav up` (também `down`, `left`, `right`, `a`, `b` e `x`), `suspend 3`, `resume 3`, `power_tap`, `power_hold`, `quit`, `app_menu`, `save_state`, `load_state`, `screenshot`, `hud`, `slot_prev`, `slot_next`, `gptk_kill`, `persona_on <nome>`); clientes mandam `tap KEY_A`, `capture on`, `capture off`, `suspend_ok 3`, `gptk_begin`, `gptk_line <linha>`, `gptk_on ...`, `gptk_off`, `persona arkos`, `persona off` | clientes: `lume-run` (`proc::connect_input`), `lume-ui` (`input.rs`), `gptk` (o cliente do gptokeyb de um port), `lume-persona` (o `persona.c`); o `lume-input` lê os pedidos dos clientes | texto de uma linha por pacote; mensagem desconhecida de um daemon mais novo é ignorada | não tem | de o `lume-input` subir até parar; recriado a cada start |

## 4. Áudio: `jack` e `btaudio`

Serviços em shell do pacote `lume-audio`, no contrato (tarefa 3.4, decisão 6 da seção 20): o estado é
`/run/lume/audio/state`, e **estado ausente = `speaker`** (o comportamento de antes). Cliente Rust:
`lume-core` `audio.rs` (`audio::state_path`, `audio::read_output`, `audio::parse_state`), usado pelo `lume-ui`
(`system.rs`) e mostrado pelo `lume-ctl status` (a linha `audio`); o `lume-input` (C, `audio_output`) lê a chave
`output` do mesmo arquivo com a mesma regra. O `audio` não tem `cmd` (nenhum pedido: o fone entra pelo `lume-btd`)
nem `pid` (dois processos escrevem o estado). Variáveis: `AUDIO_DIR` e `AUDIO_PARTS` (`jack` e `btaudio`),
`LUME_INPUT_AUDIO_OUTPUT` (`lume-input`: o arquivo `state`). No GA36 o `jack` sai na hora (a chave é mecânica) e
o `state` só existe se um fone Bluetooth ligar.

O estado tem mais de um escritor (`jack` e `btaudio`, processos diferentes): cada um guarda as suas chaves como
**partes** (um arquivo de uma linha por chave, em `/run/lume/audio-work/`) e o `state.sh` (`state_publish`, em
`lume-core`) escreve o estado inteiro a partir de todas as partes, sob um trinco, de modo que o último a publicar
sempre viu todas as partes (nunca fica o texto mais velho). Exemplos congelados, lidos pelo `audio.rs`, pelo
`lume-input` e escritos pelos testes de `jack` e `btaudio` (`tests/audio/test_jack.sh`, `test_btaudio.sh`):

```text
version 1                                         version 1
output headphones                                 bluetooth AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink
wired headphones                                  output bluetooth
                                                  wired headphones
```

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/audio/state` | arquivo, trocado inteiro (rename) | `jack` (R36S: as chaves `output` = `speaker` ou `headphones` e `wired`), `btaudio` (`bluetooth` = `<endereço> <PCM>`, `output` = `bluetooth` com fone, `wired`), os dois por `state_publish` | `lume-input` (teclas de volume escolhem o nível da saída, chave `output`), `lume-ui` (`system.rs`, volume nas Configurações), `lume-ctl status` | `version 1`, `output headphones`, `wired headphones`; as chaves em ordem alfabética (a ordem dos nomes das partes) | `version 1`; outra versão, estado cortado ou fora do formato = `speaker` (registrado uma vez) | R36S: do start do `jack`; qualquer console: com fone Bluetooth; **ausente = `speaker`** (GA36 sem fone) |
| `/run/lume/audio-work/` | pasta (root) | `jack`, `btaudio` (`state_part`) | `state_publish` | as partes do `state`, mais a pasta `.lock` enquanto um deles publica | não tem | do primeiro `jack` ou `btaudio`; nada fora dos dois a lê |
| `/run/lume/audio-work/{output,wired,bluetooth}` | arquivos (rename), uma linha | `jack` (`output`, `wired`), `btaudio` (`output`, `wired` se não existe, `bluetooth`) | `jack` (se existe `bluetooth`, `output` fica como está), `btaudio` (o fone atual e a saída com fio para a volta), `state_publish` | `speaker`, `headphones`, `bluetooth`; `AA:BB:CC:DD:EE:FF /org/bluealsa/hci0/dev_AA_BB_CC_DD_EE_FF/a2dpsrc/sink` = `<endereço> <PCM>` | não tem | `output` e `wired` no R36S do start do `jack`; `bluetooth` só com fone conectado |
| `/run/lume/audio/asound-route.conf` | arquivo (rename, inode novo de propósito) | `btaudio` (criado no start, nunca removido) | `frontends/retroarch` (entra em `ALSA_CONFIG_PATH`; o ALSA relê quando muda) | configuração do ALSA; sem fone só comentários (`# lume btaudio: no Bluetooth headset, ...`) | não tem | do primeiro start do `btaudio` (o `lume-btd` o liga com o primeiro fone) |

## 5. Ligação entre consoles: `usb-gadget` e `lume-link`

`usb-gadget` é um script em shell (`aports/lume-usb`, serviço `lume-usb`, root); `lume-link` é o programa
Rust (`lume/lume-link`), iniciado e parado pelo `usb-gadget` (nada no boot). Formatos Rust em `lume-core`
`link.rs` e `linkmatch.rs`; contrato em [`LUME-LINK.md`](LUME-LINK.md). Variáveis: `USB_RUN`
(`usb/`), `LUME_RUN` (`link/`).

### 5.1 `/run/lume/link/` (o `lume-link`)

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/link/state` | arquivo (trocado inteiro) | `lume-link` (`Node::publish`) | `lume-ui` (inotify em `main.rs`, painel de ligação), `lume-run` (`run/link.rs`, `run/call.rs`, `run/overlay.rs`, `main.rs`), por `LinkState::read`; PC (`link_match.py`) | JSON de uma linha: `{"v":1,"phase":"search","pid":345,"me":0}`; fases `search`, `no_power`, `version`, `session`, `invite`, `starting`, `match`, `lost` | `v` (`STATE_VERSION` = 1); outra versão é lida como "sem arquivo" | só enquanto o `lume-link` roda; removido ao sair. Um arquivo cujo `pid` morreu é tratado como inexistente |
| `/run/lume/link/cmd` | FIFO `root:game` `0620` | `lume-ui` (convite, aceitar, recusar, cancelar), `lume-run` (`ready`, `serving`, `end`, `busy`, `invite`; `linkrun.rs` `end_request`) | `lume-link` (aberta leitura e escrita) | JSON de uma linha, até 4096 bytes: `{"v":1,"req":"ready","invite":7}`; `req` = `invite`, `accept`, `refuse`, `cancel`, `ready`, `serving`, `end`, `busy` | `v` (`REQUEST_VERSION` = 1) | só enquanto o `lume-link` roda; sem resposta no canal (o resultado é o próximo `state`) |

### 5.2 `/run/lume/usb/` (o `usb-gadget`)

O canal público é o `state`, no contrato da seção 19 desde a tarefa 3.1 (decisões 3, 4 e 8b da seção 20). Cliente
Rust: `lume-core` `usb.rs` (`usb::read`, `read_address`, `UsbState`), lido pelo `lume-ui`; escritor em shell:
`usb_state` no `usb-gadget`. A linha de exemplo que os dois lados testam é o arquivo
`lume/lume-core/samples/usb-state` (os testes do `usb.rs` e `tests/usb/test_usb_gadget.sh`).

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/usb/state` | arquivo do contrato (seção 19: temporário oculto e `mv`, `run_write`) | `usb-gadget` (`usb_state`: no start do gadget e a cada mudança do papel host do cabo C-C) | `lume-ui` (item USB das Configurações, `usb_address()`, pelo `lume-core` `usb.rs`) | `version 1`, `address 10.55.26.141` (o `.1` do /30 do console; só com o gadget montado), `host on usb1 10.55.0.202 10.55.0.201` (o papel host: `waiting`, `on <if> <próprio> <outro>`, `off <motivo>`, `refused <motivo>`; só depois do primeiro pedido, e uma sondagem que não achou ninguém não o muda), `pid 3401` (o laço `usb-gadget run`) | `version 1` (`usb::VERSIONS`, `USB_STATE_VERSION`) | do start do gadget até o serviço parar (`usb_quit`, `stop`), que o apaga; um `state` cujo `pid` morreu conta como serviço parado |
| `/run/lume/usb/host.<if>` | arquivo | `usb-gadget` (`host_add`) | `usb-gadget` (`host_remove`, `ch_tick`: o outro console saiu?) | `10.55.8.214 10.55.8.213` = `<este console> <o outro>` | não tem | enquanto o outro console está na interface `<if>` (papel host) |
| `/run/lume/usb/link.<if>.pid` | arquivo | `usb-gadget` (`link_start`) | `usb-gadget` (`link_stop`) | `3412` | não tem | enquanto o `lume-link` da interface roda |
| `/run/lume/usb/wake` | FIFO `0600` | `usb-gadget stop`, `host-add <if>`, `host-remove <if>` (a regra do udev) | `usb-gadget run` (`read -t`, aberta leitura e escrita) | `host-add usb0`, `host-remove usb0`, `stop` | não tem | do `run` até parar |
| `/run/lume/usb/run.pid` | arquivo | `usb-gadget run` | `usb-gadget` (os comandos acima conferem se o laço vive) | `3401` | não tem | do `run` até parar |
| `/run/lume/usb/settings.stamp` | arquivo vazio | `usb-gadget` (marca a hora do `settings.toml`) | `usb-gadget` (vê a mudança da opção USB sem processo) | vazio; só o horário de modificação vale | não tem | do primeiro start |
| `/run/lume/usb/udhcpd.conf`, `udhcpd.leases`, `udhcpd.pid` | arquivos | `usb-gadget` (`write_udhcpd_conf`, `net_up`) | `udhcpd` (`.conf`, `.leases`); `usb-gadget` (`.pid`) | configuração do `udhcpd` (um endereço, sem rota e sem DNS) | não tem | com a rede do cabo de pé |
| `/run/lume/usb/dropbear.pid`, `dropbear.fifo` | arquivo e FIFO | `usb-gadget` (`ssh_start`) | `usb-gadget` (`stop_pid`); `ssh_log` lê a FIFO (o stderr do `dropbear` vai ao log) | `3420` | não tem | enquanto o SSH do cabo roda (opção USB ligada) |
| `/run/lume/usb/umtprd.pid`, `umtprd.fifo` | arquivo e FIFO | `usb-gadget` (`cmd_start`) | `usb-gadget` (`gadget_watch`, `cmd_stop`) | `3430` | não tem | enquanto o MTP roda (opção USB ligada) |

**O cartão 2 no PC (`second-card` 2.6):** o `umtprd` é o do Alpine com um patch nosso (`aports/umtprd`). O `usb-gadget` declara
o cartão 2 como um segundo armazenamento, `ROMS SD2`, escondido. A cada volta ele lê o `/run/lume/card/state` e, quando o
`slot2` passa a `ready`, deixa de ser `ready` ou o `slot2-id` muda, avisa com `umtprd -cmd:mount:ROMS SD2` ou
`-cmd:unmount:ROMS SD2` (fila POSIX `/umtprd`). A rede do cabo e o `umtprd` não recomeçam. A proteção não depende desse aviso: o
`umtprd` só usa o cartão 2 com ele montado e com a trava `pc` (9.3). Um arquivo do PC é recebido como `.lume-mtp.part`, na pasta
de destino, e só ganha o nome dele inteiro. Fica de fora a edição de um arquivo no lugar (a extensão do Android), que muda o
próprio arquivo.

As linhas da tabela 5.2 depois do `state` são estado interno do `usb-gadget`, sem leitor fora dele (a FIFO `wake` é a
exceção: a regra do udev e o comando `usb-gadget` escrevem nela); estão aqui porque moram na mesma pasta que o
`state`. Os logs de diagnóstico `link.<if>.log` e `umtprd.log`, sem leitor, estão na seção 16 (decisão 8b).

**Saíram na tarefa 3.1:** `/run/lume/usb/address` (virou a linha `address` do `state`, apagada quando o serviço
para: o `lume-ui` deixou de mostrar o endereço de um gadget parado) e `/run/lume/usb/console-host` com o comando
`usb-gadget console-host on|off` (nenhum programa os chamava; o papel host do cabo C-C vem da procura do menu do
jogo, `link-search`, e da sondagem da ligação automática, `link-auto`, e o estado dele é a linha `host` do
`state`). Os textos dos logs e dos eventos (`console-host: ...`) não mudaram.

## 6. Sinais de jogo: `/run/user/1000/lume/link-*`

Arquivos pequenos entre o `lume-run`, os cores (dentro do RetroArch, usuário `game`), o launcher e o
`usb-gadget` (root). Ficam na pasta do usuário porque o core roda sem permissão em `/run/lume/`.
Nomes e formatos em `lume-core` `signals.rs`; patches dos cores em `aports/_lume_patches/`
(duplicados em `aports/libretro-*-lume/`). Caminho: `$XDG_RUNTIME_DIR/lume` (`/run/user/<uid>/lume`
sem a variável, como o core faz com `getuid()`).

**Formato e versão (tarefa 3.1, D3):** ficam onde estão e fora do contrato de linhas `chave valor` da seção 19 (o core
os lê com um `sscanf` ou um `read` de uma linha). Os seis sinais `link-auto`, `link-want`, `link-cable`, `link-search`,
`link-notice` e `link-accept` estão na **versão 1, declarada e não escrita** (`signals::VERSION`): o arquivo não traz linha `version`, porque um core de um build anterior a tomaria pelo
dado. Mudar um formato é um **nome de arquivo novo**; o nome antigo guarda o formato antigo para os cores do build de
antes. Todo sinal é gravado inteiro (temporário e rename) pelo lado Rust, e um arquivo com o pid de um processo morto
não vale. As linhas de exemplo que os dois lados testam estão em `lume/lume-core/samples/`: `link-flag` (os arquivos de
pid: escritos pelo `signals.rs` e pelos cores com `"%d\n"`, lidos pelo `usb-gadget` com `read -r pid`;
`tests/usb/test_usb_gadget.sh` escreve o `link-search` a partir dela) e `link-cable` (escrito pelo `signals.rs`, lido
pelo patch do `gambatte` com `sscanf("%15s %63s %d")`; `tests/unit/test_link_signals.py` confere os patches e o
`usb-gadget` contra as amostras).

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/user/1000/lume/link-auto` | arquivo (rename) | `lume-run` (`run/link.rs`, `main.rs`: `AutoFlag`, `write_pid_flag`) | `usb-gadget` (`LINK_AUTO`, `probe_watch`: só testa o cabo enquanto existir e o pid viver) | `4242` (o pid do `lume-run`) e fim de linha | 1, declarada (sem linha no arquivo) | enquanto o jogo que liga sozinho espera um link (ou a partida automática dura); removido ao sair |
| `/run/user/1000/lume/link-want` | arquivo | o core: `gpsp` (patch 0002) e `gambatte` (patch 0002) | `lume-run` (`linkrun/auto.rs`, `read_pid_flag`); removido por `lume-run` ao fim do jogo (`main.rs`) | `3590` (o pid do processo do core) e fim de linha | 1, declarada (sem linha no arquivo) | enquanto o jogo usa a porta serial; o core o apaga ao largá-la por ~3 s e ao descarregar |
| `/run/user/1000/lume/link-cable` | arquivo (rename) | `lume-run` (`signals::write_cable`, `run/link.rs`) | o core `gambatte` (patch 0002: lê ao ver `link-want` e a cada ~1 s enquanto o cabo vale) | `server 10.55.237.17 56400` ou `client 10.55.237.17 56400` | 1, declarada (sem linha no arquivo) | durante uma partida automática de um core com `core_options`; remover o arquivo tira o cabo |
| `/run/user/1000/lume/link-bind` | arquivo (rename) | `lume-run` (`rundir::write_link_bind`, `run/link.rs`) | o RetroArch (patch 0030, variável `LUME_NETPLAY_BIND`: lê ao começar a hospedar no jogo aberto) | `10.55.8.214` e fim de linha | 1, declarada (sem linha no arquivo) | desde a primeira partida hospedada no jogo aberto; apagado quando outro jogo que liga sozinho abre |
| `/run/user/1000/lume/link-search` | arquivo (rename) | `lume-run` (`linkcall.rs`, "Procurar outro console" do menu do jogo) e `lume-ui` (`link_panel.rs`, "Jogar com outro console" sem sessão) | `usb-gadget` (`LINK_SEARCH`, `search_watch`: lê e apaga; um pid morto ou que não é pid é apagado sem fazer nada) | `4242` e fim de linha | 1, declarada (sem linha no arquivo) | do pedido até o `usb-gadget` apagar |
| `/run/user/1000/lume/link-notice` | arquivo (rename) | `lume-run` (`signals::write_notice`) | `lume-ui` (`link_panel.rs`, `take_notice`: lê e apaga) | uma palavra e fim de linha: `no_bios`; de um jogo do cartão 2, `card2_out` (o cartão saiu e o jogo foi fechado), `card2_not_ready` (não abriu: o cartão não está em uso ou está saindo) ou `card2_port` (um port não abre do cartão 2) | 1, declarada (sem linha no arquivo) | até o launcher voltar e ler |
| `/run/user/1000/lume/link-accept` | arquivo (rename) | `lume-run` (`run/invited.rs`, `signals::write_accept`: convite aceito sobre um jogo) | `lume-ui` (`link_panel.rs`, `take_accept`: lê e apaga) | `16777236` (o número do convite) e fim de linha | 1, declarada (sem linha no arquivo) | do aceite até o launcher voltar e ler |
| `/run/user/1000/lume/link-core-options.opt` | arquivo | `lume-run` (`linkrun.rs`, `Plan.options`) | o RetroArch (a chave `core_options_path` da partida) | opções do core, `chave = "valor"` por linha | não tem | durante uma partida de um core com `core_options`, no modo cabo |
| `/run/user/1000/lume/single-pak/` | pasta | `lume-run` (`fresh_no_game_dir`) | o RetroArch (`savefile_directory` e `savestate_directory` da partida sem jogo) | os saves do núcleo sem cartucho, descartados | não tem | numa partida sem o jogo (P-150); removida com o jogo |
| `/run/user/1000/lume/state-info` e `state-slot` | arquivos | `state-info`: o PPSSPP (patch `0002-lume-state-slots`, variável `LUME_STATE_INFO`); `state-slot`: `lume-run` (`slots.rs`, `LUME_STATE_SLOT`) | `lume-run` (`slots.rs`, `announced`); o PPSSPP (`LumeReadStateSlot`) | `state-info`: `state=/storage/states/psp/G_{slot}.ppst`, `picture=...`, `slots=5`; `state-slot`: `1` | não tem | durante um jogo de um emulador standalone com atalhos próprios; `state-info` apagado antes de cada jogo |

**A linha `match on|off` do `lume-power` (tarefa 3.1):** o `lume-run` a manda pela FIFO de energia (seção 1) quando
uma partida começa e acaba no jogo aberto (`run/link.rs`, `power::Message::Match`). A amostra dos dois lados é
`lume/lume-core/samples/power-match` (`match on`, `match off`): o lado do `lume-run` a confere em
`linkrun/auto.rs` (`the_match_line_is_the_sample_of_both_sides`, que também a lê como um pedido de uma linha do contrato,
seção 19.4, `verbo argumentos`), e o lado do serviço é `tests/unit/test_power_service.py` (`s.send("match on")`). O
serviço de energia e a pasta dele são da tarefa 3.2.

## 7. Bluetooth: `lume-btd`

Serviço em shell `/usr/libexec/lume/btd run` (root), **no contrato da seção 19** desde a tarefa 3.3: a pasta
de serviço `/run/lume/bt/` tem só `state` e `cmd`. Cliente Rust: `lume-core` `bluetooth.rs`, sobre `reqstate.rs`
(manda a linha, espera a resposta no `state`); servidor em shell: `svc.sh` (a pasta, o `state`, o pedido e a
resposta). Variáveis: `BTD_DIR`, `BTD_WORK`. Os pedidos que o serviço aceita e as respostas dele são os de
antes (verbos, campos, textos de erro e tempos iguais); só o meio mudou: no lugar de um arquivo `req.<id>` e
outro `reply.<id>`, a linha vai para a FIFO e a resposta volta no `state`.

**O pedido.** Uma linha, até 256 bytes: `<verbo> <chave>=<valor>... id=<n> by=<n>`. Verbos: `status`, `on`, `off`,
`paired`, `scan`, `pair-first`, `pair`, `cancel`, `connect`, `disconnect`, `forget`, `forget-all`, `reconnect`,
`save`. Campos: `mac=<AA:BB:CC:DD:EE:FF>` (`pair`, `connect`, `disconnect`, `forget`), `kind=headset|controller`
(`pair-first`), `job=<id>` (`cancel`, opcional: só esse job para; um mais novo continua). `id` (1 a 20 dígitos)
dá o número da resposta; sem `id` a resposta sai com o número `0` (é o que o `lume-ctl` usa). `by` é o segundo
do `uptime` até o qual alguém espera a resposta: um pedido que o serviço pega depois dele é largado sem rodar
(`reply <id> fail expired`), o que o cliente fazia antes ao retirar o arquivo do pedido. Uma palavra fora do
formato, repetida ou desconhecida recusa o pedido inteiro (`bad line`, `field twice`, `unknown field`,
`unknown verb`, `bad mac`, `bad kind`, `bad job`, `bad id`, `too large`, `unexpected field`) e o serviço
registra o motivo no `events.log` (categoria `bluetooth`), sem nunca copiar o texto lido. O `id` é lido antes
dos outros campos: um pedido recusado ainda recebe a resposta dele.

**A resposta e o estado.** A resposta do pedido `7` são as linhas `reply 7 ok` ou `reply 7 fail <motivo>` e, depois
dela, `data 7 <linha>` (as linhas de dados de antes: `power on`, `dev <mac> <tipo> <0|1> <nome hex>`, `job 99`,
`saved 3`...). As **seis** respostas mais novas ficam no `state` (e no máximo 6000 bytes, a mais nova sempre);
as mais velhas saem. O `state` também traz o último `power`, `adapter` e `headset` conhecidos (do último
`status`, `on`, `off` ou start), o job em andamento (`job.id`, `job.what`, `job.state`, `job.left`, `job.device`,
`job.found`, os mesmos valores do antigo arquivo `job`) e a reconexão (`reconnect.device`, `reconnect.state`, os
do antigo `reconnect`). Quem escreve cada parte é um processo: o daemon (respostas, `power`, `adapter`,
`headset`), o job (o `btd job`, num grupo de processos próprio) e a reconexão (`btd reconnect-run`); cada um
grava a sua peça em `/run/lume/bt-work/p.<peça>` e junta todas sob uma trava (`svc_compose`), então duas
escritas nunca perdem uma à outra. O `pid` do `state` é o do daemon.

Exemplo de um `state` (o mesmo texto que os testes dos dois lados leem e escrevem:
`tests/net/test_btd.sh` e os testes de `lume-core` `bluetooth.rs` e `reqstate.rs`):

```text
version 1
pid 812
power on
adapter 00:1A:7D:DA:71:13
headset 11:11:11:11:11:01
job.id 7
job.what scan
job.state searching
job.left 12
job.found 11:11:11:11:11:02 headset 4361697861
job.found 22:22:22:22:22:02 controller
reconnect.device 11:11:11:11:11:01 headset connected
reconnect.device 22:22:22:22:22:01 controller reconnecting
reconnect.state running
reply 7 ok
data 7 job 7
reply 8 fail off
reply 9 ok
data 9 power on
data 9 adapter 00:1A:7D:DA:71:13
data 9 headset 11:11:11:11:11:01
```

e do pedido que gera a resposta 7: `scan id=7 by=1234`. Estados do job: `starting`, `searching`, `pairing`,
`connecting`, `done`, `nothing`, `cancelled`, `fail <motivo>`; estados da reconexão de cada aparelho:
`reconnecting`, `connected`, `failed`. Nome de aparelho só em hex (`4361697861` = "Caixa"), nunca em texto.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/bt/` | pasta `root:game` `2750` | `lume-btd` (`svc_init`, a cada start) | `lume-ui`, `lume-ctl` | pasta do serviço: só `state` e `cmd`; o grupo `game` lê e não escreve nela (nenhum arquivo plantado) | não tem | do start do serviço até parar (`stop_post` a apaga: a falta dela = "sem serviço de Bluetooth") |
| `/run/lume/bt/cmd` | FIFO `root:game` `0620` | `lume-ui` (`Bluetooth` por `reqstate::Caller`, que usa o `contract::Service::send`), `lume-ctl bt <pedido>`, o PC (`printf` à mão) | `lume-btd` (`read` na fd 3, um pedido por vez; o cliente nunca cria a FIFO) | uma linha: `pair-first kind=headset id=7 by=1234`, `forget mac=AA:BB:CC:DD:EE:FF id=8 by=1234`, `cancel job=7`, `status` | os pedidos de `version 1` | do start do serviço até parar; sem a FIFO ou sem leitor o pedido volta na hora "service not running" |
| `/run/lume/bt/state` | arquivo `0640` `root:game`, trocado inteiro (temporário `.state.tmp.<pid>` da mesma pasta) | `lume-btd` (o daemon, o job e a reconexão, por `svc_compose`) | `lume-ui` (as respostas; `Bluetooth::job` e `reconnect_status` a cada quadro do painel), `lume-ctl status bt` e `watch` | o exemplo acima | `version 1` (`bluetooth::VERSIONS`); outra versão: o serviço conta como indisponível e o cliente registra uma vez | do start do serviço até parar; o `pid` morto = serviço parado |

Uso interno do `lume-btd` em `/run/lume/bt-work/` (`0700`, só root): `svc.pid`, `p.<peça>` (as peças do `state`:
`base`, `headset`, `job`, `reconnect`, `replies`), `state.lock`, `job.pid`, `job.mac`, `reconnect.pid`. Sem leitor fora do
serviço. O `lume-btd` liga e desliga o `btaudio` (seção 4) por `rc-service`. O que ficou no cartão não mudou:
`ROMS/system/bluetooth/<adaptador>/<aparelho>/info` e `state` (`power on|off`, `headset <endereço>`).

## 8. Wi-Fi: `lume-netd` e `ssh-wifi`

Serviço em shell `/usr/libexec/lume/netd run` (root), **no contrato da seção 19** desde a tarefa 3.3: a pasta
de serviço `/run/lume/net/` tem só `state` e `cmd`. Cliente Rust: `lume-core` `wifi.rs`, sobre `reqstate.rs`;
servidor em shell: `svc.sh`. Variáveis: `NETD_DIR`, `NETD_WORK`. Os verbos, os campos, as respostas e os tempos
que o usuário vê são os de antes; só o meio mudou (a FIFO `cmd` e o `state`, no lugar de `req.<id>` e `reply.<id>`).
O `ssh-wifi` é um serviço à parte (`ssh-wifi watch`) e também tem pasta de serviço.

O `netd` também inicia o NetworkManager quando há um adaptador (`emulator-code-tuning` 7.14). A regra do udev
acorda o serviço com a palavra `plugged` na FIFO `cmd` (`netd hotplug`): não é um pedido e não tem resposta. Sem
adaptador, o `status` responde `device -` e `state unavailable`, com o rádio do cartão, e nenhum `nmcli` roda.

**O pedido.** Uma linha, até 512 bytes: `<verbo> <chave>=<valor>... id=<n> by=<n>` (`id` e `by` como na seção 7).
Verbos: `status`, `on`, `off`, `scan`, `connect`, `disconnect`, `forget`, `saved`, `import`, `wps`, `wps-status`,
`wps-cancel`, `forget-all`. Campos: `ssid=<hex>` (`connect`, `forget`: de 1 a 32 bytes do SSID em hex minúsculo),
`psk=<hex>` (`connect`, opcional: os bytes da senha em hex, 8 a 63 caracteres ASCII imprimíveis ou 64 dígitos
hex). **A senha vai em hex** para um espaço no começo ou no fim dela chegar inteiro (a regra do contrato não
deixa espaço na ponta de um valor). **Segurança da senha:** viaja só dentro da linha, na FIFO que só o root lê
(nunca fica num arquivo em disco, como ficava no `req.<id>` `0600`); o `netd` divide a linha e decodifica o hex
com comandos internos do shell (nenhum processo, nenhum argumento), escreve a senha só no arquivo do
NetworkManager (root `0600`) e na cópia do cartão (o formato dos `<hex>.wifi` do cartão **não mudou**), e ela
nunca vai ao `state`, ao `events.log` nem a um argumento de processo (o teste `tests/net/test_netd.sh` confere
a senha e o hex dela em tudo isso). O cliente apaga da memória a linha com a senha depois de mandá-la
(`Secret`). Pedido fora do formato, `by` vencido e `id` seguem como na seção 7 (motivos `bad ssid`,
`bad password`, `unexpected field`...; log na categoria `wifi`).

**A resposta e o estado.** `reply <id> ok` ou `reply <id> fail <motivo>` e as linhas `data <id> <linha>`
(`net <sinal> <seguro> <em uso> <ssid hex>`, `saved <hex>`, `added <hex>`, `wps ok <hex> 1`, `forgot 3`...), as seis
mais novas. O `state` também traz o último `status` (`radio`, `device`, `state`, `ssid`, `ip`; o `radio` também
muda no `on` e no `off`) e a palavra do WPS (`wps running`, `wps ok` ou `wps fail <motivo>`, sem a rede). O
resultado do WPS com a rede chega ao launcher pelo verbo `wps-status`.

Exemplo de um `state` (o mesmo texto que os testes dos dois lados leem e escrevem: `tests/net/test_netd.sh` e os
testes de `lume-core` `wifi.rs`):

```text
version 1
pid 640
radio on
device wlan0
state connected
ssid 43617361
ip 192.168.0.42
wps fail timeout
reply 8 ok
data 8 net 80 1 1 43617361
data 8 net 55 0 0 4f70656e
reply 9 fail auth
reply 10 ok
data 10 saved 43617361
```

e dos pedidos que geram as respostas 9 e 8: `connect ssid=43617361 psk=70617373776f7264 id=9 by=1234` (a senha
`password`, em hex) e `scan id=8 by=1234`.

**O `ssh-wifi` e o pedido `wake`** (decisão 8 da seção 20, aprovada em 2026-12-21): o launcher grava o
`settings.toml` (ou o código novo) e manda a linha `wake` em `/run/lume/ssh-wifi/cmd` (`lume-core`
`wifi::wake_ssh`); o laço do `ssh-wifi` acorda na hora e aplica. Como o pedido avisa as mudanças do usuário, e o
gancho do NetworkManager `91-lume-ssh-wifi` avisa as do Wi-Fi (interface que sobe, cai ou troca de endereço), o
laço agora dorme **60 s** entre as olhadas de segurança (eram 5 s): CPU parada com a opção desligada, sem
processo novo residente e nada no caminho do boot (o gancho só roda quando o NetworkManager muda uma interface, e
sai logo se o serviço não existe). O `state` do `ssh-wifi` (`option on|off`, `listen <endereço>|-`, `pid`) só é
regravado quando muda.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/net/` | pasta `root:game` `2750` | `lume-netd` (`svc_init`, a cada start) | `lume-ui`, `lume-ctl` | pasta do serviço: só `state` e `cmd`; o grupo `game` lê e não escreve nela | não tem | do start do serviço até parar (`stop_post` a apaga) |
| `/run/lume/net/cmd` | FIFO `root:game` `0620` | `lume-ui` (`Wifi` por `reqstate::Caller`), `lume-ctl net <pedido>` (o `connect` só no launcher) | `lume-netd` (`read` na fd 3, um pedido por vez) | uma linha: `connect ssid=43617361 psk=70617373776f7264 id=9 by=1234`, `forget ssid=78 id=10`, `scan`, `wps-cancel` | os pedidos de `version 1` | do start do serviço até parar; a senha só viaja nesta linha |
| `/run/lume/net/state` | arquivo `0640` `root:game`, trocado inteiro | `lume-netd` (o daemon e o job do WPS, por `svc_compose`) | `lume-ui` (as respostas), `lume-ctl status net` e `watch` | o exemplo acima | `version 1` (`wifi::VERSIONS`); outra versão: indisponível, registrada uma vez | do start do serviço até parar |
| `/run/lume/ssh-wifi/` | pasta `root:game` `2750` | `ssh-wifi watch` (cria no start, apaga no TERM) | `lume-ui` e o gancho do NetworkManager (só a FIFO `cmd` dentro dela) | pasta do serviço: `state` e `cmd`; o grupo `game` lê e não escreve nela | não tem | enquanto o `watch` roda |
| `/run/lume/ssh-wifi/cmd` | FIFO `root:game` `0620` | `lume-ui` (`wifi::wake_ssh`, ao salvar a opção e ao gerar código novo), o gancho `91-lume-ssh-wifi` do NetworkManager | `ssh-wifi watch` (`read -t 60` na fd 3; qualquer linha acorda, o pedido definido é `wake`) | `wake` | não tem | enquanto o `watch` roda; sem serviço o pedido volta "service not running" (o launcher ignora) |
| `/run/lume/ssh-wifi/state` | arquivo `0640` `root:game` | `ssh-wifi watch` (só quando muda) | `lume-ctl status` (ainda sem linha própria) | `version 1`, `pid 3551`, `option on`, `listen 192.168.0.40` | `version 1` | enquanto o `watch` roda |
| `/run/lume/ssh-wifi.pid` | arquivo (interno) | `ssh-wifi` | `ssh-wifi` | `3551` | não tem | enquanto o `dropbear` da Wi-Fi roda |
| `/run/lume/ssh-wifi.addr` | arquivo (interno) | `ssh-wifi` | `ssh-wifi` | `192.168.0.40` | não tem | enquanto o SSH por Wi-Fi escuta |
| `/run/lume/ssh-wifi.applied` | arquivo (interno) | `ssh-wifi` | `ssh-wifi` | o código aplicado a `console` (8 caracteres de 32) | não tem | até o SSH por Wi-Fi parar |
| `/run/lume/vm-net.addr` | arquivo (interno) | `vm-net` (só na imagem `vm`) | `vm-net` | `10.0.2.15` | não tem | só na `vm` |

Uso interno do `lume-netd` em `/run/lume/net-work/` (`0700`): `svc.pid`, `p.<peça>` (as peças do `state`: `radio`,
`base`, `wps`, `replies`), `state.lock`, `backup.<pid>`, `wps.state` (`running <prazo>`, `ok <hex> <0|1>`,
`fail <timeout\|refused\|cancelled\|nodevice\|error>`), `wps.pid`, `wps.cancel`, `wps.fifo`. O que ficou no cartão
não mudou: `ROMS/system/network/<hex>.wifi` (`ssid <hex>` e `psk <senha>`), `radio` e os `*.txt` do usuário.

## 9. Cartão: `lume-card` e `card2`

Serviço `/usr/libexec/lume/card` (OpenRC `lume-card`, root) no contrato (tarefa 3.4): lê a FIFO `cmd`, parado
no kernel (sem laço, sem temporizador, CPU zero), e chama o tratador `card-event` para cada linha; `card2` é o
trabalhador de "Instalar no cartão 2" e de "Formatar cartão 2". Cliente Rust: `lume-core` `cardreq.rs` (`request_in`, `ask_plan`,
`read_plan`, `ask_card2`, `read_card2_status`, `read_trim_status`). Variáveis: `CARD_DIR`, `CARD_PARTS`,
`CARD_PID`, `CARD2_WORK`, `CARD2_PID`, `CARD_TRIM_PID`. A pasta `/run/lume/card/` é `root` `0755` (todos leem o
estado) e só a FIFO é do grupo `game`. Os marcadores em `ROMS/system/card/` (`check-next-boot`, `last-*`) são do
cartão e não entram aqui: o `lume-ui` grava o `check-next-boot` direto, antes do reinício, e o initramfs o lê (a
"Otimizar agora" e o reparo do BOOT, launcher-adjustments 15.4 e 15.12, seguem como eram).

O estado tem quatro escritores (o tratador, o trabalhador do `trim`, o `slot2` e o `card2`, processos diferentes): cada chave é
uma parte (um arquivo de uma linha em `/run/lume/card-work/`) e o `state.sh` (`state_publish`) escreve o estado
inteiro a partir das partes, sob um trinco (a mesma regra do áudio, seção 4). Exemplo congelado (lido pelo
`cardreq.rs` e escrito pelos testes `tests/card/test_card.sh` e `test_card2.sh`):

```text
version 1
card2 ok 63887458304
plan part 3758096384
trim ok 1288490188
pid 812
```

`trim` e `card2` valem `running`, `ok <bytes>` ou `fail <motivo ou código>`; `plan` vale `all <bytes>`, `part
<bytes>`, `none 0` ou `fail <motivo>`; a chave que nunca foi posta não está lá. `pid` é o do serviço (o
`card-event` o recebe em `CARD_PID`): um `state` deixado por um serviço que morreu lê como "parado". O resultado de
um pedido anterior fica no `state` até o serviço responder o novo (o `card2` vai para `running` na hora; o plano
só depende da tabela de partições, que não muda com o console ligado, então o launcher lê o que houver).

### 9.1 Cartão 2 em uso: chaves e pedidos (congelados)

Quem atende é o `/usr/libexec/lume/slot2` (um trabalho por processo, um de cada vez), chamado pelo `card-event`. A versão
continua `1`: são chaves novas, que o leitor antigo ignora, e as antigas não mudam.

- **Quando o slot é olhado:** uma vez no início do serviço (depois da primeira tela) e a cada linha vazia no `cmd`, que o
  udev escreve quando um cartão entra ou sai (`91-lume-card2.rules`, `card-event wake`). Só com um cartão em uso, ou um
  trabalho nele, o serviço também acorda a cada 10 s para ver se o kernel passou o sistema de arquivos para só leitura.
- **O `lume-run` encerra o jogo do cartão 2 assim que o `slot2` deixa de ser `ready` ou o `slot2-id` muda.** Por isso o
  `slot2` só sai de `ready` com a trava `game` na mão (menos num cartão que saiu ou falhou), e um serviço que recomeça
  adota o cartão ainda montado, com o mesmo `slot2-id` e sem publicar outro valor antes. Parar só o serviço não desmonta o
  cartão nem muda as travas; quem desmonta é o desligamento (`slot2 stop`).
- **Índice:** depois de cada `ready` roda `/usr/libexec/lume/index-card2 scan`; antes de cada `umount`, `index-card2 stop`.
  Sem o programa, nada disso roda. Uma varredura que não para não é falha: quem decide é o `umount` (`busy`).
- **Cópia antes do reparo (`second-card`, 2.14):** se o `fsck.exfat -n` acha erro (não só a marca de sujo), `saves/` e `states/` do cartão 2 vão antes para `/storage/recovery/card2-<identidade>-<data>-<n>/`, inteiros ou nada, com até 2 min e só se sobrarem 256 MiB no cartão 1. Depois do reparo, e antes de qualquer gravação, cada arquivo é comparado com a cópia pelo conteúdo. Nada mudou: a cópia sai. Mudou, ou o cartão não pôde ser reparado: ela fica, e só o usuário a apaga. Um cartão sem reparo, posto de novo com o mesmo conteúdo, não deixa outra: vale a primeira. Sem cópia, a comparação é só por nome e tamanho.
- **Exame do cartão em uso (`check-card2`):** um cartão que falha não avisa ninguém, e o que está na memória ainda abre e
  lista. O `lume-run` pede o exame depois de cada jogo do cartão 2 e quando um state não é gravado; o `savesync`, quando o
  `sync` de um save ou state dele dá erro (o arquivo aparece na memória, e o jogo o dá por salvo); o painel Cartão, ao
  abrir, no máximo uma vez por minuto. Grava 4 KiB em `system/lume/card-check.tmp`, lê de volta sem passar pela memória e
  apaga. Um arquivo com esse nome que não seja do Lume não é tocado. Com menos de 1 MiB livre, o cartão só é lido: cheio
  não é ruim. Limite de 8 s, e mais enquanto o cartão move dados (uma cópia grande). Falhou: `check-card2 fail read` no `state`, e outro
  exame 2 s depois. Falhou de novo: `slot2 refused read`, o jogo aberto termina e o cartão é desmontado. Um cartão bom não
  muda o `state`. Uma remoção pedida no meio espera o exame; a remoção e o desligamento não esperam um que travou, e não
  há um segundo com o primeiro travado. Se o pedido veio de um `sync` que deu erro (`card-slot2/unsaved`, escrito pelo
  `savesync-event`) e o cartão responde, sai `slot2-unsaved`: o jogo continua, e o jogador é avisado para gravar de novo.
- **O `sync` do cartão 2 é o `lume-cardid --sync <pasta>`, nunca o `sync -f`:** o `sync -f` do busybox sai com 0 mesmo quando o
  `syncfs` falha (visto no R36S em 2026-12-29: gravação perdida, saída 0). O kernel conta cada perda uma vez só, a quem
  perguntar primeiro, e um `sync -f` no cartão 2 gastaria essa resposta. Por isso o `savesync` e o `slot2` guardam o erro em `unsaved`,
  também quando o `sync` só volta depois do limite de tempo, e a remoção espera a trava do `savesync` antes de olhar a marca.
  O `lume-run`, no fim de um jogo, não escreve a marca: ele mesmo avisa, se o `sync` dele falhar em até 10 s. A remoção pergunta também ao dispositivo (`fsync` da
  partição), que conta à parte as perdas da FAT e das pastas. Saída: 0 gravado, 1 uma gravação se perdeu, 3 a pasta não abre.
- **Remoção com uma gravação perdida:** responde `fail write`, o cartão continua em uso e é examinado, e o jogador é avisado para
  gravar de novo (`slot2-unsaved`). Só um pedido feito depois disso chega a `safe`. No desligamento ninguém pode gravar de
  novo: a perda vai para o `events.log`, e o cartão é desmontado.
- **Formatar (`format-card2`, `second-card` D16):** o `card2 format`, com as recusas de "Instalar" que não dependem do sistema
  em uso, conferidas antes de soltar o cartão e de novo antes da primeira gravação. Uma partição exFAT ("ROMS SD2") de 16 MiB até o fim;
  tudo antes dela é zerado, então nenhum boot antigo sobra. Três etapas (tarefa `format2`): partição, conferência (zeros,
  tabela e `fsck.exfat -n`, relidos do cartão) e, já no `slot2`, a montagem com as pastas e um `.lume-card` novo. Até a
  conferência passar, a assinatura do disco é `FMT2`, que o `slot2` recusa (`badfs`); depois vira uma ao acaso, nunca a do
  Lume. Um corte deixa um cartão recusado, que pode ser formatado de novo.
- **Limites de tempo:** `sync`, `umount`, descarga e leituras têm limite, então a remoção sempre responde (no pior caso em
  cerca de 3 minutos). Um `umount` que desmontou mas não voltou do kernel responde `fail write` e deixa `slot2 ejecting`:
  o cartão ainda não pode sair. Enquanto ele não volta, os outros pedidos respondem `busy`.

```text
version 1
card2 ok 63887458304
eject-card2 fail game
plan part 3758096384
slot2 ready
slot2-fs exfat
slot2-id 3f9c0a17be52d846 42
slot2-size 63864569856
trim ok 1288490188
pid 812
```

| Chave | Valor | Está no `state` quando |
|---|---|---|
| `slot2` | o que o cartão é agora (tabela abaixo) | depois da primeira olhada no slot, sempre; sem ela, o cartão 2 não é usado |
| `slot2-fs` | `exfat` ou `vfat` (FAT32) | há um cartão e o formato dele é um dos dois, também num recusado |
| `slot2-size` | bytes do cartão inteiro | há um cartão, em qualquer estado |
| `slot2-id` | `<id> <contador>` do `.lume-card` (9.2) | só com `slot2 ready` |
| `slot2-repair` | `<sumidos> <mudados> [<pasta>]`: arquivos de `saves/` e `states/` que o reparo do exFAT tirou ou mudou; `unknown [<pasta>]`: não deu para comparar. A pasta, em `/storage/recovery/`, tem a cópia de antes do reparo; sem ela, não há cópia | com `slot2 ready`, se o reparo desta montagem mexeu neles, e com `slot2 refused` se ficou uma cópia; o launcher avisa e repete na nota do painel Cartão (`cardreq::read_card2_seen`). Some quando o serviço recomeça |
| `slot2-unsaved` | `<uptime em centésimos> io` ou `full`: a última gravação de um save ou state que não chegou ao cartão (`full`: por falta de espaço), com o cartão respondendo bem no exame. Quem mostra o aviso primeiro, o `lume-run` sobre o jogo ou o launcher, guarda o valor em `card2-told`, e cada falha é dita uma vez | só com `slot2 ready`, da falha até o cartão sair de uso |
| `eject-card2`, `mount-card2`, `format-card2` | resultado do último pedido com esse nome: `running`, `ok` ou `fail <motivo>` (`format-card2 ok <bytes>`: o cartão formatado) | do pedido até o próximo igual, ou até entrar outro cartão. Uma formatação que começa tira o `card2` da instalação anterior, e o contrário |

A chave `check-card2 fail read` só existe entre um exame que falhou e o segundo; com ela, o espaço livre não é mostrado.

O espaço livre **não** está no `state`, porque muda a cada gravação: quem o mostra pergunta ao sistema de arquivos de
`/storage2` com o cartão em `ready`.

**Ordem de escrita.** O `trim` e o `card2` também publicam o `state`, a qualquer momento. Por isso o serviço põe
`slot2-fs`, `slot2-size` e `slot2-id` **antes** de `slot2 ready`, e tira o `ready` **antes** de tirar os outros.

| `slot2` | Sentido | O cartão pode ser tirado? |
|---|---|---|
| `absent` | sem cartão (também depois de tirar um que estava `safe`) | — |
| `mounting` | sendo montado | não |
| `checking` | exFAT sujo em verificação, antes de montar | não |
| `ready` | montado em `/storage2`, em uso | não |
| `refused <motivo>` | não pode ser usado como está; nada foi gravado nele | sim |
| `ejecting` | sendo liberado, ainda não pode sair | não |
| `safe` | desmontado, pode ser tirado. Fica até o cartão sair ou um pedido voltar a usá-lo, também se o serviço recomeçar | sim |
| `gone` | saiu sem aviso, em uso. Fica até entrar outro cartão | — |
| `formatting <etapa> <total>` | `format-card2` em andamento (as etapas também estão na tarefa `format2` do progresso) | não |
| `installing` | `build-card2` em andamento (as etapas estão na tarefa `card2` do progresso) | não |
| `failed <motivo>` | formatação ou instalação interrompida: o cartão não tem nada que sirva, e o pedido pode ser repetido | sim |

`safe` **só** é escrito depois de um `umount` que funcionou, e `eject-card2 ok` só junto dele. Se a remoção falha, o
`slot2` volta a `ready` e o motivo vai em `eject-card2 fail <motivo>`.

| Pedido | Efeito | Aceito em |
|---|---|---|
| `eject-card2` | grava o pendente e desmonta: `ejecting`, depois `safe` | `ready` (em `safe` responde `ok`) |
| `mount-card2` | volta a usar o cartão sem tirá-lo: `mounting`, depois `ready` ou `refused` | `safe`, `refused`, `failed` (em `ready` responde `ok`) |
| `format-card2` | desmonta, formata em exFAT só para jogos e monta: `formatting`, depois `ready` ou `failed` | qualquer um com cartão, menos durante outro trabalho nele |
| `check-card2` | examina o cartão em uso; dois exames com falha: `refused read` | `ready` (nos outros, nada) |
| `build-card2` | instala o Lume nele, com o resultado em `card2`. Com o cartão em uso, desmonta-o antes: `installing`, depois `ready` ou `failed` | idem |

Nenhum leva argumento. Um pedido igual ao que está rodando é descartado com um evento; outro pedido durante um
trabalho no cartão 2 responde `fail busy`. Uma recusa não grava nada e não muda o `slot2`.

**Motivos** (`cardreq::Reason`): uma palavra, a mesma em `slot2 refused`, `slot2 failed` e nos `fail` de `card2`,
`eject-card2`, `mount-card2` e `format-card2`. Os códigos que o `card2` já usa não mudaram. Uma palavra desconhecida
(serviço mais novo) lê como `other`, e continua sendo uma recusa.

| Motivo | Sentido | Usar | Remover | Formatar e instalar |
|---|---|---|---|---|
| `badfs` | nem exFAT nem FAT32, sem partição, ou uma formatação que não terminou | sim | | |
| `size` | o sistema de arquivos ou a partição passa do fim do cartão (capacidade falsa, ou a imagem de um cartão maior): o kernel monta assim mesmo, e o que for gravado lá se perde | sim | | |
| `damaged` | a verificação não conseguiu reparar | sim | | |
| `readonly` | o cartão só deixa ler (trava ou cartão gasto) | sim | | sim |
| `read` | erro de leitura, ou leitura que muda de uma vez para outra | sim | | sim |
| `system` | é o cartão do sistema | sim | | sim |
| `samecid` | outro cartão, com o mesmo identificador de fábrica (CID) do cartão do sistema: não dá para distinguir os dois | sim | | sim |
| `notsd` | não é um cartão SD | sim | | sim |
| `nocard` | sem cartão no slot 2 | sim | sim | sim |
| `game` | um jogo do cartão 2 está aberto | | sim | sim |
| `copy` | há arquivos sendo copiados, movidos ou removidos nele | | sim | sim |
| `pc` | o PC está com ele aberto pelo cabo (MTP) | | sim | sim |
| `busy` | o `umount` disse que está em uso, ou há outro pedido em andamento | sim | sim | sim |
| `mounted` | uma partição dele está montada em outro lugar | sim | | sim |
| `small` | não cabe o sistema; para formatar, menos de 80 MiB | | | sim |
| `source` | o sistema em uso não serve de origem, ou falta na `BOOT` dele o kernel ou o device tree do GA36 | | | só instalar |
| `write` | uma gravação falhou | sim | sim | sim |
| `verify` | o que foi gravado não confere na leitura | | | sim |
| `gone` | o cartão saiu no meio | sim | sim | sim |
| `other` | qualquer outro | sim | sim | sim |

### 9.2 `.lume-card`: a identidade do cartão 2 (congelado)

Arquivo oculto na raiz do cartão 2 (`cardmark.rs`, `Root::mark`), com três linhas nesta ordem:

```text
version 1
id 3f9c0a17be52d846
count 42
```

- **`id`:** 16 dígitos hexadecimais minúsculos, ao acaso, feito uma vez por cartão. Formatar faz outro.
- **`count`:** decimal, de 1 a 999999999, sem zero à esquerda (o shell leria octal). Sobe 1 a cada montagem como cartão
  2, em qualquer console. Depois do último, um `id` novo com `count 1`.
- **Inteiro ou nada:** arquivo ausente, cortado, com mais de 512 bytes, de outra versão ou com qualquer linha fora do
  formato vale "sem identidade", e a montagem grava um `id` **novo** com `count 1`. Metade de um arquivo nunca é
  aproveitada, para um par antigo não voltar. Linhas depois das três são ignoradas.
- **O que o par não vê:** uma gravação feita por um PC, ou por um console que usou o cartão no slot 1. Um par igual não
  prova sozinho que o cartão não mudou; a suspensão compara também a impressão do sistema de arquivos (9.5).

| Lado | O que faz | De onde |
|---|---|---|
| `lume-card` (shell) | único escritor: lê, soma 1 e grava logo depois de montar, antes de qualquer outra gravação (temporário oculto na raiz, `sync`, `mv`) | `/storage2/.lume-card` |
| `lume-cardid --card2` (C) | lê ao suspender e ao acordar, sem o cache do kernel; é uma parte da impressão (9.5) | o dispositivo cru |
| `lume-ui`, `lume-index` | não abrem o arquivo: leem `slot2-id` | `/run/lume/card/state` |

Leitura em shell (`$1` é o arquivo; `id` vazio = sem identidade; o teste
`cardmark::tests::the_shell_reads_the_same_pair` roda estas linhas):

```sh
id= n=
{ read -r k v && [ "$k $v" = "version 1" ] && read -r k id && [ "$k" = id ] &&
	read -r k n && [ "$k" = count ]; } < "$1" || id=
case $id in *[!0-9a-f]*) id= ;; esac
case $n in '' | 0* | *[!0-9]* | ??????????*) id= ;; esac
[ ${#id} = 16 ] || id=
```

### 9.3 Quem está usando o cartão 2: as travas (congelado; o `lume-run` as usa a partir da 2.4)

Um `umount` que funciona não prova que ninguém precisa do cartão: um jogo de cartucho pode não ter nenhum arquivo aberto. Por
isso quem usa o cartão 2 segura uma trava (`flock`) num arquivo de `/run/lume/card/use/`: `game` (o `lume-run`, do antes de
abrir ao fim do jogo), `copy` (o `lume-ui`, no Armazenamento, do começo ao fim de cada trabalho, também num que só mexe no cartão 1) e `pc` (o `umtprd`, tarefa 2.6: só durante um pedido do PC
que toca o cartão 2, do anúncio de um arquivo ao fim da cópia dele). O `lume-card` cria a pasta
(`root:game` `0750`) e os três arquivos (`root:game` `0660`), vazios, antes de criar o `cmd`; ninguém os apaga nem troca.

- **Quem usa:** abre o arquivo com `O_CLOEXEC`, pega a trava **compartilhada** sem esperar, e **só depois** lê o `state`. Só
  segue com `slot2 ready`; senão, solta. A trava que não vem quer dizer que o cartão está saindo: não abre o jogo.
- **Quem libera** (`eject-card2`, `format-card2`, `build-card2`): pega as três **exclusivas** sem esperar, antes de mudar o
  `slot2`, e as segura até o fim. A que não vem dá o motivo: `game`, `copy` ou `pc`.
- Nessa ordem, não há instante em que um jogo comece e o cartão saia ao mesmo tempo. O kernel solta a trava de um programa
  que morreu, então nenhuma fica presa.
- **Retirada sem aviso:** o serviço não espera trava nenhuma. Ele muda para `gone`; o `lume-run`, que vigia o `slot2` durante um
  jogo do cartão 2, encerra o jogo quando o valor deixa de ser `ready`.

### 9.4 Canais

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/card/state` | arquivo, trocado inteiro (rename) | `card-event` (a partir das partes: `publish`, `set_part`), `slot2` (as chaves da 9.1), `card2` (a chave `card2`) | `usb-gadget` (`card2_watch`), `lume-ui` (`app.rs`, `cardreq::read_plan` e `read_card2_status`; `app/slot2.rs` e `watch.rs`, `read_card2_seen`), `lume-ctl status` | as linhas do exemplo acima | `version 1`; outra versão = serviço indisponível (registrado uma vez) | do start do serviço até parar; apagado ao parar |
| `/run/lume/card/cmd` | FIFO `root:game` `0620` | `lume-ui` (`app.rs`: `plan-expand` ao abrir o painel com espaço sobrando, `build-card2` e `format-card2` ao confirmar; `app/slot2.rs`: `eject-card2` e `mount-card2`), `lume-ctl card <pedido>` | `lume-card` (`card`, `read` bloqueado; um tratador `card-event request <verbo>` por linha) | uma linha: `trim`, `plan-expand`, `build-card2`, `format-card2`, `check-card2`, `eject-card2` ou `mount-card2`; outro verbo, ou um verbo com argumento, é recusado com o evento `card FAIL refused request: <nome>`. Uma linha vazia (udev, `slot2`) manda olhar o slot 2 | não tem (os verbos são os de `cardreq::Verb`) | do start do serviço até parar; sem resposta no canal (o resultado é o `state`) |
| `/run/lume/card-work/` | pasta (root, `0700`) | `lume-card` (cria e limpa no start) | `state_publish` | as partes do `state`, mais a pasta `.lock` enquanto um escritor publica | não tem | do start do serviço |
| `/run/lume/card-work/{trim,plan,card2}` | arquivos (rename), uma linha | `card-event` (`trim`: o trabalhador do `trim`; `plan`; `card2` = `running` ao aceitar o pedido), `card2` (o fim) | `state_publish` | `ok 1288490188`, `part 3758096384`, `running`, `fail write`... (o texto cortado ao ASCII imprimível, sem espaço nas pontas) | não tem | da primeira vez que a chave é posta até o serviço parar ou recomeçar |
| `/run/lume/card-work/{slot2,slot2-fs,slot2-size,slot2-id,slot2-unsaved,check-card2,eject-card2,mount-card2,format-card2}` | arquivos (rename), uma linha | `slot2` (e o `card2`, `format-card2` e o `slot2` de uma formatação) | `state_publish`, `lume-card` (`slot2`) | os valores da 9.1 | não tem | como na 9.1 |
| `/run/lume/card/use/{game,copy,pc}` | arquivos vazios `root:game` `0660`, para `flock` | ninguém (só a trava) | `slot2`, `lume-sleep` (`copy`), e quem usa o cartão 2 (9.3) | vazio | não tem | do start do serviço; não saem quando ele para |
| `/run/lume/card-slot2/` | pasta de trabalho (root, `0700`) | `slot2`, `savesync-event` (`unsaved`: `io` ou `full` e o `slot2-id` do cartão, uma gravação dele que se perdeu e que o jogador ainda não sabe; a de outro cartão fica para quando ele voltar) | `slot2`, `savesync-event` (`id`), `lume-card` (`late`), `lume-sleep` (`lock`, que ele segura durante a suspensão; `job`, `asleep`) | `lock` (um trabalho por vez), `waiting`, `job`, `seen` (`<CID> <diskseq>` do cartão olhado por último), `id` (o `slot2-id` do cartão montado), `safe` (o `<CID> <diskseq>` e o formato do cartão liberado: um serviço que recomeça não o monta; sai na retirada e no uso de novo), `late` (um comando que não voltou no limite), `asleep` (a impressão, durante a suspensão), `stale` (o cartão mudou durante o sono: o disco é relido antes de montar), `unprotected` (o console dormiu sem proteger o cartão), `woke` (a hora em que o console acordou com o cartão em `safe`) e temporários | não tem | do primeiro trabalho até desligar |
| `/run/lume/card-trim.pid`, `/run/lume/card2.pid`, `/run/lume/card2/` | arquivos e pasta de trabalho | `card-event` (pids dos trabalhadores), `card2` (a pasta) | `card-event` (evita dois trabalhos ao mesmo tempo), `lume-sleep` (não suspende com o `card2.pid` vivo) | pid; a pasta guarda os arquivos temporários do `card2` | não tem | enquanto o trabalhador roda |
| `/run/lume/card2-fake/` | pasta de teste (`root:root` `0700`), com o arquivo `switch` (`0600`) e a pasta `img/` (`0700`) | só `tests/device/card2_fake.py`, do PC | `slot2.sh` (`slot2`, `card2`, `lume-card`, `card-event`) | `switch`: uma linha, `/dev/loop5` (9.6) | não tem | só durante um teste; nenhuma imagem a cria |

### 9.5 A suspensão com o cartão 2 (`second-card` D12)

O `lume-sleep` chama o `slot2`, que faz tudo o que toca no cartão. Os dois trabalhos usam a trava `card-slot2/lock`, que o
`lume-sleep` pega (descritor 9) antes de pedir aos clientes e solta logo depois do `wake`. Com ela presa, a conferência de
10 s do `lume-card` não toma o cartão só leitura por um cartão com defeito.

**Com uma cópia em andamento** (a trava `use/copy` presa, com ou sem cartão 2; o app e o `lume push` tocam o arquivo dela enquanto trabalham), o `lume-sleep` não suspende: guarda o pedido
(evento `suspend request kept: files are being copied`), espera o fim e aí suspende. O launcher renova a data do
arquivo da trava enquanto a cópia avança; 10 min sem avanço, e ela deixa de segurar o sono. **Só o sono espera:** o botão
segurado por 2 s e o desligamento por bateria crítica (`lume-power`) não olham a trava, e o aviso de bateria baixa aparece
por cima da cópia. Uma cópia cortada assim é desfeita ou terminada no começo seguinte do launcher.

| Trabalho | O que faz |
|---|---|
| `slot2 sleep` | para o scan da lista, `sync` do cartão, remonta **só leitura** (5 tentativas) e guarda a impressão em `asleep`. Sai com erro se um comando no cartão não volta: o `lume-sleep` então só sincroniza o cartão 1 e desliga o `sync` do kernel (`/sys/power/sync_on_suspend`) naquela suspensão. Vale também com o cartão já fora da tabela de montagem, se `card-slot2/late` existe (um comando que não voltou) |
| `slot2 stop` (desligamento) | desmonta o cartão, ou o deixa só leitura. Um segundo `stop` espera o primeiro. Um cartão só lento é esperado além do limite enquanto o contador do disco (`stat`) anda, até 10 min; depois de 3 s a tela de desligar diz que grava no cartão 2, e o log ganha `shutdown OK waiting for card 2 to be written`. Sai com `124` se um comando no cartão passou do limite dele, o disco parou de avançar e ele não volta, e com `75` se outro trabalho ainda usa o cartão normalmente. Com `124`, a sessão (ou o `lume-sleep`, quando a sessão não desliga em 30 s) chama `poweroff -n -f` (ou `reboot -n -f`), porque o `init` esperaria para sempre pelo `sync` de tudo. **Só com o cartão 1 já só leitura** (`end_direct` do `lib.sh`): quem ainda tem arquivo dele aberto é encerrado antes, e se ele não fica só leitura vale o desligamento comum |
| `slot2 wake slept` | compara o disco (`<CID> <diskseq>`) e a impressão. Outro cartão, ou nenhum, é sabido na hora; um que não responde é tentado por 10 s, com o jogo parado. Igual: gravável de novo, sem publicar nada |
| `slot2 wake awake` | o kernel recusou a suspensão: só desfaz |

**A impressão** é a linha do `lume-cardid --card2 <partição>`, lida sem o cache do kernel: o par do `.lume-card`, o setor de
boot (sem a marca de sujo e a porcentagem de uso), a alocação (o bitmap do exFAT; a primeira FAT, até 64 MiB, e o FSInfo no
FAT32) e as entradas da raiz e das pastas de `saves`, `states`, `logs` e `system` (256 pastas no máximo). O conteúdo das ROMs
não entra. Sem impressão antes do sono, o cartão conta como mudado.

| Cartão 2 ao acordar | `slot2` | O que acontece |
|---|---|---|
| o mesmo, igual | continua `ready`, com o mesmo `slot2-id` | o jogo segue |
| gravado por outro aparelho | `gone`, depois `mounting` e `ready` (outro `slot2-id`) | o jogo termina, nada da memória vai ao cartão, ele é lido de novo |
| outro cartão | `gone`, depois o do cartão novo | idem; nada do antigo é gravado no novo |
| retirado | `gone` | o jogo termina, os jogos dele saem da lista |
| não volta a ser gravável | `refused read` | nunca fica só leitura em uso |
| em `safe` antes do sono | `safe` | não é montado sozinho, mesmo que o kernel crie outro disco para ele nos 10 s depois de acordar |

O `gone` sai antes de o console continuar a acordar; o fim do jogo, o `umount` e a nova montagem seguem em segundo plano, com a
trava. Se um programa ainda segura a montagem antiga, o cartão fica em `refused busy`: montar de novo devolveria o que o kernel
lembra dele. **O console nunca reinicia por causa do cartão 2.**

**Um trabalho em andamento** (montar, reparar, liberar, instalar): o `lume-sleep` espera 5 s e, se ele não acaba, guarda o
pedido (`/run/lume/sleep.card2-wait`): a tela diz que o cartão 2 está em uso, o console fica ligado e dorme sozinho quando
o trabalho termina. Um novo toque curto no botão depois do aviso cancela o pedido (`stay <n>`), e a tela diz "Suspensão cancelada"; o launcher parado, que também pede para dormir, não cancela nada. O desligamento, pelo botão ou por bateria fraca, não espera por ele (o `slot2 stop` desiste em 10 s). Se for o mesmo trabalho 30 min depois (o reparo mais longo, com a cópia dos saves, leva até 28), está preso: o console dorme sem essa proteção, e na volta o cartão conta como trocado (`card-slot2/unprotected`). Sem
cartão 2, nada disto roda.

### 9.6 Cartão 2 falso: a chave de teste (second-card D22)

Para testar o cartão 2 sem pôr um cartão no console, o `slot2.sh` aceita no lugar dele um dispositivo `loop`. **A chave só tira
o slot real de uso, nunca afrouxa a verificação de um cartão de verdade:** com a pasta `/run/lume/card2-fake/` presente,
mesmo vazia ou errada, o `mmcblk1` não é lido, montado, reparado, formatado nem usado para instalar. O cartão 2 passa a ser o
`loop` da chave, ou nenhum (`absent`, e os pedidos respondem `fail nocard`). Sem a pasta, nada muda.

A chave só vale com tudo isto junto; qualquer outra coisa é "sem cartão":

- a pasta, a `img/` e os arquivos são de `root:root`, com os modos da tabela acima, e nenhum é um link;
- `switch` é um arquivo comum, com um só nome, e o conteúdo é exatamente `/dev/loopN` e o fim de linha (N sem zero à
  esquerda, até 6 dígitos);
- `/dev/loopN` é um dispositivo de bloco `7:N`, o mesmo número que o kernel dá em `/sys/class/block/loopN/dev`;
- o arquivo por trás dele é `/run/lume/card2-fake/img/card-<16 dígitos hexadecimais>.img`: comum, `0600`, de `root:root` e
  com um só nome. Os 16 dígitos, depois de `4c554d4546414b45` ("LUMEFAKE"), são o CID do cartão falso.

O tipo SD é o único teste que o `loop` não faz. O resto da identificação (disco do sistema, CID igual, montado em outro
lugar) vale para ele, e a chave é lida de novo antes de cada passo que grava: se mudou no meio, o trabalho para. Cada mudança
dela vira um evento `card FAIL card2: test switch: ...` ([`docs/LOGS.md`](LOGS.md)).

**A ferramenta** é o `tests/device/card2_fake.py` (`start`, `card`, `pull`, `back`, `fail`, `nowrite`, `arm`, `put`, `dup`, `ask`, `expect`,
`end`; a ajuda está no começo do arquivo). Ela copia os saves e states do cartão 1 para o PC antes de começar e compara o
sha256 no fim. A imagem fica só na RAM. Se o PC some, o console limpa tudo sozinho depois de 30 minutos sem comando; um
reinício também acaba com o teste. No `nowrite` o que é gravado num lugar novo do cartão se perde e a leitura funciona, até o
sistema anotar a perda; aí o cartão volta a gravar.

**Como a retirada é imitada:** o arquivo do cartão é cortado a zero, dentro de um `tmpfs` que não aceita mais nada, então
toda leitura e gravação falha; depois o tamanho do `loop` vai a zero e ele é solto. O que isso **não** prova: a detecção
elétrica e o contato, o evento do udev de um cartão real, o dispositivo sumindo do `/sys` com o cartão montado, a leitura do CID
e do tipo SD de verdade, a velocidade, e o boot com um cartão no slot 2.

## 10. Relógio: `lume-clock` (pedido de acerto)

Serviço `clock-request run` (OpenRC `lume-clock`, root) no contrato (tarefa 3.4): lê a FIFO `cmd`, parado no
kernel (sem laço, sem temporizador, CPU zero). Cliente Rust: `lume-core` `clock.rs` (`request_at`,
`request_clock_set`, `read_status_at`). Variáveis: `CLOCK_REQ_DIR`, `CLOCK_PID`. A pasta é `root` `0755` (todos leem
o estado) e só a FIFO é do grupo `game`. A marca de "hora certa" (`ROMS/system/clock-set`) é do cartão e não entra
aqui. Como o pedido deixou de ser um arquivo, as checagens de arquivo (dono, tamanho, "mais de uma linha", "não é
arquivo comum") e a pasta `clock-work/` não existem mais: a FIFO só aceita escrita de root e do grupo `game`, e a
linha do contrato já é uma só, sem caractere de controle. Ficam as recusas da época: `not an epoch`, `out of range`
(mais de 11 dígitos ou depois de 2100), `before the build date`, e `could not set the time`.

A resposta mora na chave `result` do `state` e **nomeia o pedido que responde** (o leitor não apaga o estado
antes de pedir, como fazia com o `status`; uma resposta antiga nunca vale para o pedido novo). Exemplo congelado
(lido pelo `clock.rs` e escrito por `tests/clock/test_clock_request.sh`):

```text
version 1
result 1795000000 ok
pid 812
```

`result <época> fail <motivo>` quando recusa; `result - fail not an epoch` para uma palavra que não era época
(nenhum pedido do launcher casa com `-`).

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/clock/state` | arquivo, trocado inteiro (`run_write`) | `clock-request` | `lume-ui` (`read_status_at`, "Acertar a hora"), `lume-ctl status` | as linhas do exemplo acima; sem pedido ainda só `version 1` e `pid` | `version 1`; outra versão = serviço indisponível (registrado uma vez) | do start do serviço até parar; apagado ao parar |
| `/run/lume/clock/cmd` | FIFO `root:game` `0620` | `lume-ui` (`request_clock_set`, "Acertar a hora"), `lume-ctl clock set <época>` | `clock-request` (`read` bloqueado) | uma linha: `set 1766340000` (época em segundos UTC, só dígitos) | não tem | do start do serviço até parar; sem resposta no canal (o resultado é o `state`) |

## 11. Progresso das telas de carregamento

Pasta criada pela sessão (`session`: `mkdir`, `chown game:game`). Cliente Rust: `lume-core` `progress.rs`
(`Publisher`, leitura, `BootTracker`); o shell escreve pelo `progress` do `lib.sh` (`PROGRESS_DIR`).
Contrato em [`LAUNCHER.md`](LAUNCHER.md#protocolo-do-progresso-para-quem-programa-formato-congelado-launcher-adjustments-52).

**Onde isto fica no contrato (tarefa 3.4):** já segue as regras de estado do contrato (seção 19): cada arquivo é
trocado inteiro por rename e leva a versão (`v=1`; o leitor ignora outra), com o leitor e o escritor testados
sobre o mesmo texto (`progress::tests::the_text_the_shell_writes_is_read` e `tests/progress/test_progress.sh`).
Fica de fora do layout `state`/`cmd` de propósito: são vários escritores (`lume-run`, `lume-ui`, o `progress` do
`lib.sh` nos serviços em shell), um arquivo por tarefa, no formato `chave=valor` congelado do launcher, e nunca
há pedido (nenhum `cmd`). A pasta é a do serviço; o `lume-ctl` a mostra (uma linha por tarefa) e não manda nada.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/progress/<tarefa>` | arquivo por tarefa (temporário `.<tarefa>.tmp.<pid>` e rename) | `lume-run` (`load`, `exit`), `lume-ui` (`exit`, adotado), `session` (`power`), `card-event` (`trim`), `card2` (`card2`, `format2`), `slot2` (`format2`) | `lume-ui` (`loading::watch_tasks`, `Handover`), `lume-menu` (`holder.rs`) | linhas `chave=valor`: `v=1`, `state=run`, `bar=steps`, `step=2`, `total=4`, `text=ld_c2`, `title=ld_tcard2`, `expect=320`, `t=1234`, `pid=345` (e `unit=`, `bytes=`, `bytes_total=`) | `v=1`; outra versão é ignorada | enquanto a tarefa roda e até alguém a limpar. A pasta não existir = "ninguém lê": o publicador não faz nada |

As tarefas com tela própria (`LONG_TASKS`) são as que têm escritor: `trim`, `card2` e `format2` (o serviço do cartão), mais
`load`, `exit` e `power` (o `lume-run`, o launcher e a sessão). As tarefas `fsck`, `push` e `migrate` saíram da
lista e dos textos (nenhum código as escrevia; o `fsck` do cartão roda no initramfs, sem `/run`). A tarefa `index`
**não** entra: o `lume-index` não publica progresso (a tela "Atualizando as listas" é desenhada pelo próprio
launcher enquanto refaz as listas, sem arquivo); se a indexação passar a demorar a ponto de pedir tela, o
`lume-index` publica o arquivo `index` e a tarefa volta à lista, numa change à parte.

## 12. Logs e diagnóstico

`/run/lume/logs/` é a RAM dos coletores (`LOGS_RAM`), `lume-logd` (C, `aports/lume-logd/logd.c`) a descarrega
em `ROMS/logs/`. Pasta `1775` do grupo `game`; `events.pending` é `0666` (compartilhada). Cliente Rust:
`lume-core` `events.rs` (`append`, `append_in`; `lume-run/events.rs` o usa). Formato completo em
[`LOGS.md`](LOGS.md).

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/logs/events.pending` | arquivo, só acréscimo | todo serviço em shell (`event`, de `logs.sh`), `lume-logd`, `lume-power`, `lume-link`, `lume-run` (`events.rs`), `lume-core` `events::append` | `lume-logd` (`_drain` para `ROMS/logs/events.log`), `ppsspp-run` (procura um evento do jogo), PC (`dev_run.py`: lê os eventos novos) | `2026-12-21T17:16:09 458 usb OK network: up on usb0 (console 10.55.8.213, PC 10.55.8.214)` = `<hora> <boot> <categoria> <OK\|FAIL> <detalhe>` | não tem | do boot até ser descarregado |
| `/run/lume/logs/boot-n` | arquivo | `lume-logd` | todo escritor de evento (`boot_n`, `events::append_in`), `lume-run` (`events.rs`), `lume-power`, `ppsspp-run`, `hwinfo`, `selftest`, PC (`push.py`, `dev.py`, `battery_watch.py`) | `458` | não tem | do start do `lume-logd` (antes disso os eventos esperam em `power.early`) |
| `/run/lume/logs/boot-prev` | arquivo | `lume-logd` (`logd number`) | `lume-logd` (`logd boot`: os eventos do início, em segundo plano) | `457` (linha vazia no primeiro boot do cartão) | não tem | do start do `lume-logd` até o reboot |
| `/run/lume/logs/trace.pending` | arquivo, só acréscimo | `lume-logd`, `trace` de `logs.sh` | `lume-logd` (`_drain` para `trace/boot-<n>.log`) | `17:16:09 <texto>` | não tem | do boot até ser descarregado |
| `/run/lume/logs/metrics.pending` e `metrics.header` | arquivos | `lume-logd` (as amostras e o cabeçalho com as colunas) | `lume-logd` (`_drain` para `metrics/boot-<n>.csv`); PC (`link_match.py`) | CSV; o cabeçalho `time,...,bat_mah,bat_full_mah` | não tem | do boot |
| `/run/lume/logs/frontend.size`, `frontend.copy` | arquivos | `logs.sh` (`logs_flush`) | `logs.sh` | o tamanho já copiado do `frontend.log`; a cauda a copiar | não tem | durante a descarga |
| `/run/lume/logs/{kmsg.fifo,tick.fifo,snapshot.tmp,audio.mark,fps.mark,hw.txt}` | FIFOs e arquivos internos do `logd` | `lume-logd` (script `logd` e `logd.c`) | `lume-logd` | estado interno da coleta (kmsg, intervalo, instantâneo, marcas de áudio e de fps, o resumo de hardware) | não tem | enquanto o coletor roda |
| `/run/lume/logs/flush.lock` | arquivo vazio, só a trava (`flock`) | `lume-logd` (o filho da descarga segura a trava enquanto roda) | `logd stop` (ao desligar, espera até 5 s por ela) | sem conteúdo | não tem | da primeira descarga até o reboot |
| `/run/lume/hwsummary` | arquivo | `hwsummary` (OpenRC, no boot) | `hwinfo`, `bootlog`, `selftest`, o `motd` | `key value` por linha (o resumo do hardware) | não tem | do boot |
| `/run/lume/playlists.done` | arquivo vazio | `playlists-boot` (serviço `lume-playlists`, em segundo plano depois do primeiro quadro do launcher) | `selftest` | existe quando as listas do RetroArch deste boot ficaram prontas | não tem | do fim das listas até o reboot |
| `/run/lume/bootlog` (`bootlog.tmp`) | arquivo (rename) | `bootlog` (no fim do boot) | `selftest`, `selftest-device` | `/storage/logs/boot/boot-458.log` (o caminho do log do boot) | não tem | do boot |

## 13. Pasta de execução do launcher e do `lume-run`: `/run/user/1000/lume/`

O `lume-ui` e o `lume-run` dividem esta pasta (`paths::runtime()`, `$XDG_RUNTIME_DIR/lume`, `/tmp/lume`
sem a variável). O `lume-logd` e o PC a leem. Os sinais da seção 6 também moram aqui. Cliente Rust (tarefa 2.1):
`lume-core` `rundir.rs` (`launch`, `state`, `status`, `hud` e os caminhos de `link-core-options.opt`, `single-pak/`,
`state-info`, `state-slot`, `mesa/`, `mesa-ui/`), `loading.rs` (`loading-game`, `loading-cover`) e `steptimes.rs`.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/user/1000/lume/launch` | arquivo (`atomic::write`) | `lume-ui` (`launch.rs`, antes de sair com 64 ou 65) | `lume-run` (`launch.rs`: lê e apaga) | `key=value` por linha: `kind=game`, `system=snes`, `runner=retroarch`, `core=snes9x`, `quit=retroarch-cmd`, `timeout=3`, `card=2` (só num jogo do cartão 2; outro valor recusa a abertura), `link=member 10.55.8.214:55435 pads`, `arg=-L` ... | não tem | da saída da interface até o `lume-run` ler |
| `/run/user/1000/lume/state` | arquivo (`atomic::write`) | `lume-ui` (`state.rs`, ao sair e em `app.rs`), `selftest` | `lume-ui` (volta ao mesmo lugar), PC (`dev_game.py`), `selftest` | `screen=grid`, `dock=sys:nes`, `list=sys:nes`, `game_system=nes`, `game_path=...`, `game_card=2` (só num jogo do cartão 2), `filter=`, `settings=0` | não tem | da primeira saída do launcher até o reboot |
| `/run/user/1000/lume/status` | arquivo (`fs::write`, sem rename) | `lume-run` (`status()`) | `lume-logd` (`LUME_STATUS`, o estado do frontend), PC (`dev_game.py`, `scripts/dev/exit-timeline.sh`) | `ui`, `game:retroarch`, `off` | não tem | enquanto o `lume-run` roda |
| `/run/user/1000/lume/game-lock` | arquivo, trava do kernel (`flock`) | `lume-run` (`gamelock::GameLock`: trava compartilhada, de antes de o jogo abrir até o último processo dele sair; não no menu do RetroArch) | `lume-index --wait-game` (os serviços e o "Atualizar listas" do launcher), `lume-playlists` (`GAME_LOCK`): dormem no kernel enquanto há jogo | vazio; só a trava vale. Sem o arquivo ninguém espera, e um `lume-run` que morre solta a trava | não tem | do primeiro jogo do boot até o reboot |
| `/run/user/1000/lume/card2-told` | arquivo (rename) | `lume-run`, `lume-ui` (`cardreq::Unsaved::take`) | os mesmos (o save perdido que o jogador já sabe) | o valor de `slot2-unsaved` | não tem | da primeira falha até o reboot |
| `/run/user/1000/lume/card2-seen` | arquivo (`atomic::write`) | `lume-ui` (`app/slot2.rs`) | `lume-ui` (o que mudou no cartão 2 desde a última tela) | `last <slot2>`, `settled <slot2>`, `repair <slot2-repair>` | não tem | do primeiro estado visto até o reboot |
| `/run/user/1000/lume/hud` | arquivo | `lume-run` (`rundir::set_hud_shown`) | `lume-run` (`rundir::hud_shown`, de jogo a jogo) | `1` ou `0` (a barra de estado) | não tem | depois do primeiro Fn+barra; entre jogos |
| `/run/user/1000/lume/loading-game` | arquivo (rename) | `lume-ui` (`GameInfo::save`, ao abrir um jogo) | `lume-menu` (`holder.rs`, `GameInfo::load`), `lume-run` (`GameInfo::card_of_repeated`, `on_both`) | `name=<jogo>`, `system=<id>`, `mark=<cartão>` e um `both=<jogo>` por jogo que está nos dois cartões (o nome do jogo só vive aqui, em RAM, e nenhum log o copia) | não tem | do abrir do jogo até o próximo |
| `/run/user/1000/lume/loading-cover` | arquivo (rename) | `lume-ui` (`GameInfo::save`) | `lume-menu` (`GameInfo::load`) | binário: `LUMECOV1` e quatro `u16` (`w`, `h`, `content`) e os pixels RGB565 | magia `LUMECOV1` (versão 1 implícita) | idem; removido quando o jogo não tem capa |
| `/run/user/1000/lume/boot-steps-learned` | arquivo (marcador) | `lume-core` `steptimes.rs` (`learn_boot`) | `lume-core` (uma tentativa por boot) | vazio; só a existência vale | não tem | depois do aprendizado do boot |
| `/run/user/1000/lume/boot-first-frame` | arquivo (criado uma vez por boot) | `lume-ui` (`steptimes::mark_first_frame`, logo depois do primeiro quadro na tela) | `bootlog` (evento de fim de boot e log do boot) | segundos do `CLOCK_MONOTONIC`, uma linha: `16.874312` (ver [`LOGS.md`](LOGS.md#tempos-do-boot)) | não tem | do primeiro quadro do launcher até o reboot |
| `/run/user/1000/lume/mesa/` e `mesa-ui/` | pastas (cache do Mesa) | `lume-run` (`shadercache.rs`, copia do cartão e para o cartão ao redor de cada jogo; `mesa-ui` para a interface) | o Mesa do jogo (`MESA_SHADER_CACHE_DIR`) | arquivos de cache do Mesa (`mesa_shader_cache_db/...`) | não tem | do primeiro jogo do boot |
`link-*`, `single-pak/`, `state-info` e `state-slot` desta pasta estão na seção 6; `porthome.*`, `portsync.pid`,
`watch.*` e `rescan.*`, na seção 14.

**Partida de um runner nativo (LÖVE, `lume-link` 13.2).** Não há arquivo: quando o `launch` tem `link=` e o
runner tem um modo `how = "game"` em `runner_links` do catálogo, o `lume-run` põe a partida no ambiente do jogo:

| Variável | Escreve | Lê | Formato e exemplo | Existe quando |
|---|---|---|---|---|
| `LUME_LINK_ROLE` | `lume-run` (`linkrun::game_env`) | o jogo | `center` ou `member` | só no jogo aberto numa partida |
| `LUME_LINK_SERVER` | idem | o jogo | `<ip>:<porta>`: `10.55.237.17:55435` | idem |
| `LUME_LINK_NAME` | idem | o jogo | o modelo do console em maiúsculas: `R36S` | idem; ausente se o `state` do `lume-link` não diz o nome |

O contrato para quem faz o jogo está em `docs/LUME-LINK.md`, "Partida de jogos LÖVE".

### O launcher como serviço: `/run/lume/ui/`

Pasta criada pela sessão (`session`: o mesmo `mkdir` e `chown game:game` da pasta de progresso, sem
processo novo). Cliente Rust: `lume-core` `ui.rs` (`Request`, `serve`, `dir`); o lado do launcher em
`lume-ui` `app/control.rs` (`focus_system`, `focus_game`, `control`, `control_state`). Serve para um teste
(de aparelho ou de unidade) e para uma pessoa chegarem a um console ou a um jogo pelo nome, sem uma
sequência de botões que muda a cada ajuste de tela (lume-integration 4.3). O launcher recusa um pedido com
um diálogo, o menu do sistema, uma tarefa longa ou um jogo abrindo na tela, e com o console suspenso.

```text
version 1
pid 812
screen grid
dock sys:snes
list sys:snes
filter
game_system snes
game_path Game 0003.sfc
requests 2
last ok
```

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/ui/state` | arquivo, trocado inteiro (`contract::Service::write_state`) | `lume-ui` (só quando a tela ou o foco mudam) | `lume-ctl status ui`, testes de aparelho | as linhas do exemplo acima: `screen` (`dock`, `grid`, `settings`), `dock`, `list`, `filter`, `game_system`, `game_path`, `requests` (pedidos lidos desde o início) e `last` (`ok` ou `fail <motivo>` do último) | `version 1`; outra versão = serviço indisponível (registrado uma vez) | enquanto o launcher roda (a pasta é da sessão; sem a pasta, nada é escrito) |
| `/run/lume/ui/cmd` | FIFO `game:game` `0620`, criada pelo `lume-ui` | `lume-ctl ui focus snes`, `lume-ctl ui focus snes Game 0003.sfc`, `lume-ctl ui search mario` | `lume-ui` (`ui::serve`, `read` bloqueado numa thread) | uma linha: `focus <sistema>`, `focus <sistema> <arquivo>` (o resto da linha, com espaços) ou `search [<texto>]` | não tem | do início do launcher até a sessão acabar; sem resposta no canal (o resultado é o `state`) |

## 14. Saves e home dos ports

Scripts do pacote `lume-saves` (`savesync`, `persist`, `port-home`, `port-sync`) e `watch_tree`/`watch_wake`
do `lib.sh`. `port-home` e `port-sync` rodam como o usuário `game` e põem o estado em
`/run/user/1000/lume/` (variável `PORTHOME_RUN`), porque `/run/lume` é do root; os outros usam `/run/lume/`.

O `savesync` cuida também de `saves/` e `states/` do cartão 2, só com `slot2 ready` no `state` do `lume-card`. Ele vigia
essa pasta de estado: qualquer outro valor (o `ejecting` primeiro) refaz a lista sem o cartão 2 (0,2 s no teste). Com o
`lume-card` parado, ele segue com o cartão 2 que já usava enquanto a montagem e o aparelho forem os mesmos. Não
mantém arquivo aberto nem pasta como diretório atual no cartão, e um vigia do inotify não impede o `umount`; só um
`sync -f` ou um `find` em andamento pode dar `EBUSY` por um instante, e por isso quem desmonta tenta de novo por cerca de
1 s. Ele nunca cria pasta no cartão 2. O `sync` do cartão 2 roda à parte, um por vez e no máximo um à espera
(`/run/lume/savesync.card2-<slot2-id>` e `savesync.card2-next-<slot2-id>`, só travas, uma por cartão): um cartão 2 travado não segura os saves do cartão 1.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/watch.<nome>` (`savesync`, `persist`) | FIFO `0600` | `watch_tree` (cria); `watch_wake` (os tratadores `savesync-event`, `persist-event`) | `watch_tree` (`read -t` com `inotifyd`) | uma linha (`dirty`, `rescan`, `card2`) | não tem | enquanto o vigia roda; sem arquivo nada acorda |
| `/run/lume/rescan.<nome>` | arquivo vazio | `note_new_dir` (de `lib.sh`) | `watch_tree` | vazio | não tem | até a próxima volta do vigia |
| `/run/lume/persist.dirty` | arquivo vazio | `persist-event` | `persist` (o ciclo de descarga) | vazio | não tem | do primeiro evento até a descarga |
| `/run/lume/savesync.card2-<id>`, `savesync.card2-next-<id>` | arquivos vazios (só travas) | `savesync-event` | `savesync-event` (um `sync` do cartão 2 por vez, e um à espera) | vazio; `<id>` é o `slot2-id` do cartão | não tem | do primeiro save no cartão 2 até desligar |
| `/run/lume/savesync.log` | arquivo, só acréscimo | `savesync-event` | `selftest` | `1766340000 saves/snes/Jogo.srm` = `<época> <pasta>/<arquivo>` (a pasta pode nomear um jogo: só aparece no autoteste) | não tem | durante o autoteste e o uso |
| `/run/user/1000/lume/porthome.pid` | arquivo | `port-home` | `port-home` e a sessão (no desligamento) | `3801` | não tem | enquanto o vigia da home dos ports roda |
| `/run/user/1000/lume/porthome.restored` | arquivo vazio | `port-home` (`restore`) | `port-home` (um flush antes disso não faz nada) | vazio | não tem | depois do primeiro port do boot |
| `/run/user/1000/lume/porthome.dirty` | arquivo vazio | `port-home-event` | `port-home` (descarga com espera de 2 s) | vazio | não tem | do evento até a descarga |
| `/run/user/1000/lume/porthome.{big,big-card,other}` | arquivos | `port-home` (`warn_once`: avisa só quando o número muda) | `port-home` | `2` (a contagem) | não tem | enquanto o aviso valha |
| `/run/user/1000/lume/portsync.pid`, `watch.portsync`, `watch.porthome` | arquivo e FIFOs | `port-sync` (`portsync.pid`), `watch_tree` | idem | `3802`; uma linha | não tem | enquanto o port roda (o `port-sync` fica no cgroup do jogo) |
| `/run/user/1000/lume/pet.lock` | trava vazia (`flock`) | `lume-pet-live`, que vive o tempo do bichinho com o jogo fechado | o próprio, para não rodar duas vezes | vazio | não tem | até desligar |
| `/run/user/1000/lume/rescan.porthome`, `rescan.portsync` | arquivos vazios | `note_new_dir` (de `lib.sh`), chamado por `port-home-event` e `port-sync-event` | `watch_tree` | vazio | não tem | até a próxima volta do vigia |
| `/run/user/1000/lume/porthome.id` | arquivo | `port-home` (`restore 2`) | `port-home` | `3f9c0a17be52d846 42` (o `slot2-id`) | não tem | só na pasta `card2/` (abaixo), do primeiro port do cartão 2 até outro cartão ser posto |
| `/run/user/1000/lume/card2/porthome.dirty` | arquivo vazio | `port-home-event` | `port-home`, sessão (no desligamento) | vazio | não tem | a home dos ports do cartão 2 tem na pasta `card2/` os mesmos arquivos `porthome.*`, `watch.*` e `rescan.*` da home do cartão 1 |

## 15. Ferramentas do PC e autoteste

Arquivos em `/run/lume/` que o PC (`lume dev`, `lume bench`, `lume tuning`, `lume gpu`) ou o
`lume-selftest` criam no console e que um componente do sistema lê. Existem só durante a ferramenta.

| Caminho | Tipo | Escreve | Lê | Formato e exemplo | Versão | Existe quando |
|---|---|---|---|---|---|---|
| `/run/lume/retroarch-extra.cfg` | arquivo | PC (`tuning.py`, `link_match.py`, `kernel_variants.py`), `lume-selftest` (OpenRC) | `frontends/retroarch` (`LUME_EXTRA_CFG`, entra em `--appendconfig`) | `network_cmd_enable = "true"` (chaves do `retroarch.cfg`) | não tem | só quando uma ferramenta o cria |
| `/run/lume/bench/preload` | arquivo | PC (`bench_run.py`, a chave `preload`) | `frontends/retroarch`, `ppsspp-run` (`LUME_BENCH_PRELOAD_FILE`) | `mimalloc` | não tem | enquanto a execução do `lume bench` dura |
| `/run/lume/bench/<chave>` (por exemplo `gzdoom-timedemo`) | arquivo vazio | PC (`bench_run.py`, `switch`) | os scripts de port de teste (`tests/device/ports`) | vazio | não tem | enquanto a execução dura |
| `/run/lume/gpu-capture` | arquivo (uma linha) | PC (`gpu_corpus.py`, `capture_on_script`) | `lume-run` (`gameenv.rs` `capture`, só enquanto existir) | `/run/lume/gpu-capture.d/seg1` (pasta absoluta, só `[A-Za-z0-9/_.-]`, sem `..`) | não tem | durante uma captura de shaders |
| `/run/lume/gpu-capture.d/` | pasta | PC (`gpu_corpus.py`) | o Mesa e a camada Fossilize do jogo (`MESA_SHADER_CAPTURE_PATH`, `FOSSILIZE_DUMP_PATH`) | pastas `gles/` e `vulkan/` | não tem | idem |
| `/run/lume/gpu-precompile/` | pasta | PC (`gpu_precompile.py`) | PC | estado da pré-compilação de shaders | não tem | durante o comando |
| `/run/lume/tuning/` | pasta | PC (`tuning.py`, `SAVE_DIR`) | PC | arquivos de ajuste por jogo (saves temporários do A/B) | não tem | durante o comando |
| `/run/lume/evrec/current.evrec` | arquivo | `lume-evrec record` (programa em `aports/lume-input/evrec.c`, chamado pelo PC) | PC (`dev.py --stop` baixa a gravação) | `# lume-evrec 1 ga36` e eventos | linha `# lume-evrec 1` | durante a gravação |
| `/run/lume/evrec/record.pid` | arquivo | PC (`dev.py`, o script remoto do `record`: `echo $! >`) | PC (`dev.py`: "já grava?" e o `--stop`, que o apaga) | `3612` (o pid do `lume-evrec record`) | não tem | durante a gravação |
| `/run/lume/evrec/play.evrec` | arquivo | PC (`dev.py play`, envia a gravação por ssh) | `lume-evrec play` | o mesmo formato de `current.evrec` | linha `# lume-evrec 1` | da reprodução até o PC apagar |
| `/run/lume/testdata/` (`fail-service`) | pasta montada e marcador | `lume-selftest` (OpenRC) | `lume-selftest` | o conteúdo do pen drive de teste; `fail-service` pede uma falha de serviço | não tem | só no autoteste |
| `/run/lume/{core-<core>.log,state.log,logs-game.log,load.log,keys.log}` | arquivos | `selftest` (a saída do RetroArch de cada passo) | `selftest` | texto livre | não tem | só no autoteste |
| `/run/lume/cgroup.err` | arquivo | `session` (a mensagem do `lume_cgroup`) | `session` | texto livre | não tem | só no boot em que o cgroup v2 falha |

## 16. O que parece canal e não é (estado interno, sem leitor fora do serviço)

Fora da conta do resumo. Constam aqui para o teste do inventário (2.1) não os tomar por canais esquecidos.

- `/run/lume/bt-work/`, `/run/lume/net-work/`: pastas `0700` só do root, onde cada helper
  confere um pedido antes de agir (as seções 7 e 8). (A `clock-work/` saiu na tarefa 3.4: o pedido do relógio é uma linha da FIFO.)
- `/run/lume/audio-work/` e `/run/lume/card-work/`: as partes do `state` dos serviços de áudio e de cartão, que mais de
  um processo escreve (seções 4 e 9); só o `state.sh` as lê.
- `/run/lume/usb/{wake,run.pid,settings.stamp,udhcpd.*,dropbear.*,umtprd.*}`: estado interno do `usb-gadget` (seção 5.2).
- `/run/lume/usb/link.<if>.log` e `/run/lume/usb/umtprd.log`: logs de diagnóstico sem leitor (a saída do `lume-link` de
  cada interface, reescrita a cada start, e a do `umtprd`), fora do contrato (seção 20, decisão 8b, tarefa 3.1).
- `/run/lume/sleep.{seq,awake,usb,usb.pid}`: estado interno do `lume-sleep`; `usb-gadget` só confere `sleep.usb.pid`
  (e lê o `sleep/state` da seção 2).
- `/run/lume/sleep/status`: a cópia publicada do estado do sono antes da tarefa 3.2 (virou o `sleep/state`); o
  `lume-sleep` só a apaga no start, para o caso de um serviço novo subir sobre a pasta de um antigo sem reboot.
- `/run/lume/powerctl.out`, `power.early`, `power.scenario`, `powersched.saved`, `power.default`: estado interno do `lume-power`.
- `/run/lume/logs/{kmsg.fifo,tick.fifo,snapshot.tmp,audio.mark,fps.mark,hw.txt,frontend.*}`: estado interno do `lume-logd`.
- Arquivos de pid do OpenRC fora de `/run/lume/`: `/run/lume-logd.pid`, `/run/lume-clock.pid`, `/run/lume-sleep.pid`,
  `/run/lume-btd.pid`, `/run/lume-netd.pid`, `/run/lume-card.pid`, `/run/lume-savesync.pid`, `/run/lume-persist.pid`,
  `/run/lume-index.pid`, `/run/lume-index-card2.pid` (o scan do cartão 2, do `index-card2`), `/run/lume-selftest.pid`, e `/run/frontend.pid` (a sessão; o `lume-sleep` manda `SIGUSR1`
  para esse pid no desligamento pelo botão). Quem lê é o próprio script do OpenRC, o `selftest` e o `lume-sleep`.

## 17. Sem cliente hoje (decisões propostas na seção 20)

Caminhos que o código ou a documentação declaram, mas em que um dos lados não existe no código (conferido
por `rg` em `lume/`, `aports/`, `src/` e `scripts/`):

1. **`/run/lume/card/trim`, `/run/lume/card/check-next-boot` e `/run/lume/card/status`:** o `card-event` atende os dois
   pedidos e escreve o `status`, e o `lume-core` tem `cardreq::Verb::{Trim, CheckNextBoot}` e `status_path()`, mas nenhum
   programa cria esses pedidos nem lê o `status`. O `lume-ui` grava o marcador `ROMS/system/card/check-next-boot` direto
   (`request_at_boot`), sem passar pelo serviço. Candidatos a sair, ou a ganhar cliente na 2.1.
   **Feito na tarefa 3.4 (decisões 1a, 1b e 1c):** o `status` virou a chave `trim` do `card/state` (lida por
   `cardreq::read_trim_status` e pelo `lume-ctl status`), o `trim` é o verbo de `card/cmd` (`lume-ctl card trim`) e o
   `check-next-boot` saiu do serviço: o `cardreq::Verb::CheckNextBoot`, o `request_check` do `card-event` e o arquivo
   `/run/lume/card/check-next-boot` não existem mais. Conferido antes: nenhum programa o pedia (o `lume-ui` usa só o
   marcador do cartão, agora a constante `cardreq::CHECK_REQUEST`, e o initramfs o lê de `ROMS/system/card/`).
2. **`/run/lume/sleep/status`:** a cópia publicada do estado do sono não é lida por nenhum componente; os leitores
   usam o `sleep.status` privado (`usb-gadget`, PC). Pode sair da pasta que o `game` escreve, ou ser a base do
   `state` do contrato. **Feito na tarefa 3.2:** virou o `sleep/state` (seção 2), lido pelo `usb-gadget` e pelo
   PC; o `sleep.status` privado ficou só para a admissão do próprio `lume-sleep`.
3. **`/run/lume/usb/console-host`:** só a resposta do comando `usb-gadget console-host on|off`; nenhum programa o chama
   no código (nem o launcher, nem o `lume-run`, nem o PC): o caminho usado de verdade é `link-search`. **Feito na
   tarefa 3.1:** o arquivo e o comando saíram; o estado do papel host é a linha `host` do `usb/state` (seção 5.2).
4. **`/run/lume/usb/address`:** nunca é apagado ao parar o gadget (o `lume-ui` lê um endereço velho se o serviço
   parar). **Feito na tarefa 3.1:** virou a linha `address` do `usb/state`, com o `pid` do laço, apagado ao parar.
5. **Tarefas `fsck`, `index`, `push`, `migrate` de `progress/`:** estão em `LONG_TASKS` (têm título e tela) e são lidas,
   mas nenhum código as escreve (só `trim`, `card2`, `power`, `load` e `exit` têm escritor). O boot e o `fsck` do
   initramfs não usam o arquivo (não há `/run` ainda). **Feito na tarefa 3.4 (decisão 5):** `fsck`, `push` e `migrate`
   saíram de `LONG_TASKS`, do `task_title` e dos tempos de fábrica (e os títulos `ld_tfsck`, `ld_tpush`, `ld_tmigrate`
   e os passos `ld_pu1` a `ld_pu3`, que só elas usavam, saíram dos textos). O `index` fica de fora também: o
   `lume-index` não publica progresso, e dar-lhe um escritor é uma change à parte (a tela "Atualizando as listas" é do
   próprio launcher e continua como era).
6. **`/run/lume/audio/output` e `output-wired` no GA36:** não existem sem fone Bluetooth (o `jack` sai na hora); os
   leitores já tratam a falta (`speaker`), mas o contrato precisará dizer isso. **Feito na tarefa 3.4 (decisão 6):**
   as duas entraram no `audio/state` (as chaves `output` e `wired`, mais a `bluetooth`) e a regra está escrita na
   seção 4: **estado ausente = `speaker`**, no `audio.rs` e no `lume-input`.
7. **`/run/lume/logs/boot/boot-<n>.log` (na RAM):** `selftest-device` e o PC (`dev.py`, `push.py`) tentam este caminho
   antes do cartão, mas nada o escreve; o `bootlog` grava só em `ROMS/logs/boot/`. **Feito na tarefa 3.4 (decisão 7):**
   a linha saiu do inventário e os três leem só o caminho do cartão.
8. **`/run/lume/ssh-wifi.wake`:** a FIFO existia para o laço do `ssh-wifi watch` acordar na hora, mas nenhum programa
   escrevia nela (o launcher só gravava o `settings.toml`, que o laço relia a cada 5 s). **Feito na tarefa 3.3:** virou
   o pedido `wake` em `/run/lume/ssh-wifi/cmd` (seção 8), mandado pelo launcher e pelo gancho do NetworkManager, e o laço
   dorme 60 s. O mesmo vale para `usb/link.<if>.log` e `usb/umtprd.log` (logs sem leitor; **na tarefa 3.1** passaram para a seção 16).
9. **Caminhos montados à mão, fora de `paths::*` do `lume-core`:** `lume-ui/src/input.rs` (`INPUT_SOCK`, aceita
   `LUME_INPUT_SOCK` pelo `main.rs`), `lume-ui/src/system.rs` (`OUTPUT_FILE`) e `lume-core/src/sleep.rs` (`dir()`, com
   `LUME_SLEEP_DIR` próprio, não `LUME_RUN`); `lume-core/src/power.rs`, `link.rs`, `powerstate.rs` e os demais usam
   `paths::service_dir`. **Feito na tarefa 2.1:** todo canal que o Rust nomeia é uma constante `paths::Channel`
   (`paths::CHANNELS`), `paths::input_sock()` e `paths::sleep_dir()` partem delas, e o teste do inventário pega um
   programa que monte um caminho à mão.

## 18. Vizinhos de `/run/lume/` que não entram no escopo

- **Porta de comandos do RetroArch**, UDP `127.0.0.1:55355` (`network_cmd_port`): `lume-run` (`QUIT`, `GET_STATUS`,
  `SAVE_STATE`, `NETPLAY_CONNECT`), `lume-input` (`LUME_LEVEL`) e `lume-power` (`SHOW_MSG`) mandam; o RetroArch responde.
  É um canal, mas é de rede e não tem caminho; a proposta da 1.2 é deixá-lo como exceção documentada,
  fora do contrato de arquivos (seção 20, item 10).
- **`$XDG_RUNTIME_DIR` sem o `lume/`:** `/run/user/1000/retroarch-defaults.cfg`, `retroarch-launcher.cfg`,
  `retroarch-reserve.cfg`, `retroarch-run.cfg` (o frontend `retroarch` escreve e o RetroArch lê, em cada jogo),
  `/run/user/1000/mesa` (o cache de shaders do frontend de reserva) e `/run/user/1000/lume-port-glibc` (a marca de
  `port-run` lida por `game-end`).
- **`/run/lume-deqp/lib`:** os links da biblioteca do dEQP, do PC (`gpu_conformance.py`).
- **Programas por linha de comando:** `btaudio volume <pct>` (chamado por `lume-input` e `lume-ui`), `lume-clock save`,
  `lume-power set|auto|reload|status` (o `usb-gadget console-host on|off` saiu na tarefa 3.1).

### 18.1 Canal de rede: a porta de comandos do RetroArch (exceção documentada)

Decisão da seção 20, item 10 (tarefa 2.1): é o protocolo do próprio RetroArch, um datagrama UDP por comando para
`127.0.0.1:55355` (`network_cmd_port`; o patch 0009 do RetroArch só escuta no `127.0.0.1`), sem caminho e sem versão
nossa. Fica **fora do contrato de arquivos** (seção 19) e o `lume-ctl` não o usa. Só existe enquanto o RetroArch roda com
`network_cmd_enable` (o `retroarch-lume.cfg` o liga). Quem manda cada comando:

| Quem manda | Comandos | Resposta |
|---|---|---|
| `lume-run` (`actions.rs`, `slots.rs`, `loading.rs`, `linkrun/netplay.rs`, `main.rs`) | `QUIT`, `GET_STATUS`, `PAUSE_TOGGLE`, `STATE_SLOT_PLUS`, `STATE_SLOT_MINUS`, `NETPLAY_HOST_TOGGLE`, `NETPLAY_CONNECT <ip> <porta>` (patch 0024) e os comandos `retroarch-cmd` das ações do runner (`runners.d/retroarch.toml`: `SAVE_STATE`, `LOAD_STATE`...) | `GET_STATUS` responde `GET_STATUS PLAYING ...`, `PAUSED ...` ou `CONTENTLESS`; `NETPLAY_CONNECT` responde (patch 0024); os demais não respondem |
| `lume-input` (`input.c`) | `LUME_LEVEL <left\|right> <pct> <cor> [<zona> <risco>]` (patch 0011: o RetroArch desenha a linha de nível) | não tem |
| `lume-power` (`pw_show_msg`) | `SHOW_MSG <texto>`, só num jogo aberto fora do `lume-run` (o arquivo `/run/user/1000/lume/status` sem `game:`): num jogo do `lume-run`, o próprio `lume-run` mostra o aviso de bateria fraca do `lume-menu` sobre qualquer runner (`lowbat.rs`, pedido do usuário de 2026-12-23) | não tem |
| `lume-logd` (`logd.c` e o script `logd`), `selftest` | `GET_STATUS` (o estado do frontend nos logs, o autoteste) | como acima |

## 19. Contrato dos canais (congelado na tarefa 1.2)

Decisões D1 e D2 do design da change `lume-integration`. Código e testes: `lume/lume-core/src/contract.rs`
(`cargo test -p lume-core contract`). Vale para todo canal **criado ou migrado** a partir daqui; os canais
das seções 1 a 15 continuam como estão até a tarefa de migração do grupo deles (3.1 a 3.4).

### 19.1 Lugar

Cada serviço é dono de uma pasta `/run/lume/<serviço>/` (`paths::service_dir`, move com `LUME_RUN`), com dois
canais:

| Caminho | Tipo | Quem escreve | Quem lê |
|---|---|---|---|
| `/run/lume/<serviço>/state` | arquivo, trocado inteiro (temporário oculto na mesma pasta e `mv`) | só o serviço | qualquer cliente, pelo `contract::Reader` (Rust) ou `read` (shell) |
| `/run/lume/<serviço>/cmd` | FIFO criada pelo serviço (`fifo_open` do `lib.sh`) | qualquer cliente, pelo `Service::send` (Rust) ou `printf` com `O_NONBLOCK` | só o serviço |

O resultado de um pedido aparece no `state` ou no `events.log`, **nunca** como resposta no `cmd`. Os
sinais de jogo de `/run/user/<uid>/lume/` (seção 6) ficam onde estão (D3) e não seguem este lugar.

### 19.2 O `state`: linhas `chave valor`

```text
version 1
phase awake
seq 3
member 1 ga36
member 2 r36s
pid 812
note
```

- **Primeira linha:** `version <n>` (decimal, sem sinal nem espaço sobrando). Nenhuma outra linha usa a
  chave `version`.
- **Demais linhas:** `chave valor`, separados por **um** espaço; o valor é o resto da linha (pode ter
  espaços no meio, como `member 1 ga36`). Valor vazio = só a chave (`note`). É o que o `read -r chave valor`
  do busybox separa, e o `State::parse` lê igual.
- **Chave:** 1 a 64 caracteres de `[a-z0-9_.-]`. Uma chave pode repetir (uma lista, em ordem).
- **Valor:** sem caractere de controle (nem tab, nem `\r`) e sem espaço no começo ou no fim (o `read` do
  shell os comeria). Nunca o nome de um jogo nem um caminho de ROM.
- **Toda linha termina em `\n`**, a última também. Um arquivo sem o `\n` final está cortado e não é lido.
- **`pid <n>` (opcional, reservado):** o processo que escreve o estado. Com ele, um `state` deixado por um
  serviço que morreu (sem tempo de apagar) conta como "não roda". Processo de outro usuário (root, `EPERM`)
  conta como vivo; zumbi não.
- **Inteiro e atômico:** o serviço grava um temporário oculto na mesma pasta e renomeia por cima
  (`atomic::replace` no Rust, `run_write` no shell). Quem lê vê o estado antigo ou o novo, inteiro.
- **Ao parar**, o serviço apaga o `state` (ou deixa o `pid`, que o leitor confere).

Escrita em shell (`lib.sh`):

```sh
run_write "$dir/state" "version 1
phase $phase
seq $seq
pid $$"
```

Leitura em shell:

```sh
while read -r key value; do
	case $key in
	version) [ "$value" = 1 ] || { event svc FAIL "state version $value unknown"; break; } ;;
	phase) phase=$value ;;
	esac
done < "$dir/state"
```

### 19.3 O leitor e a versão

- O leitor conhece uma lista de versões (`Service::versions`); o escritor grava uma delas (`write_state`
  recusa outra) e nunca grava fora do formato (`State::format` recusa chave ou valor inválido, e o estado
  antigo fica).
- **Versão desconhecida:** `Unavailable::Version(n)`: o serviço é tratado como indisponível, sem pânico e sem
  ler errado, e o leitor registra **uma vez** por versão (por `Reader`) a linha
  `<serviço> state version <n> unknown (this side knows 1): service treated as unavailable`.
- **Chave nova numa versão conhecida:** ignorada por quem não a usa (não muda a versão). Mudar o sentido ou
  o nome de uma chave muda a versão, no escritor e em todo leitor no mesmo build (D6).
- Outros motivos (nenhum registra, o chamador decide): `NotRunning` (sem arquivo, ou o `pid` morreu), `Cut`
  (sem o `\n` final), `Malformed(<o quê>)` (a mensagem nunca repete o texto lido), `Io`.

### 19.4 O `cmd`: um pedido por linha, sem esperar

- Uma linha `verbo [argumentos]`: verbo de `[a-z0-9_.-]`, argumentos separados por espaço, sem caractere
  de controle nem espaço no fim, até 4096 bytes com o `\n` (`PIPE_BUF`: duas escritas nunca se misturam).
  O serviço separa com `contract::parse_request` (Rust) ou `read -r verb args` (shell).
- Quem pede abre a FIFO com `O_NONBLOCK` e **nunca a cria** (`fifo::send_line`). Volta na hora com:
  `NotRunning` ("service not running": sem FIFO ou sem leitor), `Busy` (FIFO cheia: o pedido se perde),
  `Invalid` (fora do formato, ou um arquivo comum no lugar da FIFO, que nunca é escrito).
- Sem resposta no canal: o resultado sai no `state` (ou no `events.log`).

### 19.5 Exceções em JSON

Ficam em JSON, congelados em `lume-core/src/link.rs` e em [`LUME-LINK.md`](LUME-LINK.md), porque já são JSON
versionado, o `lume-link` é Rust dos dois lados e as mensagens cruzam consoles (D2):

| Caminho | Formato | Versão | Diferença do contrato |
|---|---|---|---|
| `/run/lume/link/state` | um objeto JSON e `\n`: `{"v":1,"phase":"search","pid":345,"me":0}` | campo `v` (`STATE_VERSION` = 1) | JSON no lugar de `chave valor`; o `pid` é obrigatório; o resto (trocado inteiro, versão desconhecida = sem arquivo, `pid` morto = sem `lume-link`) é igual |
| `/run/lume/link/cmd` | um objeto JSON por linha, até 4096 bytes: `{"v":1,"req":"ready","invite":7}` | campo `v` (`REQUEST_VERSION` = 1) | JSON no lugar de `verbo argumentos`; o envio é o mesmo (`O_NONBLOCK`, sem criar, sem resposta) |

Nenhum canal novo usa JSON sem uma decisão própria.

### 19.6 Resposta a um pedido numerado (tarefa 3.3, Bluetooth e Wi-Fi)

Um serviço cujo cliente precisa da resposta de cada pedido (os dois ajudantes do launcher) usa, em cima do
contrato acima e sem mudar o `cmd` (que continua sem resposta): o pedido leva as palavras `id=<n>` (a resposta
fica sob esse número) e `by=<n>` (o segundo do `uptime` até o qual alguém a espera); o serviço grava no
**próximo `state`** as linhas `reply <n> ok` ou `reply <n> fail <motivo>` e `data <n> <linha>` (o `data` pode
faltar ou repetir), e guarda as últimas respostas (seis, no máximo 6000 bytes). O cliente
(`reqstate::Caller::call`) manda a linha e lê o `state` até achar o `reply <n>` ou acabar o tempo dele; o serviço
larga sem rodar o pedido que pega depois do `by` (`reply <n> fail expired`), o efeito do pedido retirado que o
cliente antigo tinha. Sem `id` a resposta sai com o número `0`. As chaves `reply` e `data` e os prefixos de
progresso (`job.`, `reconnect.`) são só deste uso; o servidor em shell é `svc.sh` (`svc_init`, `svc_parse`,
`svc_reply`, `svc_piece`, `svc_compose`), o cliente `lume-core/src/reqstate.rs`.

## 20. Decisões para a seção 17 (aprovadas pelo usuário em 2026-12-21)

Aprovadas pelo usuário em 2026-12-21 ("sim, aprova as decisões"), todas como propostas abaixo; no item do
`ssh-wifi.wake`, a escolha é o pedido `wake` do launcher (o laço dorme mais que 5 s), e a chave reservada `pid`
do `state` também foi aceita. Nada disto muda comportamento agora: valem para as tarefas 2.1 e 3.1 a 3.4. "Entra" = ganha lugar no contrato (seção 19) e cliente no `lume-core`; "sai" = a migração do
grupo remove o caminho e o código que o atende.

| # | Item da seção 17 | Proposta | Tarefa |
|---|---|---|---|
| 1a | `/run/lume/card/status` | **entra:** vira a base do `card/state` (`version 1`, `trim running\|ok <bytes>\|fail <motivo>`), lido pelo `lume-ctl status` | 3.4, feita (a chave `trim`, ao lado de `plan` e `card2`) |
| 1b | `/run/lume/card/trim` | **entra** como o verbo `trim` do `card/cmd` (o `lume-ctl card trim` o usa; hoje ninguém pede) | 3.4, feita |
| 1c | `/run/lume/card/check-next-boot` | **sai:** o `lume-ui` já grava o marcador do cartão direto; somem o pedido, o `request_check` do `card-event` e o `cardreq::Verb::CheckNextBoot` | 3.4, feita (sem leitor: conferido) |
| 2 | `/run/lume/sleep/status` | **entra:** vira o `sleep/state` (`phase awake\|suspending\|suspended\|resuming\|poweroff`, `seq`, `mode`); o `usb-gadget` e o PC passam a ler ele, e o `sleep.status` privado fica só para a admissão interna | 3.2 |
| 3 | `/run/lume/usb/console-host` | **sai**, com o comando `usb-gadget console-host on\|off`: o caminho real é o `link-search` (feito: o estado do papel host virou a linha `host` do `usb/state`) | 3.1 |
| 4 | `/run/lume/usb/address` | **entra** no `usb/state` (`address ...`, com `pid` do `usb-gadget`), e o gadget o apaga ao parar: o leitor deixa de ver endereço velho (feito) | 3.1 |
| 5 | tarefas `fsck`, `index`, `push`, `migrate` de `progress/` | **saem** de `LONG_TASKS` as que não terão escritor (`fsck` roda no initramfs, sem `/run`; `push` e `migrate` nunca escreveram); `index` fica só se o `lume-index` passar a publicar (medir se a indexação demora a ponto de pedir tela) | 3.4, feita (`fsck`, `push`, `migrate` saíram; o `index` ficou de fora: o `lume-index` não publica) |
| 6 | `/run/lume/audio/output` e `output-wired` no GA36 | **entram** no `audio/state` com a regra escrita: estado ausente = `speaker` (o comportamento de hoje) | 3.4, feita |
| 7 | `/run/lume/logs/boot/boot-<n>.log` na RAM | **sai:** não é canal; `selftest-device`, `dev.py` e `push.py` leem só o caminho do cartão | 3.4, feita |
| 8a | `/run/lume/ssh-wifi.wake` | **entra** como pedido (`wake`) que o launcher manda ao salvar o SSH por Wi-Fi, para o laço poder dormir mais que 5 s (CPU parada); se o usuário preferir, **sai** e o laço de 5 s fica. **Feito na 3.3 pela primeira escolha:** `/run/lume/ssh-wifi/cmd`, laço de 60 s, e o gancho `91-lume-ssh-wifi` do NetworkManager para as mudanças da Wi-Fi | 3.3 |
| 8b | `usb/link.<if>.log`, `usb/umtprd.log` | **fora do contrato:** são logs de diagnóstico sem leitor; passam para a seção 16 (feito) | 3.1 |
| 9 | caminhos montados à mão (`INPUT_SOCK`, `OUTPUT_FILE`, `sleep::dir()`) | **entram** nos `paths::*` do `lume-core`; o teste do inventário passa a pegá-los | 2.1 |
| 10 | porta de comandos do RetroArch, UDP `127.0.0.1:55355` (seção 18) | **exceção documentada, fora do contrato de arquivos:** é o protocolo do próprio RetroArch (`QUIT`, `GET_STATUS`, `SAVE_STATE`, `NETPLAY_CONNECT`, `SHOW_MSG`, `LUME_LEVEL`), sem caminho e sem versão nossa; entra no inventário como canal de rede, com quem manda cada comando, e o `lume-ctl` não o usa | 2.1 |

## 21. `lume-ctl`: ver e mexer nos serviços pelo console (tarefa 2.2)

Decisão D4 do design da change `lume-integration`. Programa Rust `/usr/bin/lume-ctl`, do pacote
`lume-launcher` (código em `lume/lume-ctl/`). **Nada o inicia e nada dele fica rodando:** cada chamada lê
os arquivos de `/run/lume` pelos clientes do `lume-core` e termina; o `watch` termina com Ctrl-C. Não está em
nenhum serviço do OpenRC, na sessão ou no boot. Roda como root (por ssh ou `lume dev ctl`); como `game` só
vê o que a tabela das seções 1 a 15 deixa esse usuário ler. A saída é em inglês e nunca traz nome de jogo
(o `title` do `link/state` é omitido) nem o conteúdo de um pedido (`req.*` pode ter a senha da Wi-Fi).

```text
lume-ctl status [<serviço>...]       um bloco por serviço: o estado, ou "not running"
lume-ctl watch [<serviço>...]        os blocos, depois cada mudança e cada evento novo, na hora
lume-ctl list                        os serviços e os pedidos que cada um aceita
lume-ctl <serviço>                   o bloco de um serviço e os pedidos dele
lume-ctl <serviço> <pedido...>       manda o pedido e diz onde ver o resultado
```

Exemplo de `lume-ctl status`:

```text
power: running
  version 1
  pid 812
  console ga36
  scenario menu
sleep: running
  version 1
  phase awake
  pid 1104
link: not running
bt: running
  job id 9
  job state done
net: running
card: running
  card2-status ok 63887458304
clock: unavailable (unknown state version 2)
progress: not running
```

- **`running`**: o serviço está de pé (a pasta dele existe, ou o `state` tem um `pid` vivo) e as linhas são o
  estado dele. **`not running`**: sem pasta, sem arquivo de estado, ou o `pid` do `state` morreu.
  **`unavailable (...)`**: há estado, mas este build não o lê (versão desconhecida, arquivo cortado ou fora do
  formato); a versão desconhecida também sai uma vez no stderr, na linha da seção 19.3.
- **`watch`**: um único `inotify` nas pastas dos serviços, na pasta-mãe delas (um serviço que sobe ou para cria
  ou apaga a pasta) e na pasta do `logs/events.pending`; o processo dorme no `poll` até o kernel avisar, sem
  laço de sondagem. Uma mudança sai em menos de 1 s como `[HH:MM:SS] <bloco>`; um evento novo como
  `event <linha do events.log>` (só os que chegaram depois do início; quando o `lume-logd` leva o arquivo ao
  cartão, o seguinte é lido desde o começo).
- **Pedido**: com o serviço migrado ao contrato (há a FIFO `/run/lume/<serviço>/cmd`), a linha `verbo args`
  vai para ela pelo `contract::Service::send`; até lá, pelo cliente de hoje de cada serviço. A resposta diz
  onde ver o resultado (`lume-ctl status <serviço>`, `lume-ctl watch <serviço>` e o `events.log`); o Bluetooth
  e a Wi-Fi (3.3) guardam a resposta de um pedido sem `id` como `reply 0` e `data 0 <linha>` no `state`, que o
  `lume-ctl bt` e o `lume-ctl net` mostram (as seis respostas mais novas).
- **Código de saída:** 0 feito, 1 recusado ou serviço ocupado (FIFO cheia), 2 comando ou pedido que o serviço
  não aceita (nada é mandado), 3 serviço parado ("service not running", na hora, sem esperar).

| Serviço | Pasta | Estado hoje | Pedidos |
|---|---|---|---|
| `power` | `/run/lume/power/` | o `state` do contrato (desde a 3.2): `version`, `pid` e as linhas de antes | `menu`, `idle`, `end`, `reload`, `suspend`, `resume`, `match on\|off`, `loading on\|off`, `game <sistema> <core> [<chave>]`, `game <sistema> <core> [overclock=off] [performance=on\|off]` num jogo do cartão 2 (FIFO `/run/lume/power/cmd`; o cliente confere o pedido com `power::Message::parse` antes de mandar, também com o `cmd` do contrato: `CLIENT_CHECKS` em `views.rs`) |
| `sleep` | `/run/lume/sleep/` | o `state` do contrato (desde a 3.2): `version`, `phase`, `seq`, `mode`, `pid` | `suspend`, `poweroff` (só o botão de energia acorda o console: nunca por ssh num console fora do alcance) |
| `link` | `/run/lume/link/` | os campos do `state` JSON (seção 19.5), sem o `title` | `<req> [<chave>=<valor>...]`, por exemplo `cancel invite=7`; o cliente confere o pedido inteiro |
| `bt` | `/run/lume/bt/` | o `state` do contrato (3.3): `power`, `adapter`, `headset`, `job.*`, `reconnect.*` e as últimas respostas | `status`, `on`, `off`, `paired`, `scan`, `cancel [job=<id>]`, `reconnect`, `forget-all`, `save`, `pair-first kind=headset\|controller`, `pair\|connect\|disconnect\|forget mac=<mac>` |
| `net` | `/run/lume/net/` | o `state` do contrato (3.3): `radio`, `device`, `state`, `ssid`, `ip`, `wps` e as últimas respostas | `status`, `on`, `off`, `scan`, `disconnect`, `saved`, `import`, `wps`, `wps-status`, `wps-cancel`, `forget-all`, `forget ssid=<hex>`; o `connect` fica só no launcher (a senha na linha de comando apareceria no `ps`) |
| `card` | `/run/lume/card/` | o `state` do contrato (`version 1`, `trim`, `plan`, `card2`, as chaves da 9.1, `pid`; tarefa 3.4) | `trim`, `plan-expand`, `eject-card2`, `mount-card2` (o `build-card2` e o `format-card2` apagam o cartão do slot 2: só pelo launcher) |
| `clock` | `/run/lume/clock/` | o `state` do contrato (`version 1`, `result <época> ok\|fail <motivo>`, `pid`; tarefa 3.4) | `set <época em segundos, UTC>` |
| `ui` | `/run/lume/ui/` | o `state` do contrato (`version 1`, `pid`, `screen`, `dock`, `list`, `filter`, `game_system`, `game_path`, `requests`, `last`; tarefa 4.3) | `focus <sistema> [<arquivo>]`, `search [<texto>]` |
| `audio` | `/run/lume/audio/` | o `state` do contrato (`version 1`, `output`, `wired`, `bluetooth`; tarefa 3.4); sem estado = "not running" (o GA36 sem fone) | nenhum |
| `progress` | `/run/lume/progress/` | uma linha por tarefa (`load v=1 state=run ...`) | nenhum |

**Como um serviço novo ou migrado entra:** a tabela de serviços fica em `lume/lume-ctl/src/views.rs` (`table()`),
uma linha por serviço com a pasta (do cliente), as versões do contrato que este build lê, o jeito de mostrar o
estado antes da migração e o jeito de mandar um pedido. Um serviço migrado (3.1 a 3.4) não precisa de código
novo no `lume-ctl`: o `state` passa a ser lido pelo leitor do contrato e o pedido vai para o `cmd`; a migração
só troca a versão da linha pela constante do cliente e tira o jeito antigo. Um canal com cliente novo (2.1:
`usb/state` desde a 3.1, `audio/output`, os sinais `link-*` de `/run/user/<uid>/lume/`) entra como mais uma linha.

**No PC:** `lume dev ctl <args>` roda o `lume-ctl` do console pelo cabo (o mesmo `--host` e `--console` dos outros
`lume dev`), com a saída e o código de saída dele; o `watch` ganha um terminal no console, para o Ctrl-C do PC
terminá-lo lá também. Exemplos: `uv run lume dev ctl status`, `uv run lume dev ctl --console r36s watch power`,
`uv run lume dev ctl power reload`.

---

## Método (repetível)

Levantamento de 2026-12-21, na worktree `li-1.1` (sem rodar nada no console). Os comandos, em ordem:

1. **Caminhos literais em shell, C e patches:**
   `rg -n -o '/run/(user/[^/"\x27 ]+/)?lume[A-Za-z0-9_./<>${}-]*' aports -g '!**/tests/**' -g '!*.md'`
   e o mesmo em `lume -g '*.rs' -g '!**/target/**' -g '!**/tests/**'`, em `src`, `scripts`, `initramfs`,
   `tests/device` e `build`.
2. **Caminhos montados por variável (shell):**
   `rg -n 'LUME_RUN|PW_RUN|SL_RUN|USB_RUN|CARD_DIR|NETD_DIR|BTD_DIR|CLOCK_REQ_DIR|AUDIO_DIR|OUTPUT_FILE|PROGRESS_DIR|LOGS_RAM|PORTHOME_RUN|RUN=' aports`,
   e as variáveis de caminho de cada serviço lidas no cabeçalho do script (`LINK_AUTO`, `LINK_SEARCH`, `LUME_EXTRA_CFG`,
   `LUME_ALSA_ROUTE`, `LUME_BENCH_PRELOAD_FILE`, `LUME_STATUS`, `POWERCTL_STATE`, `LUME_SLEEP_DIR`, `SLEEP_RUN`).
3. **Caminhos montados por função (Rust):**
   `rg -n 'service_dir\(|paths::run\(\)|input_sock\(|runtime\(\)|LUME_RUN|XDG_RUNTIME_DIR|LUME_INPUT_SOCK|LUME_SLEEP_DIR' lume --glob '*.rs'`;
   depois cada módulo de `lume-core` que expõe um caminho (`paths.rs`, `signals.rs`, `reqstate.rs`, `fifo.rs`, `link.rs`,
   `linkmatch.rs`, `power.rs`, `powerstate.rs`, `sleep.rs`, `clock.rs`, `cardreq.rs`, `bluetooth.rs`, `wifi.rs`,
   `progress.rs`, `loading.rs`, `steptimes.rs`, `events.rs`, `input.rs`) e quem chama cada função
   (`rg 'signals::|write_cable|take_notice|state_path|cmd_path|request_in|send_to'`).
4. **Arquivos da pasta do usuário:**
   `rg -n 'runtime[a-z_]*(\(\))?\s*\.join\(|self\.runtime|dirs\.runtime' lume --glob '*.rs'` e as constantes
   `AUTO_FLAG`, `WANT_FLAG`, `CABLE_FILE`, `SEARCH_FLAG`, `NOTICE_FILE`, `NO_GAME_DIR`, `BOOT_MARKER`.
5. **Patches dos cores e emuladores:** `rg -n 'link-want|link-cable|run/user|XDG_RUNTIME|LUME_STATE' aports/_lume_patches
   aports/ppsspp-standalone` (os `aports/libretro-*-lume/` repetem os mesmos patches).
6. **Todo `/run/` de `aports` fora de `/run/lume`:**
   `rg -n -o '/run/[A-Za-z0-9_.-]+[A-Za-z0-9_./${}-]*' aports --glob '!**/*.patch' --glob '!**/APKBUILD'`, para os pids do
   OpenRC e os vizinhos da seção 18.
7. **Quem lê e quem escreve:** para cada caminho, `rg` do nome do arquivo (`powerctl\.state`, `power\.manual`, `link-want`,
   `sleep\.status`, `console-host`, `card/trim`, `card2-status`, `progress/` ...) em `aports lume src scripts initramfs`,
   excluindo `tests/` e `target/`, e leitura do código em volta de cada ocorrência.

Fora das buscas, de propósito: `tests/` (os testes montam árvores falsas e repetem caminhos), `docs/` e `openspec/`
(o levantamento é do código, não do que a documentação diz), e o `lume-link` dentro de `tests/e2e`.

**Verificação automática (tarefa 2.1):** `tests/unit/test_service_inventory.py` faz os passos acima a cada execução da
suíte e falha, dizendo o caminho e onde ele está, quando:

1. o código nomeia um caminho de `/run/lume/` ou de `/run/user/<uid>/lume/` que não está numa linha (primeira coluna das
   tabelas, com os nomes irmãos depois de `, ` ou ` e `) ou na lista da seção 16;
2. um caminho das seções 1 a 16 não é nomeado por código nenhum (nem por quem escreve, nem por quem lê);
3. um programa em Rust fora do `lume-core` (`lume-ui`, `lume-run`, `lume-menu`, `lume-link`, `lume-index`) nomeia um
   canal à mão: um literal `/run/...`, `paths::service_dir`, ou o nome de um canal juntado (`.join`) a uma pasta de canais
   (`runtime`, `run`, `card_run`...). Os programas passam pelos clientes do `lume-core`, e todo canal que o Rust nomeia é
   uma constante de `lume-core/src/paths.rs` (`paths::CHANNELS`).

Como o teste lê o código: os literais (shell, C, patches, Rust, Python); no shell, as variáveis de caminho em maiúsculas
de cada script sobre as do `lib.sh` e do `logs.sh` (um tratador `<nome>-event` herda as do vigia `<nome>`; as funções do
`lib.sh` que o script chama usam as variáveis dele, como o `watch.$WATCH_NAME` do `port-home`); o nome lido de uma pasta de
pedidos (`$CARD_DIR/$name` e o `case "$name" in trim) ...`); as constantes do Python (`EXTRA_CFG = "/run/lume/..."`) e as
f-strings feitas delas; as constantes `Channel` de `paths.rs`. Um arquivo lido pelo nome numa pasta de serviço conta como
usado quando o mesmo arquivo de código nomeia a pasta e o nome (`"%s/suspend"` no C). Ficam de fora, como no levantamento:
`tests/` (inclusive `tests/device`), a documentação, os módulos `#[cfg(test)]` dos programas Rust e os temporários
(`.x.tmp`, `x.tmp`). Os que o passo 7 não achou com leitor ou com escritor seguem marcados "**ninguém no código**" e
explicados na seção 17.

O teste achou, na primeira execução, três lacunas do levantamento à mão, já nas tabelas: `/run/lume/evrec/record.pid` e
`play.evrec` (o `lume dev record`/`play` do PC) e `/run/user/1000/lume/rescan.porthome` e `rescan.portsync` (o
`note_new_dir` do `lib.sh` chamado com o `LUME_RUN` da pasta do usuário).
