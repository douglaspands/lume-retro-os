# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO.
Executor: tudo pela sessão principal, sem subagentes (pedido do usuário, 2026-12-13, de
madrugada).

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 1.2 | — | — | PR | — | 1 |
| 1.3 | 1.1, 1.2 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 2 |
| 2.1 | 1.3 | R36S | PR | — | 3 |
| 2.2 | 2.1 | R36S, USUARIO | PR | — | 4 |
| 2.3 | 2.2 | — | PR | — | 5 |
| 3.1 | 1.3 | GA36 | PR | — | 3 |
| 3.2 | 3.1 | GA36, USUARIO | PR | — | 6 |
| 4.1 | 2.3, 3.2 | USUARIO | PR | — | 7 |
| 6.1 | 2.1 | R36S, USUARIO | PR | — | 4 |
| 6.2 | 6.1 | — | PR | — | 5 |
| 6.3 | — | — | PR | — | 3 |
| 6.10 | 6.3 | — | PR | — | 4 |
| 6.4 | — | USUARIO | PR | — | 3 |
| 6.5 | 6.4 | — | PR | — | 5 |
| 6.6 | 6.2, 6.3, 6.5, 6.10 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 6 |
| 6.7 | 6.6, 2.2 | R36S, USUARIO | PR | — | 7 |
| 6.8 | 6.6, 3.1 | GA36, USUARIO | PR | — | 7 |
| 6.9 | 2.3, 6.7, 6.8 | — | PR | — | 8 |
| 6.12 | 2.3, 3.2 | CPU, ARCH:armv7, ARCH:aarch64, R36S, GA36 | PR | — | 8 |
| 7.1 | 6.12 | R36S, GA36, USUARIO | PR | — | 9 |
| 7.2 | 7.1 | R36S, GA36, USUARIO | PR | — | 9 |
| 7.3 | 7.1 | R36S, GA36, USUARIO | PR | — | 9 |
| 7.4 | 7.1 | R36S, GA36, USUARIO | PR | — | 9 |
| 7.5 | 2.3, 3.2 | — | PR | — | 8 |
| 8.1 | 2.3, 3.2 | R36S, GA36, USUARIO | PR | — | 9 |
| 8.2 | 2.3 | R36S, GA36 | PR | — | 9 |
| 5.1 | 4.1, 6.9, 6.12, 7.1, 7.2, 7.3, 7.4, 7.5, 8.1, 8.2 | — | PR | — | 10 |

Modelos: a princípio tudo pela sessão principal. Onda de subagentes aprovada pelo usuário em
2026-12-14, cada um na sua worktree (`out/worktrees/<nó>`), enquanto o R36S descarregava:
- 6.5a: a parte em Rust do `power.conf`/`power.state` (linha `charge`, chave `shutdown`), `sonnet`;
- 6.4: o protótipo da tela de Energia, `sonnet`;
- 6.2a: o patch do kernel do R36S (teto gravável, pesquisa do bit da pausa), `opus`;
- fora desta change, a 2.16 da `psp-n64-portmaster`, `opus`. O patch do kernel do R36S (6.2) é do tipo que pede o
cuidado de `opus` pela regra do projeto; fica com a sessão principal.

Janelas de aparelho:
- R36S no cabo, sem o usuário: 2.1, a descarga de uma noite.
- O usuário, com o R36S e o carregador de tomada: primeiro a 6.1 (alguns minutos de carga com
  leitura dos registros); depois a 2.2, a carga completa sem interromper.
- O usuário, de novo com o R36S e o carregador, depois do build da 6.6: a 6.7.
- GA36 no cabo: 3.1; a descarga dele (3.2) com ou sem o cabo, conforme a 3.1; com o carregador,
  a 6.8.
- O usuário no navegador: a 6.4, o protótipo da tela de Energia.

## 1. Código

