# P-95: o que os registros dizem, roteiro do usuário e ordem dos testes (2026-12-30)

## O que os registros do GA36 dizem (boots 566 a 595, 27 a 29/12)

O sistema só guardava o nível do brilho em cada início. Baixar o brilho pode ter sido só preferência, e uma descida
desfeita no mesmo boot não aparece. Minutos de uso por temperatura do processador:

| Nível no início | Horas | ≥ 60 °C | ≥ 66 °C | ≥ 70 °C | Depois |
|---|---|---|---|---|---|
| 5 (boots 566 a 575) | 5,3 | 11 min | menos de 1 min por boot | 0 | desceu para 4 durante o 575, que ficou abaixo de 62 °C |
| 4 (576 a 585) | 24,0 | 495 min | 330 min | 256 min | desceu para 3 durante o 585, que teve 264 min ≥ 66 °C |
| 3 (586 a 594) | 21,4 | 577 min | 276 min | 73 min | desceu para 2 durante o 594 (43 min ≥ 66 °C) |

- **Dá para afirmar:** nos boots 578, 580 e 583, no nível 4, o processador passou de 66 °C (até ~74 °C) e o brilho não
  foi baixado. A descida do 575 veio sem chegar a 66 °C.
- **Leitura possível, não provada:** os 66 °C do teste de 18/11 não bastam para explicar o que ele vê. O brilho (a
  corrente da luz de fundo) e o calor podem somar. Falta saber a hora exata de cada falha.
- **A partir da próxima imagem:** cada troca de brilho vira uma linha `display` no `events.log`, com temperatura e
  bateria do instante do primeiro toque (`docs/LOGS.md`).

## Roteiro do usuário (dois testes, ~45 min; de preferência já com a próxima imagem)

Se a tela piscar: **baixar o brilho com Fn + volume**, como sempre. É isso que marca a hora. Não subir de novo no teste.

1. **Brilho alto, frio e parado.** Console desligado há pelo menos 30 min, sem carregador. Ligar, brilho no 8, ficar na
   tela inicial 15 min.
2. **Brilho baixo, processador quente.** Sem carregador, brilho no 3, jogar 30 min um jogo pesado (PSP ou N64), do jeito
   normal. Não cobrir o console nem forçar o calor.

| Piscou no 1 | Piscou no 2 | Aponta para |
|---|---|---|
| sim | não | luz de fundo: corrente ou tensão da tela |
| não | sim | calor: sinal da tela (as variantes `e4`) |
| sim | sim | os dois; começar pelas variantes `e4` |
| não | não | repetir com brilho 8 **e** jogo pesado |

## Kernels de teste: ainda servem, e a ordem proposta

Os cinco patches (`e4-eotp`, `e4-nonburst`, `e4-slow`, `60hz`, `60hz-porch`) aplicam sem erro na árvore 7.3.9 com os
patches do GA36 (`patch --dry-run`, 2026-12-30). **Não foram compilados.** Pôr qualquer um no console é decisão do
usuário, com ele por perto.

1. Kernel normal, na condição em que a falha apareceu no roteiro: é a comparação, e sem falha nele nada se conclui.
2. `e4-eotp`: a menor mudança, e é o que a fábrica fazia. Pode virar padrão.
3. `e4-nonburst`: mesma velocidade de quadro. Pode virar padrão.
4. `e4-slow`: sinal 7,4% mais lento. Só diagnóstico (51 Hz): se só ele resolver, falta folga no sinal.
5. `60hz-porch`: só depois de resolvida a falha; dá os 60 Hz da P-25 com o sinal de hoje.
6. `60hz` por último: sinal 8,3% mais rápido, pode piorar a falha.

`e1` (tensão de 3,3 V) fica fora até o usuário aprovar. Se o roteiro apontar para a luz de fundo, as variantes `e4` não
tratam a causa: antes delas, medir as tensões do AXP223 por nível de brilho.
