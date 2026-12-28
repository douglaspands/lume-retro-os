# Otimização no código dos emuladores

Change `emulator-code-tuning`. Os jogos são números; o mapa fica fora do git. Todas as medições são A, B, A, na mesma cena, com o clock fixo. O alvo é a velocidade do console original (D8): nenhuma opção de fábrica, resolução ou contagem de ciclos mudou.

## SNES com Super FX: `snes9x2005_plus_lume`, patches 0003 a 0008 (tarefa 2.2)

2026-12-28. Dentro do RetroArch, 40 s da abertura dos jogos, sem botões:

| Console | Jogo | Core de antes | Core novo |
|---|---|---|---|
| GA36 | 13 | 86,7 / 87,2% da velocidade, 1200 MHz, falha de som em todos os segundos | **100,4%, 1104 MHz, sem falha** |
| GA36 | 39 | 98,9 / 99,3%, 1200 MHz | **100,3%**, 1200 MHz |
| GA36 | 54 | 100,4 / 100,3%, 1104 MHz | 100,4%, **1008 MHz** |
| R36S | 14 | 98,6 / 100,0%, 1296 MHz | 100,3%, 1218 MHz (medição incompleta) |
| R36S | 40 | 100,2%, 1187 MHz | 100,1%, **1016 MHz** |
| R36S | 55 | 100,3%, 1095 / 1117 MHz | 100,3%, **999 MHz** |

Só o core, clock fixo no máximo, tempo por quadro:

| Console | Jogo | Antes | Patches e PGO | Tempo a menos |
|---|---|---|---|---|
| GA36 | Super FX 1 | 12,63 ms (27,8% dos quadros atrasados) | **8,45 ms (0,1%)** | 33% |
| GA36 | Super FX 3 | 8,88 ms | **7,65 ms** | 14% |
| GA36 | comum | 7,40 ms | **6,81 ms** | 8% |
| R36S | Super FX 1 | 10,62 ms (12,5%) | **6,84 ms (0)** | 36% |
| R36S | Super FX 2 | 10,22 ms (10,3%) | **7,69 ms (0,2%)** | 25% |
| R36S | Super FX 3 | 7,71 ms | **6,28 ms** | 18% |
| R36S | comum | 6,63 ms | **5,91 ms** | 11% |

O chip era 48% do tempo no GA36 e 44% no R36S.

| Patch | O que faz |
|---|---|
| 0003 | limpa um ponteiro do HDMA que deixava um byte variável no save state |
| 0004 | corrige o registro de destino do `RPIX`, como no Snes9x atual |
| 0005 | interpretador novo do Super FX, com saltos diretos entre as instruções |
| 0006 | desenha os tiles em grupos de quatro pontos |
| 0007 | monta as linhas da tela de quatro em quatro pontos |
| 0008 | não calcula vozes mudas |

- **O jogo é o mesmo:** imagem, som e estado iguais em 15 jogos por 6000 quadros; os dois interpretadores comparados em 2,57 bilhões de instruções. Estados salvos antes abrem.
- **Recusados:** contas de cor em NEON e grupos de tiles com `memcpy`, mais lentos. O `memcpy` protegido do Alpine traz verificações a cada chamada, então o NEON não teve uma medição justa.
- **Dynarec do chip: avaliado e não feito.** Tiraria no máximo 15 a 18% do quadro, e os jogos já cabem no tempo.
- **O perfil PGO** foi treinado no PC, na QEMU, a partir de estados salvos: os contadores não dependem da máquina.

**Decisão em aberto, do usuário (D8):** este core roda o chip Super FX mais rápido que o original, desde antes desta change. Num protótipo no PC que conta os ciclos do chip, um jogo cai de cerca de 20 imagens novas por segundo para 11 (o aparelho real fazia de 9 a 12, segundo uma fonte publicada) e outro de 20 para 7. Limitar o chip seria o mais fiel e deixaria esses jogos menos fluidos. Pede o estado interno do chip no save state e mais referências do aparelho real.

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
