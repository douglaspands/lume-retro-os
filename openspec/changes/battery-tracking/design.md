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

**Non-Goals:** o modelo que aprende e o tempo restante (outras pendências).

O limite de carga (P-125) entrou em 2026-12-14, a pedido do usuário (D6 a D10).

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

**D6. Proteção de carga em duas camadas, ligada de fábrica (P-125; decisão do usuário,
2026-12-14).** O lítio se desgasta mais parado em tensão alta (4,2 V) e no calor. Por isso as
duas camadas:
1. **O teto no chip:** a tensão de carga do carregador cai de 4,20 V para 4,10 V. O próprio PMIC
   para a carga nessa tensão (pela curva, ~85 a 90%; o número certo sai da 2.3), também com o
   console desligado, porque o registro fica no chip enquanto a bateria está ligada. O RK817 tem
   o passo de 4,10 V (`RK817_CHRG_VOL_SEL`, (4100 + 50 × n) mV) e o AXP223 tem
   `AXP20X_CHRG_CTRL1_TGT_4_1V`.
2. **A pausa, com o console ligado:** o `lume-power`, que já lê a bateria a cada 60 s no máximo
   (`pw_battery`), para a carga quando ela chega ao nível (80% de fábrica) e a religa abaixo do
   nível menos 5. A medida é a carga contada (`bat_mah` da D1) sobre a capacidade aprendida, e não
   a porcentagem, que no RK817 é estimada. O console segue alimentado pelo carregador com a carga
   parada: o PMIC alimenta o sistema pela entrada e não pela bateria. Isso é conferido na 6.4.

**D7. Os controles no kernel.**
- **GA36:** o `axp20x_battery` já tem a tensão máxima (`voltage_max`, gravável, que escreve o
  `TGT_VOLT`) e a carga liga e desliga por `status` (gravar `Charging` ou `Not charging` muda o
  `AXP20X_CHRG_CTRL1_ENABLE`). Não precisa de patch.
- **R36S:** o `rk817_charger` só deixa gravar `charge_full`. Um patch do kernel (série numerada,
  como os outros) torna graváveis:
  - `constant_charge_voltage_max`, nos passos do chip e nunca acima do valor do device tree;
  - a carga, pelo `charge_behaviour` padrão do kernel (`auto` e `inhibit-charge`).

  O bit da habilitação no RK817 é conferido no aparelho antes do patch (6.1): o cabeçalho tem
  `RK817_CHRG_EN`, mas o driver não o usa, e o lugar dele precisa de prova.

**D7, revisto em 2026-12-14 (6.1): o R36S fica só com o teto.** No RK817, zerar o bit 7 do `0xe4`, o `CHRG_EN` do driver da Rockchip, desligou o console na hora, com o carregador ligado. Por isso:
- o patch 0037 tira o `charge_behaviour`, e o bit 7 só é posto em 1, no probe;
- o `lume-power` não pausa no R36S;
- a camada da pausa vale só no GA36. No R36S, a proteção é o teto de 4,10 V, ligado ou desligado.

O registro da recalibração é um por console (`charge-<console>.state`), porque o cartão passa de um console para o outro.

**D8. A carga completa de recalibração.** Com o teto e a pausa, o medidor nunca vê o fim da carga
e perde a referência do cheio. O celular resolve isso com uma carga completa de vez em quando.
Aqui:
- O `lume-power` guarda no cartão a data da última carga completa (`status Full` com a tensão
  completa).
- Passados **14 dias** ou **15 ciclos equivalentes** desde ela, contados pela carga que entrou, a
  próxima carga vai até o fim: teto em 4,20 V, sem pausa. O `events.log` registra `battery OK
  full charge for calibration`.
- Os números de fábrica são revistos na 2.3 com a deriva do medidor medida.

**D9. Os ajustes e a tela.**
- No `power.conf` do cartão, uma linha `charge [limit=<50..100>] [cap=on|off]`, na mesma
  gramática das linhas `battery` e `idle`: `limit` é 80 de fábrica (100 desliga a pausa), e
  `cap=off` volta para 4,20 V. O validador que já existe recusa um valor inválido com uma linha no
  log e fica o padrão; o `power.state` mostra `charge <origem> limit=… cap=…`.
- O desligamento por bateria crítica (pedido do usuário, 2026-12-14: "pode incomodar quem quer
  usar até o fim") vira a chave `shutdown=on|off` da linha `battery`. Sem a chave vale o padrão da
  imagem: hoje `off` (`PW_BAT_SHUTDOWN=0`), até a decisão da 4.1. Desligado, o aviso continua,
  e a leitura crítica dá uma linha `battery: critical, automatic shutdown off`, uma vez por
  descarga. A trava de emergência do boot (initramfs, 3,30 V) não é opção: ela só impede um boot
  sem energia para terminar, que deixaria o cartão sujo.
- Na tela de Energia do launcher (P-85), duas opções:
  - "Proteção da bateria": ligada ou desligada, e o nível (80, 85, 90);
  - "Desligar com bateria crítica": ligado ou desligado. Protótipo a 640x480 com a régua antes do código, aprovado pelo usuário. Textos
  en, pt e es.

**D10. Os eventos.** O `lume-power` registra cada mudança, sem repetir a mesma em seguida, na
categoria `power`:
- `OK battery: charge paused at <n>%`;
- `OK battery: charge resumed at <n>%`;
- `OK battery: charge cap <mV> mV`, no boot e a cada troca;
- `OK battery: full charge for calibration (<dias> days, <n> cycles)` e `… done`;
- `FAIL battery: charge cap not supported (<arquivo>)`, uma vez, quando o driver recusa.

A pausa só começa com a bateria carregando (`Charging` ou `Full`). Um carregador que não segura
a carga deixa a bateria descarregando, e aí não há o que parar.

O `logd` continua com o `bat_status` (`Not charging` durante a pausa).

## Risks / Trade-offs

- [O corte do PMIC no fim da descarga é abrupto e pode sujar o cartão] → o plano da calibração
  (descarga completa e carga completa) foi o que o usuário mandou executar em 2026-12-13. O `/boot` fica só leitura em uso, o `persist` grava pouco, e a verificação do
  cartão no boot seguinte trata a `ROMS`.
- [O console pode religar sozinho com o VBUS do cabo (P-122)] → é um dos dados que se quer; a
  trava de emergência do boot desliga de novo abaixo de 3,30 V.
- [O GA36 pode carregar pelo cabo] → conferir antes; se carregar, a descarga dele é sem o cabo,
  lida depois pelas métricas do cartão.
- [O medidor do RK817 pode tomar o fim da carga em 4,10 V por "cheio" e reaprender uma
  capacidade menor] → a 6.4 lê o `charge_full` depois de cargas com teto. Se ele cair, o teto do
  chip só vale com o console desligado: o `lume-power` volta a 4,20 V no boot e faz só a pausa,
  e põe o teto de novo antes de desligar.
- [Uma escrita errada no registro de carga do PMIC] → o patch só aceita os passos do chip, nunca
  acima do device tree, e o boot sem o `lume-power` fica com o valor do device tree. A prova é no
  R36S com o PC acompanhando a tensão pela `battery_watch`.
- [A pausa deixa o console a 80% quando o usuário precisa da carga cheia para viajar] → a tela
  de Energia desliga a proteção; uma opção "carregar até 100% uma vez" fica para depois, se o
  usuário pedir.

## Migration Plan

Atualização comum pelo `lume push`. As colunas novas ficam no fim; leitores por nome de coluna não
mudam.