- [x] 1.1 (2026-12-13: `test_lume_logd.py` 26 de 26, com três testes novos: a carga em mAh no fim da linha, o gasto de uma partida de 4 mAh a 250 mA sem nome do jogo, a partida no carregador marcada; a suíte de shell dos logs passando) Colunas e evento no `lume-logd` (D1, D2): `bat_mah` e `bat_full_mah` no fim da linha das métricas (C e o cabeçalho do shell), o evento `energy` no fim de cada partida, `docs/LOGS.md`. Verificação: `tests/unit/test_lume_logd.py` e a suíte de shell `tests/logs/test_logs.sh`.
- [x] 1.2 (2026-12-13: 4 testes passando; mV e mA truncados para zero como o `logd`) `lume_tool.battery_watch` (D3): leitura pelo cabo a cada 30 s, CSV, corte depois de 3 leituras sem resposta, 15 min de espera pela volta, resumo em JSON. Verificação: `tests/unit/test_battery_watch.py`.
- [x] 1.3 (GA36, 2026-12-14, build `20261214-091530`, boot 370: `battery-energy-event.toml` passou, com o passo 2 aceitando as colunas vazias sem contador. O evento saiu `energy OK game: core=doom duration=55s mah= mwh=0.2 avg_ma=3 avg_mw=13 charger`: no cabo e com a carga pausada, o carregador alimenta o console. R36S, 2026-12-14, build `20261213-235732`, boot 368: `battery-energy-event.toml` passou; o cabeçalho termina em `bat_mah,bat_full_mah`, as linhas com a carga em mAh, e 55 s de Doom deram `energy OK game: core=doom duration=55s mah=6 mwh=26.3 avg_ma=451 avg_mw=1719`: 451 mA × 55 s = 6,9 mAh, conferindo com o contador. GA36: build `20261214-000628` pronto; falta o push com o GA36 no cabo e a prova lá) Builds dos dois consoles com `lume-logd` e `lume-core`, push. Verificação: builds sem erro; no R36S, a linha das métricas termina com a carga em mAh e um jogo fechado grava o evento `energy`.

## 2. Calibração no R36S

- [x] 2.1 (2026-12-14, boot 368, Doom em demonstração do começo ao fim, `var/battery/r36s-20261214.csv` e `.summary.json`:
  - de 03:07 a 07:01 UTC, 3 h 54 min, 463 leituras, corrente de 410 a 580 mA;
  - começo: 67%, 3804 mV, 2113 mAh; última leitura antes do corte: **10%, 316 mAh, 2837 mV sob 543 mA**;
  - carga contada até o corte: 1797 mAh. O medidor lê alto: no corte ainda dizia ~10% (316 mAh) e, desde os 67% (2113 mAh), só 85% do que ele contava existia;
  - tensão sob a carga do jogo: 3,80 V a 66%, 3,30 V a 18%, 3,20 V a 15%, 3,00 V a 12%, e a queda acelera abaixo de 3,1 V;
  - o console não religou sozinho em 15 min no cabo de dados (sem o laço de boot da P-122 nesse caso).

  Com os limites antigos, o desligamento por tensão (`critical_mv=3450` na estimativa compensada) teria vindo perto dos 25% do medidor, quase uma hora antes do fim: é o "desligado antes da hora" que o usuário citou. Os números novos vêm na 2.3) Descarga até o fim no cabo (D4, D5): o `battery_watch` gravando em `var/battery/r36s-<data>.csv` e um jogo do Doom em demonstração até o corte. Verificação: o resumo com a curva, a tensão do corte, a carga contada contra a capacidade aprendida e se o console religou sozinho; o `events.log` do boot seguinte.
