# Design

## Context

Motivação em `proposal.md`. O que já existe e molda o plano:

- O `lume-logd` (C) amostra a cada 5 s a porcentagem (`capacity`), a tensão e a corrente
  (`voltage_now`/`current_now`, ou `voltage_avg`/`current_avg` no RK817 do R36S) e o estado, e
  grava o lote no cartão a cada 60 s (`logs.conf`, `flush`). Um corte de energia perde até o
  último minuto.
- O RK817 do R36S expõe `charge_now` (carga contada, µAh), `charge_full` (capacidade aprendida)
  e `charge_full_design`; medido em 2026-12-13: 2209 de 3156 mAh = 70%, igual à porcentagem, e a
  capacidade aprendida a 99% da de projeto. O AXP223 do GA36 ainda não foi olhado.
- O cabo de dados não carrega o R36S (`rk817-charger online=0`): uma descarga pode ser
  acompanhada com o cabo ligado. O GA36 não foi conferido.
- O desligamento por bateria baixa (`PW_BAT_SHUTDOWN=0`) está desligado até a calibração; a
  trava de emergência do boot (3,30 V estimados) continua.

## Goals / Non-Goals

**Goals:** medir o gasto de bateria com precisão de mAh, por partida e ao longo de uma descarga,
sem custo perceptível no console; calibrar o medidor num ciclo completo e decidir, com números,
os limites do aviso e do desligamento.

**Non-Goals:** o modelo que aprende, o tempo restante e o limite de carga (outras pendências).

## Decisions

**D1. A carga contada é a medida principal.** A precisão vem de três fontes, em ordem:
1. a carga contada pelo medidor (`charge_now`), que integra a corrente no próprio chip, em µAh e
   sem depender da amostragem. Uma queda de carga entre dois instantes é o gasto real;
2. a energia somada das amostras (tensão × corrente × intervalo), como conferência
   independente e para dar mWh, que comparam consoles com tensões diferentes;
3. a porcentagem, só para o usuário, porque um ponto são ~31 mAh e ela depende da calibração.

As colunas `bat_mah` e `bat_full_mah` vão no fim da linha das métricas para não deslocar as
colunas que as ferramentas leem; vazias sem contador.

**D2. Um evento por partida.** O `logd` já acompanha o jogo aberto (`game_track`) nos dois modos
(launcher e RetroArch como frontend). Ele soma a energia a cada amostra do jogo, guarda a carga do
início e, quando o jogo fecha, grava `energy OK game: core=… duration=… mah=… mwh=… avg_ma=…
avg_mw=…`, com `charger` quando alguma amostra não estava descarregando. Sem conteúdo, só o core.

**D3. A descarga vista do PC.** `lume_tool.battery_watch` lê pelo cabo a cada 30 s e grava num
CSV do PC (`var/battery/`, fora do git). Depois de 3 leituras sem resposta, anota o corte e
continua por 15 min para ver se o console religa sozinho (P-122). O resumo traz a carga contada no
caminho, a tensão mínima e a do corte.

**D4. O ciclo de calibração.** Com o medidor descalibrado, o desligamento por bateria baixa
continua desligado durante a descarga: o console vai até o corte do PMIC. Isso calibra o zero do
medidor e mostra a tensão real do corte. Depois vem uma carga completa sem interrupção até `Full`,
feita pelo usuário com o carregador de tomada, que calibra o cheio. A capacidade aprendida
(`charge_full`) e a carga contada na descarga são comparadas. Os limites do aviso e do
desligamento são revistos com a curva medida, e religá-los fica com o usuário.

**D5. Um jogo leve durante a descarga.** A descarga roda um jogo do Doom em demonstração (a
mesma carga do começo ao fim, ~400 a 470 mA no R36S), sem nome em registro.

## Risks / Trade-offs

- [O corte do PMIC no fim da descarga é abrupto e pode sujar o cartão] → o plano da calibração
  (descarga completa e carga completa) foi o que o usuário mandou executar em 2026-12-13. O `/boot` fica só leitura em uso, o `persist` grava pouco, e a verificação do
  cartão no boot seguinte trata a `ROMS`.
- [O console pode religar sozinho com o VBUS do cabo (P-122)] → é um dos dados que se quer; a
  trava de emergência do boot desliga de novo abaixo de 3,30 V.
- [O GA36 pode carregar pelo cabo] → conferir antes; se carregar, a descarga dele é sem o cabo,
  lida depois pelas métricas do cartão.

## Migration Plan

Atualização comum pelo `lume push`. As colunas novas ficam no fim; leitores por nome de coluna não
mudam.
