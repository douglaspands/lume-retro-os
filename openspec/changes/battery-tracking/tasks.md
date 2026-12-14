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
| 5.1 | 4.1 | — | PR | — | 8 |

Modelos: nenhum nó AG, nada a aprovar.

Janelas de aparelho:
- R36S no cabo, sem o usuário: 2.1, a descarga de uma noite.
- O usuário: 2.2, a carga completa do R36S com o carregador de tomada, sem interromper.
- GA36 no cabo: 3.1; a descarga dele (3.2) com ou sem o cabo, conforme a 3.1.

## 1. Código

- [x] 1.1 (2026-12-13: `test_lume_logd.py` 26 de 26, com três testes novos: a carga em mAh no fim da linha, o gasto de uma partida de 4 mAh a 250 mA sem nome do jogo, a partida no carregador marcada; a suíte de shell dos logs passando) Colunas e evento no `lume-logd` (D1, D2): `bat_mah` e `bat_full_mah` no fim da linha das métricas (C e o cabeçalho do shell), o evento `energy` no fim de cada partida, `docs/LOGS.md`. Verificação: `tests/unit/test_lume_logd.py` e a suíte de shell `tests/logs/test_logs.sh`.
- [x] 1.2 (2026-12-13: 4 testes passando; mV e mA truncados para zero como o `logd`) `lume_tool.battery_watch` (D3): leitura pelo cabo a cada 30 s, CSV, corte depois de 3 leituras sem resposta, 15 min de espera pela volta, resumo em JSON. Verificação: `tests/unit/test_battery_watch.py`.
- [ ] 1.3 (R36S, 2026-12-14, build `20261213-235732`, boot 368: `battery-energy-event.toml` passou; o cabeçalho termina em `bat_mah,bat_full_mah`, as linhas com a carga em mAh, e 55 s de Doom deram `energy OK game: core=doom duration=55s mah=6 mwh=26.3 avg_ma=451 avg_mw=1719`: 451 mA × 55 s = 6,9 mAh, conferindo com o contador. GA36: build `20261214-000628` pronto; falta o push com o GA36 no cabo e a prova lá) Builds dos dois consoles com `lume-logd` e `lume-core`, push. Verificação: builds sem erro; no R36S, a linha das métricas termina com a carga em mAh e um jogo fechado grava o evento `energy`.

## 2. Calibração no R36S

- [ ] 2.1 (começou em 2026-12-14 03:07 UTC, boot 368, com 67%, 3804 mV, −472 mA e 2113 mAh; `battery-discharge-start.toml` e `battery_watch` gravando em `var/battery/r36s-20261214.csv`) Descarga até o fim no cabo (D4, D5): o `battery_watch` gravando em `var/battery/r36s-<data>.csv` e um jogo do Doom em demonstração até o corte. Verificação: o resumo com a curva, a tensão do corte, a carga contada contra a capacidade aprendida e se o console religou sozinho; o `events.log` do boot seguinte.
- [ ] 2.2 Carga completa sem interrupção (usuário): carregador de tomada até `Full`, com o console desligado ou ligado. Verificação: `charge_full` e `charge_now` lidos depois, anotados aqui.
- [ ] 2.3 A comparação (D4): a carga contada na descarga contra a capacidade aprendida depois da carga; a porcentagem contra a carga ao longo da curva; a tensão de cada porcentagem sob a carga do jogo; a proposta de limites para o aviso e o desligamento (P-129). Verificação: números anotados aqui e na P-127.

## 3. GA36

- [ ] 3.1 GA36 no cabo: o que o AXP223 expõe (`charge_now`, `current_now`) e se o cabo de dados carrega (`axp20x-usb` online, corrente positiva). Verificação: anotado aqui e no `docs/BRINGUP-GA36.md`.
- [ ] 3.2 A descarga do GA36 (com o cabo se ele não carregar por ele; sem o cabo, lida depois pelas métricas do cartão) e a carga completa. Verificação: as mesmas da 2.1 e da 2.2.

## 4. Decisão

- [ ] 4.1 Com o usuário: religar o desligamento por bateria baixa e a trava do boot com os limites medidos, ou manter desligados. Verificação: a decisão anotada aqui; se religar, o build e a prova numa descarga.

## 5. Fechamento

- [ ] 5.1 `docs/PENDENCIAS.md`: P-98 (o registro contínuo feito), P-127 (a calibração e os números), P-129 (o que a descarga provou). Verificação: `openspec validate battery-tracking --strict`.