- [x] 2.2 (2026-12-14, boot 379, carregador de tomada com o console ligado, teto de 4,20 V pela recalibração: `Full` às 13:42 -03, `charge_now` 3155856 µAh, `charge_full` 3156000 µAh, `charge_full_design` 3188000 µAh. A capacidade aprendida é a mesma da descarga da 2.1 (3156 mAh): o medidor não perdeu a conta com a bateria desconectada) Carga completa sem interrupção (usuário): carregador de tomada até `Full`, com o console desligado ou ligado. Verificação: `charge_full` e `charge_now` lidos depois, anotados aqui.
- [x] 2.3 (2026-12-14, `cache/tmp/bt-2.3/curve.py` sobre o CSV da 2.1):
  - a carga que existe do cheio ao corte é **2840 mAh** (3156 aprendidos menos os 316 que o medidor ainda contava no corte), 89% da capacidade aprendida e do projeto (3188 mAh); sob o Doom (~470 mA), ~6 h do cheio ao corte;
  - o medidor lê **5 a 10 pontos alto**, mais no fim: real 63% = medidor 67%; 44% = 50%; 24% = 32%; 14% = 23%; 9% = 19%; 4% = 14%; 0% = 10%;
  - tensão sob o jogo por carga real: 3,80 V (63%), 3,73 V (44%), 3,58 V (29%), 3,47 V (19%), 3,42 V (14%), 3,34 V (9%), 3,16 V (4%), 2,84 V (corte);
  - tempo até o corte: 51 min do real 14%, 33 min do real 9%, 16 min do real 4%;
  - o `critical_mv=3450` de hoje (estimativa `v + I × 110 mΩ`) chegaria perto do real 12%, ~45 min antes do fim.

  **Proposta para o R36S (P-129):** `warn=20` (real ~10%, ~35 min), `critical=13` (real ~3%, ~12 min, margem para salvar) e `critical_mv=3250` estimados (real ~5%), o que vier primeiro. **Aplicada a pedido do usuário em 2026-12-14** no `r36s.conf` (build `20261214-154645`, boot 385: `battery image warn=20 critical=13 critical_mv=3250 ir_mohm=110` no `power.state`). O desligamento automático continua desligado de fábrica até a decisão da 4.1. Os testes de bateria do `lume-power` passaram a usar uma linha `battery` própria (`BATTERY_CONF`), sem depender dos números do R36S. O GA36 fica nos números atuais até a descarga dele (3.2). A comparação (D4): a carga contada na descarga contra a capacidade aprendida depois da carga; a porcentagem contra a carga ao longo da curva; a tensão de cada porcentagem sob a carga do jogo; a proposta de limites para o aviso e o desligamento (P-129). Verificação: números anotados aqui e na P-127.

## 3. GA36

- [x] 3.1 (2026-12-14, boot 369, antes do push: o GA36 **carrega pelo cabo de dados** (`axp20x-usb` `online=1`, limite de entrada de 500 mA, `Charging` a +229 mA, 99%, 4,19 V). O AXP223 **não tem contador de carga**: sem `charge_now` nem `charge_full`, só `capacity`, `voltage_now` e `current_now`. `voltage_max` e `status` aceitam escrita, e `charge_full_design` é 3000000. A descarga dele (3.2) é sem o cabo, lida pelas métricas do cartão. **Proteção no GA36, boot 370, build `20261214-091530`:** no boot, `charge cap 4100 mV` e `charge paused at 99%`, com a corrente de 229 para 1 mA e o console ligado pelo cabo. Com `charge limit=100 cap=off` no `power.conf` e `reload`: `charge cap 4200 mV`, `charge resumed at 99%` e 234 mA. Sem o arquivo, de novo o teto e a pausa. Com a carga pausada, o AXP continua dizendo `Charging`) GA36 no cabo: o que o AXP223 expõe (`charge_now`, `current_now`) e se o cabo de dados carrega (`axp20x-usb` online, corrente positiva). Verificação: anotado aqui e no `docs/BRINGUP-GA36.md`.
- [ ] 3.2 A descarga do GA36 (com o cabo se ele não carregar por ele; sem o cabo, lida depois pelas métricas do cartão) e a carga completa. Verificação: as mesmas da 2.1 e da 2.2.

## 4. Decisão

- [x] 4.1 (**decisão do usuário em 2026-12-14: o desligamento automático fica desligado de fábrica**, e quem quiser liga na tela Energia. Os limites medidos do R36S (`warn=20 critical=13 critical_mv=3250`) já estão na imagem, aplicados a pedido dele: valem para o aviso e, com a opção ligada, para o desligamento. A trava do boot fica como está, abaixo de 7% ou 3,50 V. Nada a construir) Com o usuário: o padrão de fábrica do desligamento por bateria baixa (a opção da 6.10, que o usuário pode mudar na tela) e os limites medidos dele e da trava do boot. Verificação: a decisão anotada aqui; se religar, o build e a prova numa descarga.

## 6. Proteção de carga (P-125; pedido do usuário, 2026-12-14)

