# Otimização no código dos emuladores

Change `emulator-code-tuning`. Os jogos são números; o mapa fica fora do git. Todas as medições são A, B, A, na mesma cena, com o clock fixo. O alvo é a velocidade do console original (D8): nenhuma opção de fábrica, resolução ou contagem de ciclos mudou.

## N64: `parallel_n64_lume`, patches 0006 a 0012 (tarefa 2.3)

2026-12-28. Tempo da thread de emulação por quadro, nos quadros 1500 a 3000, sem o perfilador. A é o core de antes; B é o core com os sete patches.

| Console | Jogo | A | B | A de novo | Tempo a menos |
|---|---|---|---|---|---|
| GA36 | 1 | 23,43 ms (70,9% da velocidade) | **14,09 ms (98,7%)** | 23,46 ms | 40% |
| GA36 | 3 | 28,79 ms (56,9%) | **19,92 ms (80,3%)** | 28,78 ms | 31% |
| GA36 | 4 | 17,88 ms (77,6%) | **15,81 ms (81,9%)** | 17,83 ms | 11% |
| R36S | 1 | 25,33 ms (64,7%) | **15,35 ms (92,6%)** | 25,78 ms | 40% |
| R36S | 3 | 26,45 ms (60,3%) | **20,52 ms (74,2%)** | 26,42 ms | 22% |
| R36S | 4 | 19,71 ms (77,5%) | **17,53 ms (81,7%)** | 19,81 ms | 11% |

**Onde o tempo era gasto** (jogos 1 / 3 / 4):

| Parte da thread | GA36 | R36S |
|---|---|---|
| Core | 55 / 48 / 30% | 51 / 41 / 26% |
| Mesa | 18 / 23 / 31% | 18 / 24 / 29% |
| Kernel | 9 / 11 / 15% | 14 / 17 / 26% |
| Código do dynarec | 11 / 11 / 13% | 11 / 12 / 12% |

O ponto mais caro era do próprio core: as instruções que ligam e desligam as interrupções passavam pelo interpretador (35 a 37% da thread no jogo 1 do GA36).

**Os patches:**

| Patch | O que faz |
|---|---|
| 0006 | movimentos do CP0 e `ERET` sem o interpretador |
| 0007 | ligação direta dos desvios condicionais entre blocos (só arm64) |
| 0008 | cache pequeno na frente da tabela de endereços compilados |
| 0009 | mixer e reamostragem do som em NEON |
| 0010 | Glide64 não repete um estado do GL que já está valendo |
| 0011 | hash das texturas em NEON (só armv7) |
| 0012 | Glide64 manda só os uniforms que mudaram; ganho pequeno, só no GA36 |

- Os patches 0006 a 0009 foram medidos em grupos: a parte de cada um não é conhecida. O 0008 não teve A, B, A no GA36.
- **Recusado:** leitura da memória de textura em NEON. Correta, mas sem ganho em três jogos no GA36.
- **O jogo é o mesmo:** estado inteiro, som e imagem iguais aos de antes em 9 jogos por 2400 quadros, nas duas arquiteturas (no PC, com o angrylion). As imagens do Glide64 são iguais em 10 jogos no armv7 e 9 no aarch64. Estados salvos antes abrem e continuam iguais.
- **Depois de uma atualização, comparar as imagens do Glide64 em todos os jogos de teste:** um erro do 0010 mudava 2 de 1707 imagens em um jogo só, e o primeiro conjunto não mostrou. Foi corrigido antes da entrega.
- **PGO:** 14 funções no armv7 e 15 no aarch64 não combinam mais com o perfil. Os ganhos acima já contam essa perda.
- **Para vigiar:** uma medição no GA36 parou antes do primeiro quadro, numa versão intermediária. Não se repetiu, e a causa não foi encontrada.
- **O que resta** é quase todo do Mesa e do kernel, fora do alcance desta change (D4).
