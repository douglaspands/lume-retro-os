# Proposal

## Why

O usuário quer acompanhar com precisão o gasto de bateria nos testes (2026-12-13). Hoje as
métricas guardam a porcentagem do medidor (1% são ~31 mAh no R36S), a tensão e a corrente a cada
5 s, mas não a carga que o medidor conta, e nenhum número diz quanto uma partida gastou. O medidor
do RK817 nunca foi calibrado num ciclo completo: a `r36s-baseline` registrou que ele lê alto, o
desligamento por bateria baixa e a trava do boot estão desligados desde 22/11 à espera dessa
calibração (P-127, P-129), e a P-98 pede o registro contínuo do consumo como base do aprendizado.

## What Changes

- As métricas ganham a carga contada pelo medidor e a capacidade aprendida, em mAh
  (`bat_mah`, `bat_full_mah`), no fim da linha.
- Cada partida termina com um evento `energy` no `events.log`: a queda da carga em mAh, a energia
  em mWh somada das amostras, a corrente e a potência médias, sem nome de jogo, marcado quando o
  console esteve no carregador.
- Um comando no PC acompanha uma descarga pelo cabo a cada 30 s e guarda a curva até o corte,
  inclusive o último minuto que o cartão perde, e diz se o console religou sozinho (P-122).
- O ciclo de calibração do R36S: descarga até o fim acompanhada pelo PC, carga completa sem
  interrupção e a comparação da capacidade aprendida com a carga contada; o mesmo no GA36 depois de
  saber se o cabo de dados o carrega.
- Com os números do ciclo, a decisão de religar o desligamento por bateria baixa e a trava do
  boot com limites medidos (fica com o usuário).
- **Proteção de carga (P-125, pedido do usuário em 2026-12-14, "como no celular"), ligada de
  fábrica e em duas camadas:**
  - um teto de tensão de carga no chip, de 4,10 V em vez de 4,20 V, que vale também com o console
    desligado no carregador;
  - com o console ligado, uma pausa da carga num nível (80% de fábrica) que volta abaixo de 75%;
  - uma carga completa automática de tempos em tempos para o medidor se recalibrar;
  - a opção de desligar e o nível na tela de Energia.

  O GA36 já tem os controles no driver; o R36S ganha um patch de kernel no `rk817_charger`.

Fora do escopo: o modelo que aprende e o tempo restante na barra (P-98 (b) e (c)), o aviso na tela depois de um desligamento (P-126) e a recuperação de bateria gasta
(P-137).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `power-profiles`: requisitos novos do registro preciso da carga, do gasto por partida, da
  descarga acompanhada pelo PC e da proteção de carga. Entram como ADDED.

## Impact

- `aports/lume-logd/logd.c` (colunas e evento), `aports/lume-core/files/usr/libexec/lume/logd`
  (o mesmo cabeçalho no shell), `src/lume_tool/battery_watch.py` (novo).
- Testes: `tests/unit/test_lume_logd.py`, `tests/logs/test_logs.sh`,
  `tests/unit/test_battery_watch.py`.
- Proteção de carga: um patch novo do kernel do R36S (`rk817_charger`: tensão máxima e
  habilitação da carga graváveis), o serviço de energia (`lume-power`) com a regra da pausa, o
  arquivo de ajustes de energia do cartão, a tela de Energia do launcher (protótipo antes do
  código) e os textos en, pt e es.
- `docs/LOGS.md`, `docs/PENDENCIAS.md` (P-98, P-125, P-127, P-129).
- Builds dos dois consoles (o `lume-logd` é por arquitetura) e o push.
- Uso do R36S por uma noite inteira na descarga, e do usuário para a carga completa.