- [x] 6.1 (**Resultado, 2026-12-14, R36S boot 375, build `20261214-104930`, com o usuário: o bit 7 NÃO é uma pausa.** Antes: `0xe4 = 0x82`, `Charging` a +318 mA, 4,04 V. Ao gravar `inhibit-charge` (bit 7 a 0), o console **desligou na hora**, com o carregador de tomada ligado e a bateria a ~85% real. A porta USB sumiu do PC e o console não religou pelo botão. Consequências:
  - o RK817 fica **sem pausa**; o patch 0037 virou só o teto (sem `charge_behaviour`, o bit 7 só é posto em 1 no probe);
  - o `lume-power` do R36S usa só o teto.

  Achado no mesmo boot: o medidor do RK817 marcava 10% e 317 mAh, o mesmo valor de antes do corte da 2.1, com a tensão em 4,04 V. **Ele não conta a carga feita com o console desligado.** Corrigir isso pede a carga completa da 2.2 com o console ligado e sem o teto.

  O texto abaixo é o plano original) (2026-12-14, revisto depois da 6.2a: a prova agora é com o kernel novo. O patch 0037 usa o bit 7 de `0xe4`, o `CHRG_EN` do driver da Rockchip, que só grava 1; gravar 0 para pausar nunca foi provado. Ordem com o R36S no carregador e no cabo, abaixo de 4,1 V: ler `0xe4`, esperando o bit 7 em 1 e os bits 6:4 em 010; gravar `inhibit-charge` no `charge_behaviour`: o bit 7 vai a 0, a corrente cai a ~0 em até 8 s e o console segue ligado; gravar `auto`: a carga volta; tirar e pôr o carregador com a pausa ligada: ela continua; o teto `4100000` aceito, e `4250000`, `4120000` e `4000000` recusados; reboot com a pausa: o bit 7 volta a 1. Até essa prova, o R36S com o kernel novo não fica no carregador sem acompanhamento. Se o bit 7 não parar a carga, nunca usar o bit 6 de `0xe4` nem o de `0xe6` (`USB_SYS_EN`)) R36S com o carregador de tomada (D7): ler os registros `0xe4` a `0xe6` e `0xeb` do RK817 (debugfs do regmap) carregando; achar o bit que para a carga (o `RK817_CHRG_EN` do cabeçalho ou o equivalente) por uma escrita de poucos segundos, com a corrente indo a zero ou negativa e voltando; conferir que o console fica alimentado pela entrada com a carga parada. Verificação: o bit, a corrente antes, durante e depois, e a alimentação anotados aqui.
- [x] 6.2 (**fechada em 2026-12-14, revista depois da 6.1:** a pausa saiu do patch, que virou `0037-power-supply-rk817-let-user-space-cap-the-charge.patch`: só o teto gravável, o bit 7 ligado no probe, sem `charge_behaviour` e sem gancho de desligamento. No R36S desde o boot 379, kernel do build `20261214-114424`: `constant_charge_voltage_max` gravável (`-rw-r--r--`), 4200000 → 4100000 pelo `lume-power` e de volta a 4200000 na carga de recalibração, sem `charge_behaviour`; boot 385 com o carregador ligado e o teto em 4100000. O teste `test_rk817_charge_controls_for_lume_power` cobre a série. Histórico da 6.2a, por subagente `opus`, commit 84e6dda, revisada:
  - patch `0037-power-supply-rk817-let-user-space-cap-and-pause-the-charge.patch`;
  - `constant_charge_voltage_max` gravável, de 4,10 V até o valor do device tree, em passos de 50 mV;
  - `charge_behaviour` (`auto`, `inhibit-charge`) pelo bit 7 de `0xe4`, lido do chip;
  - a tensão e a pausa regravadas a cada evento de plugue, com um mutex;
  - o probe liga a carga e o `.shutdown` desfaz a pausa;
  - `rk817_charger.c` em `OWN_DRIVER_FILES`, então um warning derruba o build;
  - teste `test_rk817_charge_controls_for_lume_power`; aplica limpo no 6.18.62; 180 testes do kernel passando.

  Falta compilar no build da 6.6 e provar o bit na 6.1) Patch do kernel do R36S (D7), numerado na série do kernel: no `rk817_charger`, `constant_charge_voltage_max` gravável nos passos de 50 mV a partir de 4,10 V, nunca acima do device tree, e `charge_behaviour` (`auto`, `inhibit-charge`) pelo bit da 6.1. Verificação: o build do kernel do R36S sem aviso novo; o teste dos patches do kernel (série e ordem).
- [x] 6.3 (2026-12-14: linha `charge [limit=] [cap=]` no validador e no `lume-power`, o teto, a pausa só carregando, a recalibração por dias ou ciclos com o registro em `ROMS/system/lume/charge.state`, os eventos e `docs/LOGS.md`; 11 testes novos em `test_power_service.py`, os 92 de energia e a suíte de unidade, 3301, passando) `lume-power` (D6, D8, D10): o teto no boot (`charge_cap`), a pausa e a retomada pelo nível com a carga contada (`charge_limit`, 5 pontos de histerese), a carga completa de recalibração (14 dias ou 15 ciclos), a data da última carga completa no cartão, os eventos; os controles de cada console por nome (o `voltage_max`/`status` do `axp20x_battery`, o `constant_charge_voltage_max`/`charge_behaviour` do `rk817-battery`), sem nada quando o driver não os tem (vm). Os ajustes no `power.conf` com o padrão de fábrica e a recusa de valores inválidos. Verificação: testes de shell do `lume-power` com um `/sys` falso (pausa a 80, sem repetir; retomada a 74; recalibração vencida; teto no boot; proteção desligada; valor inválido; driver sem controle).
- [x] 6.10 (2026-12-14: `shutdown=on|off` no validador e no `lume-power`, a linha `shutdown on|off` no `power.state` para a tela, o evento uma vez por descarga; 3 testes novos e o de recusa ajustado, os de energia passando) Chave do desligamento por bateria crítica (D9; pedido do usuário, 2026-12-14): `shutdown=on|off` na linha `battery` do `power.conf` (validador e `lume-power`), o padrão da imagem sem a chave, a linha de evento única quando o nível crítico chega com o desligamento desligado, `docs/LOGS.md`. Verificação: testes do `lume-power` (a chave liga e desliga, o padrão sem a chave, o `reload`, valor inválido recusado).
- [x] 6.11 (R36S, build `20261214-145250`, boot 384: `14:54:54 384 power OK battery: charge cap 4100 mV` e `profile: boot -> default`, no horário local como os eventos seguintes, `14:55:02 ... menu -> menu`; antes, `17:46` no boot 383) Horário dos eventos adiantados do `lume-power` (pedido do usuário, 2026-12-14). Visto nos boots 380 e 383 do R36S: os eventos gravados antes de o boot ser numerado saíam em UTC (`17:46`), e os seguintes no horário local (`14:46`). A causa: o `pw_event` carimbava com um `date` no fuso do processo, e o `lume-persist` só define o `/etc/timezone` depois que o serviço sobe. Agora o evento adiantado guarda os segundos desde a época e o `pw_events_flush` escreve a data com o `log_stamp` novo do `logs.sh` (a conta do `log_clock`, no fuso em vigor). Testes: `log_stamp` na suíte de logs em busybox, o de eventos adiantados do `lume-power` (época guardada, data local escrita), 103 de energia e do `lume-logd`. Verificação: no boot seguinte do R36S, as linhas `power` do começo do boot com o mesmo horário local das outras.
- [ ] 6.12 A porcentagem mostrada é a carga real (pedido do usuário, 2026-12-14; P-127 (b); a recomendação aceita: manter `critical=13` até esta tarefa). O medidor do R36S lê 5 a 10 pontos alto perto do fim, e o console apaga com ele em 10% (2.3), então a barra, o aviso e o limite de desligamento usam um número que engana.
  - Uma correção por console, a partir das descargas medidas (2.1 no R36S, 3.2 no GA36): a porcentagem do medidor (ou a carga contada) vira a carga real até o corte, com 0% no ponto em que o console apaga. Uma só função, usada pelo `lume-power` (aviso e desligamento), pela barra do launcher e pelo `lume-menu`.
  - Os limites voltam a números diretos: aviso perto de 10% e desligamento perto de 3–5% mostrados, revistos com o usuário.
  - Nada novo no caminho do boot. A trava do initramfs fica pela tensão.
  - Verificação: testes da conta nos pontos da curva medida (o medidor em 10% dá 0%, o medidor em 14% dá ~4%); no R36S e no GA36, uma descarga em que o aviso e o desligamento chegam nos números mostrados e a barra não fica parada em 10% no fim.
- [x] 6.4 (2026-12-14, subagente `sonnet`, commit dd2e560: item "Energia" nas Configurações, entre Brilho e Sistema, com três linhas. "Proteção da bateria" vem ligada, "Parar a carga em" 80/85/90 só aparece com a proteção ligada, e "Desligar com bateria crítica" vem desligado. Régua em 60 telas, 4 temas × 3 idiomas × 5 estados, sem corte nem sobreposição. A lista das Configurações foi de 12 para 13 itens e passaria do limite: o espaço dos itens caiu de `.2em` para `.1em`, de 29,7 para 26,3 px, em todas as telas das Configurações. Decisões do usuário anotadas no `design-das-telas.md`. **Aprovado pelo usuário em 2026-12-14**, com as quatro recomendações: lista compacta, a linha do nível some, o nome "Energia" e sem confirmação) Protótipo da tela de Energia com "Proteção da bateria" e o nível, e "Desligar com bateria crítica" (D9; P-85): seção no `docs/lume-launcher/design-das-telas.md`, régua a 640x480, textos en/pt/es, a confirmação com o "Sim" em cima. Verificação: a régua igual à do protótipo e a aprovação do usuário no navegador (data anotada).
- [x] 6.5 (**tela feita em 2026-12-14** pelo agente principal: item "Energia" entre Brilho e Sistema, `Energy::read` do `power.state` (ou do `power.conf`, ou de fábrica), cada troca grava uma linha no `power.conf` pelo `PowerConf::set` e manda `reload` ao `lume-power`, sem confirmação. A proteção desligada grava `charge limit=100 cap=off`, e a ligada grava `limit=<nível> cap=on`. O nível gira 80/85/90. **Achado na régua do Rust:** o texto das linhas é 1,05 em (16,8 px), não os 16 px do protótipo, então "Desligar com bateria crítica" + "Desligado" não cabia em pt e es com a Roboto real. A linha passou a se chamar "Desligamento automático" / "Automatic power off" / "Apagado automático", a nota dela começa com "Com a bateria crítica.", e em es "Protección de batería". **R36S sem pausa (6.1):** o `lume-power` publica `charge_pause on|off` no `power.state` (GA36 on, R36S off), e no R36S a linha "Parar a carga em" não aparece; a nota da proteção diz só o teto. A lista das Configurações do Rust já rola, então o espaçamento ficou como estava: 13 itens cabem, e 14 (Bluetooth e modo avançado) rolam um. Testes: `energy_panel_writes_power_conf_and_hides_the_level` (sem corte nos 3 idiomas com a Roboto), `lume-ui` 125+79+20 nas duas execuções, `lume-core` 182, `test_power_service` 65 com `test_the_axp_publishes_that_it_can_pause`. **R36S, build `20261214-144330`, boot 383: `charge_pause off` publicado, a tela com duas linhas; aprovada pelo usuário em 2026-12-14 ("a tela Energia está ok").** 6.5a feita em 2026-12-14 por subagente `sonnet`, commit 636dceb: no `lume-core`, `Setting::Charge`, `Setting::Shutdown`, `charge_limit()`/`charge_cap()`/`battery_shutdown()` e os campos novos do `PowerState`; 158 testes do `lume-core` e os do `lume-ui` passando. Um `Shutdown` num cartão sem linha `battery` grava `warn` e `critical` do estado; o `critical_mv` e o `ir_mohm` da imagem ficam de fora, mas hoje são iguais aos padrões, 3450 e 110. Falta a tela, depois da 6.4 aprovada) A tela no launcher, como no protótipo aprovado, gravando no `power.conf` pelo caminho de ajustes que já existe e pedindo ao `lume-power` para reler. Verificação: testes do `lume-ui` e dos textos.
- [ ] 6.6 Builds dos dois consoles (kernel do R36S com o patch da 6.2, `lume-power`, `lume-ui`) e o push. Verificação: builds sem erro.
- [ ] 6.7 R36S com o carregador (usuário; depois da calibração da 2.2): ligado, a carga para em 80% com `battery OK charge paused`, o `bat_status` em `Not charging`, e volta abaixo de 75%; desligado no carregador por uma noite, a tensão no boot seguinte fica no teto (4,10 V, nunca 4,20 V); o `charge_full` lido antes e depois de duas cargas com teto. Verificação: eventos e números anotados aqui. Se o `charge_full` cair, aplica-se o plano dos riscos do design (teto só com o console desligado).
- [ ] 6.8 O mesmo da 6.7 no GA36. Verificação: a mesma.
- [ ] 6.9 Os números de fábrica revistos com a 2.3 e as provas: o nível de 80%, o teto de 4,10 V e o intervalo da recalibração. Verificação: anotados aqui e no design; se um número mudar, o build e o push.

## 7. Provas de bateria dos dois consoles (vindas da P-129 e da P-122)

Pedido do usuário (2026-12-14): todos os testes de bateria nesta change. Os itens (a) a (f) da P-129 e a prova da P-122 ficam aqui; a P-129 e a P-122 apontam para esta change.

- [ ] 7.1 Desligamento seguro na descarga, nos dois consoles, com o desligamento automático **ligado** na tela Energia (de fábrica ele vem desligado, 4.1): um jogo aberto até o limite. Verificação: o aviso no nível do `warn` (R36S 20%, GA36 10%), `shutdown: battery critical (<n>%, <mV> mV, est <mV> mV)` no nível do `critical` ou da tensão, o console **fica desligado** sem religar sozinho em 15 min (o laço da P-122) e, no boot seguinte com o carregador, `shutdown OK previous: low battery (boot <n>)`. A descarga do R36S da 2.1 já mostrou que, com a opção desligada, ele apaga no corte da bateria e fica desligado.
- [ ] 7.2 A trava do boot sem carregador (P-129 b): com a bateria abaixo de 7% ou 3,50 V, apertar o botão não passa do initramfs. Verificação: a linha `lume: battery: ... powering off` no log do kernel do boot seguinte, que não conta no `.boot`.
- [ ] 7.3 Carregador fraco com a bateria vazia (P-129 c): no USB do PC, o console desliga para carregar; se o PMIC religar sozinho, o ciclo é curto (só o initramfs) e termina quando a bateria passa de 3,50 V. Verificação: os boots curtos e o fim do ciclo anotados.
- [ ] 7.4 O PMIC religa sozinho? (P-129 e, P-122): quando o RK817 e o AXP223 ligam sem o botão (carregador presente, tensão que volta depois do corte); se houver registrador seguro para isso, o "ligar com o carregador" desligado. **Nenhuma escrita em registrador de carga do RK817 sem o OK do usuário (o bit 7 do 0xE4 desligou o R36S, 6.1).** Verificação: o comportamento de cada console anotado, e a P-122 fechada ou com a causa.
- [ ] 7.5 A resistência interna (P-129 f): o `ir_mohm=110` contra a queda real de tensão por corrente de cada console, pelas descargas da 2.1 e da 3.2. Verificação: o valor medido de cada console anotado; se diferir além do ruído, o perfil do console corrigido.

## 8. Núcleos ociosos (movida da `lume-gpu` 5.17 em 2026-12-19, porque só daria energia)

- [ ] 8.1 Desligar os núcleos que o jogo não usa (hotplug), por um campo novo dos perfis do `lume-powerctl`, aplicado ao entrar no jogo e desfeito ao sair. Já medido na `lume-gpu` 5.17: a folga térmica não falta em nenhum console; no R36S os núcleos parados já dormem sozinhos no estado mais fundo; no GA36 não há cpuidle, e só o hotplug serve. Só entra com um A/B de energia na bateria que mostre ganho. Verificação: testes do `lume-powerctl` (aplica, desfaz, perfil sem o campo igual a antes); no aparelho, os núcleos voltam ao sair do jogo, e a corrente média com e sem, na bateria.
- [ ] 8.2 CPU com o console parado no menu. Primeira medição do `tests/device/integration_check.py` num console (2026-12-27, no cabo, clock no mínimo): 3,8% de um núcleo no GA36 e 4,6% no R36S, para um limite de 3%. Não há um gasto dominante; em 60 s no GA36: troca de clock (`sugov`) 830 ms, `lume-ui` 570 ms, `usb-gadget` 550 ms (com o cabo) e `lume-logd` 400 ms. Medir de novo sem o cabo (o relatório sai pelo Wi-Fi ou pelo log), comparar a corrente da bateria e só então decidir entre reduzir as voltas e corrigir o limite do teste. Verificação: o teste passa nos dois consoles, com o motivo do limite anotado.

## 5. Fechamento

- [ ] 5.1 `docs/PENDENCIAS.md`: P-98 (o registro contínuo feito), P-125 (a proteção de carga feita), P-127 (a calibração e os números), P-129 e P-122 (as provas do grupo 7) movidas para "Concluídas". Verificação: `openspec validate battery-tracking --strict`.
