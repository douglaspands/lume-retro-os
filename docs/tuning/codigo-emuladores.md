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

## PSP: `ppsspp-standalone`, patches 0004 a 0008 (tarefa 2.1)

2026-12-28. Mesmo save state, clock fixo (R36S 1200/400 MHz, GA36 1200/408 MHz). A é o PPSSPP da imagem anterior; B tem os cinco patches. A porcentagem é da velocidade do PSP real.

| Console | Jogo | A | B | A de novo |
|---|---|---|---|---|
| R36S | 1 | 5,8 quadros/s (19%) | **15,4 (cerca de 51%)** | 5,8 |
| R36S | 2 | o programa fechou, sem valor | **10,9 (cerca de 19%)** | 3,7 (7%) |
| GA36 | 1 | 5,3 (17,6%) | **7,6 (25,7%)** | 5,2 |

Esses dois jogos continuam abaixo da velocidade do PSP: o ganho é grande, mas não basta para a velocidade cheia.

**Onde o tempo era gasto:**

- **R36S, jogo 1:** na GPU. O PanVK transforma cada desenho com índices em um indireto, com mais três trabalhos em série, e são cerca de 1500 desenhos por quadro. Depois dos patches a GPU ainda é o limite.
- **R36S, jogo 2:** o mesmo, e depois a thread de desenho, com 97% de um núcleo, quase tudo no kernel. Com o 0008 ela cai para 44%.
- **GA36, jogo 1:** na CPU, na thread do OpenGL, e não na GPU como se pensava. O driver procura índices em memória sem cache e percorre uma lista que cresce a cada desenho.

| Patch | O que faz | Medido (quadros/s, A / B / A) |
|---|---|---|
| 0004 | desenha sem índices no PanVK | R36S 1: 5,8 / 13,3 / 5,8; R36S 2: 3,8 / 7,8 / 3,8 |
| 0005 | índices na memória do programa, no OpenGL ES 2 | GA36 1: 5,2 / 6,0 / 5,2 |
| 0006 | trabalhos mais curtos para o lima | GA36 1: 6,0 / 7,6 / 6,1 |
| 0007 | matrizes em push constants (P-147, caminho a) | R36S 1: 13,3 / 15,3 / 13,3; R36S 2: sem ganho |
| 0008 | um command buffer por passada no PanVK | R36S 2: 8,1 / 10,5 e 10,6 / 8,0; R36S 1: sem ganho |

- **A imagem é a mesma:** um quadro gravado de cada jogo, repetido com o programa de antes e o novo, sem nenhum ponto diferente (R36S 1 e 2, GA36 1).
- **Recusados, sem ganho:** grupos de 768 vértices, área de índices menor, só pular as ligações repetidas, e `memcpy` em NEON.
- **Nada mudou nas opções**, na resolução, no pulo de quadros nem no clock emulado.
- **Para vigiar:** o PPSSPP de antes fechou sozinho duas vezes no R36S durante as medições, com a causa desconhecida. O novo não fechou em nenhuma, mas foram poucas.
- **Limites da prova:** dois jogos, uma cena cada. O jogo 2 não foi medido no GA36.
- **O que resta** está no Mesa: o vértice de um quadro não roda junto com os pontos do quadro anterior.

## PSP: `ppsspp-standalone`, patches 0016 a 0018 (tarefas 2.6 e 2.10)

2026-12-29. A é o PPSSPP da imagem anterior. Cada rodada parte de 58 °C ou menos, com todos os quadros desenhados, na ordem A, B, B, A.

| Patch | O que faz | Medido no GA36 |
|---|---|---|
| 0016 | perfil de uso (PGO), treinado no GA36 e só no armv7 | emulação por quadro: jogo 1, 28,4 para 27,1 ms (-4,6%); jogo 2, fora do treino, 26,4 para 25,9 ms (-1,7%) |
| 0017 | o decodificador de vértices reusa a matriz dos ossos quando os pesos se repetem (só no armv7) | por vértice, sem jogo: -16%, -38% e -53% com 2, 4 e 8 pesos; pior caso inventado, +5 a +8%. Jogo 1: mais -2,7%; jogo 2: igual |
| 0018 | os objetos da GPU são criados na thread do emulador | sem ganho de velocidade: corrige a provável causa do fechamento ao abrir |

**Duas cenas pesadas do jogo 1, com os três patches, 18 s por rodada:**

| Cena | Segundos abaixo de 28 quadros/s | Pior segundo | Emulação por quadro |
|---|---|---|---|
| 3 | A 4 e 4; B 3 e 3 | A 25,9 e 25,4; B 25,1 e 26,2 | 28,2 para 25,4 ms (-10%) |
| 4 | A 4 e 4; B 2 e 2 | A 24,3 e 24,2; B 26,6 e 27,3 | 30,5 para 27,7 ms (-9%) |

- **A velocidade oscila menos, mas ainda oscila.** Numa cena mais leve não houve diferença clara nos segundos lentos. Numa cena de 45 s, só com o PGO, eles também não diminuíram.
- **Limite da medida:** em 7 das 8 rodadas das cenas pesadas o clock caiu de 1344 para 1200 MHz, com 74 ou 75 °C, nos dois lados. Os pares concordam, mas os números não são exatos.
- **Calor:** com cerca de 40 s de cena pesada o clock já cai, mas isso explica pouco da oscilação (medida longa, abaixo).
- **A imagem e o som são os mesmos** em seis cenas, em ARMv7 emulado no PC.
- **Fora da imagem:** a ligação direta dos blocos recompilados (0015) saiu. O ganho dela não foi medido.

**Medida longa, cena 4, 4,5 minutos seguidos, uma rodada em cada clock, pacote com os três patches:**

| Teto do clock | Quadros/s | Segundos abaixo de 28 | Emulação por quadro | Clock médio no minuto 1 e no 5 | Máximo |
|---|---|---|---|---|---|
| 1344 MHz (o da imagem) | 29,16 | 56 de 266 | 29,1 ms | 1344 e 1264 MHz | 77 °C |
| 1200 MHz | 29,09 | 65 de 266 | 30,2 ms | 1200 e 1200 MHz | 71 °C |

- **A oscilação não vem do calor.** Com o clock parado e o console mais frio ela é quase a mesma, e não cresce com os minutos.
- **Ela vem de momentos da partida.** Nas duas rodadas os segundos lentos caem quase nos mesmos pontos, em geral de 3 a 6 s seguidos. Neles a emulação passa de 27 ou 28 para 38 ms por quadro e a thread dela usa 97% de um núcleo; a parte gráfica passa de 16 para 26 ms. Fora deles o jogo fica em 30 quadros/s.

**O fechamento ao abrir (0018).** Enquanto o jogo carregava, uma thread desenhava a tela de carga e outra criava os objetos da GPU com o mesmo contexto, sem trava.

- **No PC**, OpenGL ES, com o ThreadSanitizer: 13 de 24 aberturas morreram sem o patch (10 por `SIGSEGV`, 7 antes de o jogo carregar) e nenhuma de 24 com ele.
- **Nos consoles**, com o patch, nenhuma falha: GA36, 9 aberturas, 3 delas saindo durante a carga; R36S, 40, com 16.
- **Tempo até a primeira imagem:** igual nos dois consoles, cerca de 3 s.
- **Velocidade no R36S:** igual no jogo 1 (A 29,96 e 30,03 quadros/s; B 29,89 e 29,90; nenhum segundo abaixo de 28; até 68 °C). No mundo aberto as rodadas de 40 s passaram de 75 °C, também com a imagem anterior, e não contam; o clock não caiu.
- **O que não está provado:** nos consoles a queda é rara (uma na madrugada, e nenhuma em 74 aberturas seguidas sem o patch), e nenhuma teve o endereço registrado. Com uma queda a cada 35 a 40 aberturas, 40 boas seguidas aconteceriam cerca de uma vez em três mesmo sem conserto: elas mostram que abrir e fechar não piorou, e a prova forte é a do PC. No Vulkan, o erro foi visto lendo o código, não com o detector.

**Treinar o perfil de novo não ajudou (2026-12-29, GA36).** O perfil do pacote é de antes dos patches 0017 a 0020. Um novo foi gravado com os 20 patches. A é o r15 instalado; B é o mesmo código com o perfil novo. Ordem A, B, B, A, 1200 MHz em todas, até 68 °C.

| Cena | Emulação por quadro, A | Emulação por quadro, B | Segundos abaixo de 28 |
|---|---|---|---|
| jogo 1, cena 4 (47 s) | 29,52 e 29,54 ms | 29,72 e 29,52 ms | A 9 e 5; B 7 e 7 |
| jogo 1, cena 1 (16 s) | 27,85 e 27,94 ms | 27,83 e 28,25 ms | 1 em todas |
| jogo 2, fora do treino (20 s) | 28,36 e 28,23 ms | 28,18 e 28,26 ms | nenhum |

- **É empate, então o perfil novo ficou fora.** O som falhou uma vez em B, no meio da cena 4, e nenhuma em A. As capturas não foram comparadas.
- **Limite da medida:** o treino usou só o jogo 1; o jogo 2 é o único de fora.
- **Quando treinar de novo:** não a cada patch pequeno. O `lume profile-check` mostra quantas funções perderam o perfil.
- **Cuidado ao gravar um perfil:** a receita já passa `-fprofile-use`. No binário de treino essa opção tem de sair; com as duas juntas, o núcleo grava os contadores na pasta do build, que não existe no console, e eles se perdem com um aviso só no log. O perfil medido aqui veio de um binário com as duas, com a gravação redirecionada por `GCOV_PREFIX`. No build com ele nenhuma função perdeu o perfil.
- **O ccache não atrapalha:** ele não guarda nada compilado com `-fprofile-use` (testado com dois perfis do mesmo arquivo).

## PSP: `ppsspp-standalone`, patch 0019 (tarefa 2.10)

2026-12-29, R36S. É o 0017 para o decodificador de 64 bits. A é o pacote com o 0018; B é o mesmo mais o 0019. Rodadas de cerca de 18 s, ordem A, B, B, A, sem passar de 75 °C, clock fixo em 1296 MHz.

| Jogo | Emulação por quadro, A | Emulação por quadro, B | Quadros/s |
|---|---|---|---|
| 1 (muitos personagens) | 24,64 e 24,62 ms | 24,01 e 24,15 ms (-2,2%) | 29,9 nos dois |
| mundo aberto | 27,20 e 27,03 ms | 26,77 e 26,72 ms (-1,4%) | 30,0 nos dois |
| 2 | 23,06 e 23,54 ms | 23,16 e 23,35 ms (igual) | 30,0 nos dois |

- **No jogo 1, o B também levava uma memória de resultados do seno.** Sozinha, ela não deu ganho (24,68 e 24,76 ms). Contra ela, o 0019 tirou 2,6%. Nos outros dois jogos o B é só o 0019.
- **Nenhum segundo abaixo de 28 quadros/s** nas 14 rodadas. O ganho aqui é folga e menos trabalho do processador, não mais quadros.
- **Por vértice, sem jogo:** cerca de -12%, -29% e -45% com 2, 4 e 8 pesos como os jogos usam; +12 a +17% no pior caso inventado. O clock variou entre as rodadas, então são valores aproximados.
- **A imagem e o som são os mesmos** em seis cenas, em aarch64 emulado no PC, e cada vértice é igual bit a bit. Em 3.456 casos inventados só muda o sinal de alguns zeros.

## PSP: `ppsspp-standalone`, patch 0020 (tarefa 2.11)

2026-12-29, GA36. Nos momentos lentos do futebol os vértices por quadro dobram, e de 30 a 50% deles são de desenhos inteiros fora da tela. O 0020 descarta esses desenhos antes de mandá-los à GPU. A é o pacote r13; B é o mesmo mais o 0020. Os quadros/s são as trocas de imagem na tela, contadas pelo kernel, e não o contador do PPSSPP; o pulo de quadros fica desligado na medida.

| Cena | Clock | Quadros/s, A | Quadros/s, B | Segundos abaixo de 28, A | B | Emulação por quadro, A | B |
|---|---|---|---|---|---|---|---|
| futebol, cena 4 (A, B, B, A) | 1344 MHz | 29,42 e 29,33 | 29,88 e 29,85 | 10 e 10 de 51 | 3 e 3 | 28,31 e 28,97 ms | 27,46 e 27,52 ms |
| futebol, cena 4 (A, B e mais duas B) | 1200 MHz | 29,24 | 29,64, 29,46 e 29,74 | 12 de 51 | 7, 11 e 4 | 30,07 ms | 29,43, 29,43 e 29,31 ms |
| mundo aberto, pior caso do teste (A, B, B, A) | 1200 MHz | 7,79 e 7,83 | 8,07 e 8,07 | todos | todos | 46,34 e 45,32 ms | 45,95 e 45,89 ms |
| jogo leve (A, B, B, A) | 1344 MHz | 30,01 e 29,96 | 29,94 e 29,93 | 0 e 0 de 26 | 0 e 0 | 26,26 e 26,16 ms | 26,35 e 26,35 ms |

- **O pior segundo do futebol** sobe de 24,3 para 26,4 a 26,8 a 1344 MHz, e de 24,1 para 25,2 a 26,2 a 1200 MHz, onde só há uma rodada A e o ganho em segundos lentos é incerto. A última rodada A a 1344 MHz esquentou (75 °C) e perdeu clock; a primeira, limpa, mostra a mesma diferença.
- **O pior caso** tem cerca de 1.455 lotes pequenos por quadro e só 4% dos vértices fora da tela. Mesmo assim ficou 3% mais rápido. O jogo continua lento no GA36 por outros motivos.
- **Overclock, só com o 0020** (1200, 1344, 1344, 1200 MHz): 11, 4, 8 e 4 segundos lentos, sem falha de som. Não há diferença clara. A 1344 MHz o console chega a 75 °C em um minuto e o clock começa a cair; a 1200 MHz fica em 68 a 69 °C.
- **O que limita o mundo aberto no GA36:** por imagem, cerca de 98 ms da thread gráfica (driver 53%, kernel 21%, biblioteca C 19%), 68 ms de pixels na GPU e 46 ms de emulação. Com o pulo de quadros de fábrica a cena roda a 87% da velocidade e mostra 8 imagens por segundo. A resolução já é a mínima.
- **O 0006 fica como está.** Ele divide a passada a cada 256 desenhos porque o lima procurava os buffers em lista, o que o driver r104 melhorou. Contados no PC, nas passadas com mais de 8 desenhos: três cenas do futebol têm metade das passadas até 86, 128 e 141 desenhos, com até 1% acima de 256; o jogo leve tem 72; o mundo aberto pesado, 1.099. Só vale reabrir o A,B,B,A sem o 0006 com um jogo acima de 256 desenhos por passada no cartão do GA36.
- **Juntar desenhos seguidos de mesmo estado: não vale.** Cerca de 45% da thread gráfica no GA36 é o driver refazendo estado, mas quase todo desenho muda alguma coisa de verdade. Contados no PC, comparando valor com valor, os pares sem mudança são 3% no mundo aberto pesado, menos de 5% na cena 4 do futebol, 5% no outro mundo aberto e 25% no jogo leve, que não precisa. O que mais se repete são uniformes com o mesmo valor (de 63% a 94% deles), e isso não foi medido em tempo.
- **O jogo leve** paga cerca de 0,14 ms por quadro, perto do ruído, sem segundo lento.
- **Som:** nenhuma falha nas rodadas com o 0020 a 1344 MHz e no pior caso.
- **R36S (1296 MHz, A é o r14):** futebol, oito rodadas: emulação por quadro A 24,90, 24,86, 25,46 e 25,47 ms, B 24,24, 24,27, 24,93 e 24,77 ms (cerca de -2,5%), segundos lentos A 1, 1, 0 e 0, B nenhum. Mundo aberto, andando, A, B, B, A: A 28,41 e 27,22 ms, B 26,53 e 26,65 ms, com janelas curtas e a primeira A fora do comum. O pior caso não foi medido no R36S.
- **Som no R36S:** em mais 12 rodadas do futebol (A, B, B, A três vezes, 16 s cada), contando do 4º segundo em diante, nenhuma falha em A nem em B. Na carga do save state houve uma de cada lado. A emulação ficou em 25,35 ms em A e 24,67 ms em B, na média (-2,7%); segundos lentos, 3 em A e nenhum em B.
- **A imagem é a mesma** em 1.478 de 1.478 capturas de 12 cenas, no PC. Desenhar só o que seria descartado dá a mesma imagem que não desenhar nada do que é testado (931 de 931). Em 1,16 milhão de desenhos inventados, em cada ARM, nenhum descarte errado.

## PSP no GA36: o que cada thread faz nos segundos lentos

2026-12-29. Futebol, cena 4, uma rodada de 104 s a 1200 MHz, até 69 °C, com o código do r15. O processador foi amostrado em janelas de 2 s: 7 lentas (abaixo de 27,5 quadros/s) e 27 boas (acima de 29). Para 30 quadros/s, cada thread tem 33,3 ms por quadro.

| Thread | Lento | Bom | Diferença |
|---|---|---|---|
| emulação | 36,4 ms | 27,6 ms | +8,8 |
| desenho (OpenGL e driver) | 20,1 ms | 12,8 ms | +7,3 |
| saída de som | 1,5 ms | 1,2 ms | +0,3 |
| som do jogo (SAS) | 0,4 ms | 0,3 ms | +0,1 |

**Só a emulação passa do limite.** Os quatro núcleos juntos ficam com cerca de 40% de uso no momento lento.

| Dentro da emulação | Lento | Bom | Diferença |
|---|---|---|---|
| código do jogo, recompilado | 13,4 ms | 11,9 ms | +1,5 |
| comandos de desenho, shaders e estado | 6,4 ms | 4,4 ms | +1,9 |
| **vértices** | **5,1 ms** | **2,4 ms** | **+2,7** |
| índices e teste de fora da tela | 2,1 ms | 1,3 ms | +0,8 |
| texturas (procura, hash, paleta) | 1,6 ms | 1,0 ms | +0,6 |
| biblioteca C | 1,7 ms | 1,3 ms | +0,4 |
| decodificador de áudio do jogo | 1,1 ms | 0,9 ms | +0,2 |
| conta vetorial em C++, kernel e o resto | 5,2 ms | 4,5 ms | +0,7 |

A queda vem de mais coisa na tela: o desenho responde por cerca de 6 dos 8,8 ms a mais. O jogo em si quase não muda.

**O que já está fora da thread de emulação:** o OpenGL com o driver (`MultiThreading`) e o som do jogo (`SeparateSASThread`), os dois ligados. As outras tarefas em paralelo do PPSSPP só servem para ampliar ou trocar texturas e para save state. A versão 1.20.4 não tem opção de separar a CPU do PSP do processador de listas.

| Ideia | Teto no segundo lento | Risco |
|---|---|---|
| 1. Vértices num ajudante, com espera no fim da lista de desenho | 5,1 ms; o real é menor, pelo custo de passar cada lote | médio |
| 2. Decodificador de áudio (ATRAC) num ajudante | 1,1 ms | médio |
| 3. Lista de desenho inteira em outra thread | cerca de 15 ms | alto |

- **1, vértices.** O PPSSPP executa a lista inteira antes de devolver o controle ao jogo, então basta esperar uma vez, no fim dela. Três obstáculos: o jogo troca os ossos no meio da lista, e cada lote precisa de uma cópia; o decodificador escreve em variáveis globais; e ele diz se as cores são opacas, o que escolhe o shader do próprio lote, que então teria de esperar. O 0020 lê os vértices prontos dos personagens: o teste iria junto para o ajudante.
- **2, áudio.** O PSP já dá 2,3 ms do tempo dele para essa conta, e a espera cabe ali. Não é a causa da queda: o ganho vale o tempo todo, mas é pequeno.
- **3, lista inteira.** O tempo da lista entra na conta do relógio do PSP, e o jogo pode ler a imagem ou mudar a memória logo depois. Um erro aparece como travamento raro.
- **Limites:** uma rodada, um jogo. As amostras têm um pequeno custo próprio.

**Vértices num ajudante: contagem no PC, sem mudar o emulador (2026-12-29).** Os 20% de quadros com mais vértices de cada cena. O tempo do PC foi escalado para o do GA36 pela cena 4 (5,1 ms de vértices e 10,6 ms no resto da lista).

| Cena | Vértices que podem ir sem espera | Pedaços por quadro | Vértices por pedaço (10%, metade, 90%) |
|---|---|---|---|
| futebol, cena 4 | 89% | 310 | 16, 47, 227 |
| futebol, cena 1 | 84% | 177 | 16, 47, 227 |
| jogo leve | 98% | 127 | 4, 30, 144 |
| mundo aberto | 59% | 141 | 7, 52, 446 |

- **O que precisa do vértice na hora:** quase só o lote em que "todas as cores são opacas" muda o teste de alfa (11% na cena 4, 40% no mundo aberto). Leitura de volta dentro de uma lista: nenhuma.
- **Depois do último pedaço** sobra pouco trabalho na lista: metade das listas tem até 32 µs na cena 4. A espera final não some: 1,3 ms por quadro.

| Ganho simulado, cena 4 (meta: 3,1 ms) | Acordar custa 5 µs | 10 µs |
|---|---|---|
| ajudante dorme entre os pedaços | 2,8 ms | 2,4 ms |
| ajudante fica acordado durante a lista | 3,3 ms | 3,3 ms |

- Nas outras cenas, acordado: 1,6 ms no futebol cena 1, 0,9 ms no jogo leve e 1,1 ms no mundo aberto.
- **O que a simulação não conta:** cache fria no outro núcleo e disputa de memória com a thread do driver. O ganho real tende a ser menor.
- **Fila de núcleo:** não é a causa da queda. Nos segundos lentos a thread de emulação roda 98 a 99% do tempo.

**Comandos de desenho por função (GA36, cena 4, mesmas amostras do mapa acima).** O grupo de 6,4 ms, em ms por quadro:

| Função | Segundo lento | Segundo bom |
|---|---|---|
| leitura da lista (`FastRunLoop`) | 1,16 | 0,85 |
| `Execute_Prim` | 0,95 | 0,65 |
| `SubmitPrim` | 0,77 | 0,57 |
| `DrawEngineGLES::Flush` | 0,59 | 0,38 |
| `UpdateUniforms` | 0,46 | 0,33 |
| matriz de ossos (`Execute_BoneMtxNum`) | 0,31 | 0,12 |
| `Execute_Call` | 0,31 | 0,24 |
| `ApplyFragmentShader` | 0,25 | 0,16 |
| as outras 82 funções | 1,57 | 1,13 |

- Quase metade é custo por comando e por desenho, espalhado. A leitura de `Execute_Prim` e `SubmitPrim` não mostrou desperdício evidente. **Sem proposta.**

**Cópias de memória da thread de emulação (PC, média por quadro, 2026-12-29).**

| Cena | Total | Vértices com ossos | Índices |
|---|---|---|---|
| futebol, cena 4 | 517 KiB | 391 KiB (76%) | 103 KiB (20%) |
| futebol, cena 1 | 246 KiB | 168 KiB (68%) | 50 KiB (20%) |
| jogo leve | 155 KiB | 129 KiB (83%) | 11 KiB (7%) |
| mundo aberto | 161 KiB | 81 KiB (50%) | 37 KiB (23%) |

- São bytes, não tempo: o custo no A7 depende da cache.

**Decodificar direto no buffer de envio, sem a cópia: empate no GA36, fora (2026-12-30).** O patch (0021, no commit 3f5d2e92, só OpenGL ES) deu imagem e som iguais no PC em 1.216 imagens de 7 cenas. No GA36, A = r15, B = r15 mais o patch, 1200 MHz, até 69 °C, em ordem A, B, B, A:

| Medida | A | B | B | A |
|---|---|---|---|---|
| cena 4, ms por quadro da emulação | 29,77 | 29,49 | 29,76 | 29,54 |
| cena 4, os mesmos 9 momentos lentos | 35,93 | 35,56 | 35,72 | 35,29 |
| cena 4, segundos abaixo de 28 quadros/s, de 46 | 8 | 5 | 5 | 5 |
| jogo leve, ms por quadro | 28,14 | 28,19 | 28,04 | 28,10 |

- O critério era 0,5 ms a menos no segundo lento nas duas rodadas. A média dos 9 momentos é 35,61 em A e 35,64 em B.
- **Lição:** bytes copiados não são tempo ganho. O buffer antigo é reusado e deve ficar na cache; o de envio é memória nova a cada lote. Hipótese, não medida: a espera pela memória saiu da cópia e foi para a gravação do decodificador.
- **As quedas do futebol não são espera de cartão:** em cada rodada o jogo leu 5,2 MiB do disco ao todo, contando a abertura, e a emulação ficou ocupada quase o tempo todo.
- **O cartão tinha páginas fracas nesse dia:** cada disco foi lido duas vezes em blocos de 4 MiB com `iflag=direct`. No futebol, 3 blocos de 392 saíram errados contra a cópia do PC, que passa no `chdman verify`. No leve, 18 blocos de 327 mudaram de conteúdo entre as duas leituras; aqui a cópia do PC não serve de referência, porque também falha no `chdman verify`, e um erro igual nas duas leituras e na cópia não apareceria. As páginas lidas por cada rodada foram gravadas (`mm_filemap_add_to_page_cache`, com o cache esvaziado antes): nenhuma estava num desses blocos, e A e B leram os mesmos dados, então a comparação vale.

## PSP: `ppsspp-standalone`, patch 0022 (tarefa 2.13)

2026-12-30. O pulo automático de quadros de fábrica (`FrameSkip = 2`, `AutoFrameSkip = True`) descartava a próxima imagem com **qualquer** atraso, mesmo de microssegundos. Um jogo no limite do console, que mantém a velocidade desenhando tudo, perdia imagens à toa. As medidas anteriores desta página usam `FrameSkip = 0`, por isso não mostravam o problema.

**O caso relatado:** no R36S, o mundo aberto cai quando o personagem começa a andar. Com os ajustes de fábrica, de 30 para 18 a 20 imagens por segundo; com o pulo desligado, o pior segundo foi 27. Na queda não houve leitura do cartão, a GPU ficou menos ocupada e o disco estava íntegro.

**A mudança:** só pula quando o atraso passa de meio quadro do jogo (`autoFrameSkipSlack`). O atraso é contado contra o horário previsto, não contra o último quadro, então não se acumula, e um jogo sempre atrasado continua pulando. Simulação com a própria `DoFrameTiming` e um relógio falso: a velocidade do jogo muda no máximo 0,1 ponto.

**Medida:** um só build, a folga muda entre as rodadas, ordem intercalada, ajustes de fábrica, som de 512.

| Cena | Folga 0 (antes) | Folga 0,5 |
|---|---|---|
| R36S, mundo aberto, cena antiga (*), 3 rodadas de 28 s cada, imagens/s | 26,77 / 26,77 / 26,77 | 29,52 / 29,71 / 29,45 |
| pior segundo | 20,2 / 20,2 / 18,2 | 22,9 / 27,0 / 21,6 |
| R36S, futebol, 2 rodadas, imagens/s | 29,59 / 29,73 | 29,99 / 29,99 |
| R36S, jogo leve, 2 rodadas, imagens/s | 29,54 / 29,72 | 29,71 / 29,75 (empate) |
| GA36, futebol, cena 4, 4 rodadas, imagens/s | 28,56 / 28,63 / 28,92 / 28,63 | 29,46 / 29,72 / 29,69 / 29,67 |
| pior segundo | 20,5 a 21,6 | 25,6 a 26,7 |
| GA36, jogo leve, imagens/s | 28,75 / 29,14 | 29,94 (uma rodada) |

- (*) Corrigido em 2027-01-02: aqui se lia "andando". É a cena antiga, com o personagem quase todo o tempo parado numa parede; andando de verdade são cerca de 25 imagens/s, ver o fim desta página. O 0022 ainda não foi medido na cena nova.
- **Velocidade do jogo:** 100,0% em todas as rodadas da tabela. **Som:** nenhuma falha em nenhuma delas.
- **Custo:** desenha mais, então usa mais CPU (R36S: de 83% para 89% de um núcleo). No fim da rodada, 74,6 a 75,0 °C contra 72,1 a 74,2, com o mesmo começo de 55 °C.
- **Folga de 0,25:** fica entre as duas (GA36, futebol: 29,31 a 29,52). **Folga de 1:** igual a 0,5 no GA36, com atraso maior (até 74 ms).
- **O critério mudou no meio, e por quê:** o primeiro pedia pior segundo de 25 ou mais no mundo aberto. A folga não o cumpriu em 2 de 4 rodadas (24,5 e 21,5), e 11 das 12 rodadas daquela vez pararam em 75 °C antes do fim. O limite de 25 vinha da simulação, e aquele trecho pesa de verdade. O critério seguinte foi fixado antes das 6 rodadas inteiras da tabela: pior segundo sempre acima do melhor de antes, média 29,5 ou ganho de 1 ou mais, som não pior, velocidade 99,5%, até 3 °C a mais. Passou em todos.

**Jogo que fica para trás o tempo todo (clock baixado de propósito):**

| Caso | Folga 0 | Folga 0,5 |
|---|---|---|
| R36S, mundo aberto a 816 MHz, imagens/s | 14,79 / 14,78 | 19,58 / 19,65 |
| falhas de som, 25 s por rodada | 0 / 0 | 0 / 0 |
| GA36, futebol a 816 MHz, imagens/s | 20,27 / 18,02 | 24,15 / 23,80 |
| falhas de som, 20 s por rodada | 0 / 0 | **1 / 1** |
| GA36, futebol a 504 MHz, velocidade, uma rodada curta | 86,4% | 88,1% |

- A falha de som do GA36 a 816 MHz não se repetiu no R36S nem no clock normal, mas apareceu nas duas rodadas. Se um jogo mais pesado estalar no GA36, começar por aqui.
- **Limite da prova:** não havia um jogo que ficasse atrasado o tempo todo no clock normal; os dois usados são os mais pesados disponíveis.

## PSP: cópias da tela e profundidade no fim da passada (estudo de 2026-12-31, sem patch)

Contagem no PC, caminho OpenGL ES 2, com o que o lima oferece (sem leitura do ponto já desenhado, sem cópia direta entre
telas). Seis cenas gravadas, 9.899 quadros: futebol (4 cenas), mundo aberto e jogo leve. Nada foi medido em console.

**Cópias da tela para mistura no shader: zero em todas as cenas**, e zero pontos copiados. Também não houve cópia por o jogo
usar a própria tela como textura. Por isso, ler o ponto já desenhado no lima saiu da lista (coordenadora, 2026-12-31).
**Limite: são só três jogos**; outro jogo que use essa mistura faria cópias, e a contagem teria de ser refeita com ele.

**Descartar a profundidade no fim da passada: não dá para saber na hora.**

| Cena | Passadas por quadro que gravam profundidade | Sem leitor depois | Dá para saber na hora |
|---|---|---|---|
| futebol, 4 cenas | 1 | 1 | 0 |
| mundo aberto | 2 | 1 (a segunda) | 0 |
| jogo leve | 1 (outra passada a lê no mesmo quadro) | 1, depois dessa leitura | 0 |

- A prova de que ninguém lê é o jogo limpar a profundidade antes de usá-la, e isso só acontece **no quadro seguinte**,
  quando a passada já foi para a GPU.
- Quem pode ler depois: o teste de profundidade do próximo desenho na mesma tela, a profundidade usada como textura, a cópia
  para outra tela com o mesmo endereço de profundidade (só no Vulkan; no lima não há como copiar) e a leitura pelo processador.
- O stencil mora na mesma memória e guarda o alfa do PSP: descartar só a profundidade pode não poupar a gravação.
- Adivinhar pelo quadro anterior erra: em cada cena do futebol houve quadros em que a profundidade foi lida no quadro seguinte.
- O teto é pequeno: 480 × 272 × 4 bytes são 510 KB por passada, cerca de 16 MB/s a 30 quadros/s.
- O Vulkan do PPSSPP já tem o comando de descarte e só o usa em telas auxiliares. No OpenGL ES ele é vazio.

**Achado no caminho:** a limpeza de profundidade do mundo aberto não vira limpeza de verdade. O jogo pede um recorte de
513 × 321 e desenha 512 × 320, a tela inteira; `IsReallyAClear` compara com o recorte e recusa por 1 ponto. A GPU então carrega
a profundidade antiga e desenha a limpeza como geometria, uma vez por quadro.

## PSP: `ppsspp-standalone`, patch 0023 (tarefa 2.14)

**Recusado.** Corrigia o achado acima, só no OpenGL ES (GA36), para todos os jogos. O recorte que passa do alvo conta até o tamanho do alvo, e
o desenho vira limpeza de verdade se cobrir o alvo inteiro. Continuam desenhados: recorte que não começa em 0,0, retângulo
curto, stencil com máscara, alvo deslocado e profundidade que não seja 0 nem 1.

- **Prova no PC:** cor, profundidade e stencil do alvo, no fim de cada passada, iguais com e sem o patch: 19.385 passadas,
  as 6 cenas sem mudança e 12 variações forçadas da limpeza em 3 delas (recorte parcial, só alfa e stencil, só profundidade,
  só cor, retângulo curto, máscara; alvos de 480 × 272, 512 × 320 e 127 × 127). Um erro de 1 no stencil, posto de propósito, foi visto.
- **O que a prova achou:** com profundidade 0,5, a limpeza e o desenho arredondavam diferente. Por isso a regra só aceita 0 e 1.
- **Efeito contado:** no mundo aberto, 569 de 569 limpezas passaram a ser de verdade. Futebol e jogo leve já eram assim: nada muda.

**Medido no GA36 e recusado (2026-12-31).** O mundo aberto não está no cartão do GA36. O teste forçou no futebol (cena 4) um
recorte que passa do alvo; ali o jogo limpa também a cor, então o resultado é só um teto. 1200 MHz, até 64 °C, 28 s por rodada:

| Medida | A forçado | B forçado | B forçado | A forçado | A sem forçar | B sem forçar |
|---|---|---|---|---|---|---|
| imagens/s | 29,46 | 29,52 | 29,49 | 29,39 | 29,63 | 29,68 |
| pior segundo | 24,6 | 25,6 | 24,8 | 24,6 | 24,4 | 25,6 |
| GPU por imagem | 10,88 ms | 9,67 ms | 9,70 ms | 10,96 ms | 10,21 ms | 9,48 ms |
| falhas de som | 1 | 0 | 0 | 0 | 0 | 1 |

- **Sem ganho nas imagens.** A GPU gasta cerca de 1,2 ms a menos, mas já fica livre cerca de 70% do tempo. Sem forçar, onde a
  regra não muda nada, duas rodadas já diferem em 0,7 ms.
- **Não medido:** o mundo aberto no GA36 e o Vulkan (R36S), onde o PPSSPP também recusa limpar alfa sem cor.
- O patch saiu do branch e o pacote voltou ao pkgrel 16; ele está no commit c732e7a1.

## PSP no GA36: o que ainda sobra no processador (2026-12-31)

Base: o perfil de 2026-12-29 (seção "o que cada thread faz nos segundos lentos"), que é de antes do 0022. No segundo lento a
thread de emulação gasta 36,4 ms por quadro, para um limite de 33,3; a de desenho, 20,1 ms, cabe. Faltam cerca de 3 ms (9%).

| Onde a emulação gasta | ms | O que ainda dá para fazer | Teto |
|---|---|---|---|
| código do jogo, recompilado | 13,4 | ver abaixo | desconhecido |
| comandos de desenho e estado | 6,4 | espalhado em 90 funções; lista em outra thread foi recusada (risco alto) | — |
| vértices | 5,1 | 0017 e 0020 já entraram; ajudante recusado; sem cópia (0021), empate | — |
| índices, teste fora da tela e texturas | 3,7 | nada evidente | — |
| áudio ATRAC | 1,1 | outra thread | 2,9%; o real é menor |
| conta vetorial em C++ | 1,0 | seno, 0,63 ms: a memória de resultados não deu ganho no R36S | 1,7% |
| biblioteca C, kernel e resto | 5,9 | espalhado | — |
| ligação de blocos sem busca (0015) | dentro do código novo | saiu por dúvida numa queda, sem ganho medido | 1 a 2%, estimado, só ao entrar código novo |

**Conta vetorial em NEON: descartada.** Contagem no PC, com o interpretador, de tudo o que o jogo executa em 60 quadros:

| Cena | Instruções do PSP por quadro | Vetoriais | Só ler e gravar vetor |
|---|---|---|---|
| futebol, cena 4 | 935 mil | 9,7% | 4,8% |
| futebol, cena 1 | 986 mil | 11,6% | 5,7% |
| outro mundo aberto | 1.075 mil | 5,0% | 2,6% |
| jogo leve | 1.800 mil | 16,3% | cerca de 7% |

No futebol, a conta de verdade (sem ler, gravar e mover) é cerca de 4% das instruções. Isto encerra a segunda ideia da D9.

**A pista que sobra: espera pela memória.** 13,4 ms a 1200 MHz para cerca de 935 mil instruções dão perto de 15 ciclos por
instrução do PSP, muito para código recompilado. É uma conta grosseira: o tempo é de um momento e a contagem é de outro. A
explicação provável é código e dados espalhados demais para as caches do Cortex-A7; não foi medida.

- **Hoje não dá para medir no GA36:** faltam os contadores do processador (ciclos, instruções, faltas nas caches e na TLB). O
  driver está no kernel, mas a árvore de dispositivos não declara a PMU do Cortex-A7, nem a nossa nem a `sun8i-a33` do kernel
  7.3.9 (conferido nos dois dtb do build). Declarar muda um arquivo de boot: só com a decisão do usuário (P-162).
- **No R36S a PMU está declarada** (Cortex-A35), mas a medida ali vale só para o recompilador de 64 bits, não para o GA36.
  Resultado na seção seguinte: lá é a cache, não a TLB.
- **Se for a TLB:** o remédio são páginas grandes, e o kernel do GA36 não as oferece sem `ARM_LPAE`, que está desligado. Trocar
  isso muda o kernel inteiro e pode impedir o console de ligar: só o usuário decide.
- **Se forem as caches:** não há hoje uma mudança pronta com ganho previsto.

**Conclusão:** nada pronto para fazer com ganho provável acima de 3%.

## PSP no R36S: o processador espera a memória, e é a cache, não a TLB (2026-12-31)

Contadores do Cortex-A35 com o PPSSPP da imagem, 1296 MHz, uma rodada de 20 s por cena, até 72,5 °C. Dois grupos de contadores
se alternaram, então cada número vem de cerca de 10 s. Faltas por mil instruções:

| Thread e parte | Ciclos por instrução | Código fora da L1 | Dados fora da L1 | Fora da L2 | TLB (código e dados) |
|---|---|---|---|---|---|
| futebol, emulação inteira | 3,70 | 16,0 | 9,4 | 10,0 | 1,0 |
| futebol, código recompilado (39% da thread) | 3,54 | 15,9 | 6,9 | 10,0 | 0,6 |
| mundo aberto, emulação inteira | 3,94 | 15,9 | 7,3 | 10,0 | 1,1 |
| mundo aberto, código recompilado (38%) | 3,55 | 11,5 | 3,4 | 9,2 | 0,5 |
| futebol, thread principal (`PPSSPPSDL`) | 16,5 | 86,4 | 23,9 | 54,6 | 3,8 |
| mundo aberto, thread principal (`PPSSPPSDL`) | 21,4 | 84,1 | 24,7 | 61,5 | 4,6 |

**Correção (achado da sessão gpu-driver):** a primeira versão desta tabela chamava a thread principal de "thread de desenho". No
Vulkan ela só recebe eventos (`SDL/SDLMain.cpp`), e quem desenha é a `VulkanRenderMan`, que ficou fora da contagem. O código do
SDL mostra que, no KMSDRM, a principal acorda a cada 1 ms para procurar botões. Numa segunda visita, escolhendo pelo nome e com o
tid da principal igual ao pid, a thread de desenho (`VulkanRenderMan`) deu, na mesma ordem de colunas:

| Thread | Ciclos por instrução | Código fora da L1 | Dados fora da L1 | Fora da L2 | TLB |
|---|---|---|---|---|---|
| futebol, desenho | 4,8 | 32,7 | 12,4 | 13,8 | 1,9 |
| mundo aberto, desenho | 4,1 | 26,1 | 11,4 | 9,6 | 1,1 |

A conclusão não muda: ela também espera a memória pela cache, não pela TLB.

**Custo de cada falta, medido no mesmo console:** ler da L2 custa 20 ciclos; ler da memória, 328 a 353 (257 a 277 ns); uma
falta de TLB, cerca de 55 com a tabela de páginas na cache. Os contadores acusaram perto de 1 falta por leitura onde devia haver uma.

- **L2:** 10 faltas × cerca de 310 ciclos dão até 3.100 dos 3.700 ciclos de cada mil instruções. É teto, porque parte dessas
  faltas não para o processador (gravações, leitura antecipada). Mesmo assim, é de longe a maior parcela.
- **TLB:** cerca de 1,5% do tempo da emulação e 1% do código recompilado. Só se toda busca de página fosse até a memória
  chegaria a 9% e 6%. O kernel já usa páginas grandes na memória comum do programa (51 e 80 MB); a memória do PSP, que é
  compartilhada, fica em páginas pequenas.
- **Código ou dados:** a L2 é comum aos dois e o contador não separa. Na L1, o código falta de 2 a 3 vezes mais no recompilado.

**O que dá para fazer:** nada pronto. Páginas grandes na memória do PSP teriam ganho provável de cerca de 1%, abaixo do critério.
O caminho de verdade seria código recompilado menor ou mais junto, obra grande e sem ganho medido. O clock da memória é definido
pelo bootloader de fábrica, e mexer ali pode impedir o console de ligar. A cache L2 é dividida pelos núcleos: pôr mais trabalho
em outra thread pode aumentar essa espera.

**Não vale para o GA36** (outro processador, ARMv7). Lá segue a P-162; este resultado só deixa a hipótese da cache mais provável
que a da TLB, e o kernel com `ARM_LPAE` menos promissor.

## PSP no R36S: esperar o botão em vez de procurá-lo (2026-12-31, RECUSADO)

Uma biblioteca de teste pré-carregada mudou só a espera da thread principal (tarefa 2.15). Ajustes de fábrica, 1296 MHz, 22 s medidos
por rodada, início perto de 55 °C. O atraso do botão vai da hora do kernel à entrega ao PPSSPP, em 120 eventos por rodada.

| Cena e espera | Rodadas | Thread principal | Acordares/s | Botão, média | Imagens/s | Pior segundo | Rodadas com falha de som |
|---|---|---|---|---|---|---|---|
| futebol, 1 ms (atual) | 2 | 8,5% | 820 | 0,77 ms | 30,0 | 28,6 e 29,4 | 0 |
| futebol, 2 ms | 1 | 6,1% | 433 | 1,31 ms | 29,9 | 29,4 | 0 |
| futebol, 4 ms | 1 | 3,6% | 237 | 2,45 ms | 30,0 | 29,4 | 0 |
| futebol, por evento | 3 | 1,1% | 10 | 0,47 ms | 29,9 | 28,6 a 28,8 | 0 |
| mundo aberto, 1 ms (atual) | 4 | 11,2% | 737 | 0,84 ms | 29,4 | 23,3 a 26,4 | 0 de 4 |
| mundo aberto, por evento | 4 | 1,3% | 14 | 0,64 ms | 29,5 | 24,0 a 27,0 | **2 de 4** |

A velocidade do jogo foi 100% em todas. O pior botão por evento foi 5,2 ms, uma vez; no modo atual, 3,9 ms.

**Segunda visita, só o mundo aberto, para achar a causa do som.** Regra fixada antes: a espera por evento só entra com zero falhas a mais
que a atual em 8 rodadas de cada. Um terceiro modo proíbe o sono profundo dos núcleos (`/dev/cpu_dma_latency`, 50 us). O plano era de
24 rodadas intercaladas; couberam 20, porque o console precisou esfriar mais de 1 min entre elas. Médias por rodada de cerca de 33 s:

| Modo | Rodadas | Com falha de som | Thread de som, 99% e pior atraso para rodar | Imagens/s | Núcleos em sono profundo |
|---|---|---|---|---|---|
| 1 ms (atual) | 7 | 0 (mais 1 na borda) | 2,9 e 6,8 ms | 29,2 | 16% |
| por evento | 7 | **3** | 3,0 e 6,5 ms | 29,3 | 29% |
| por evento, sono profundo proibido só até o segundo 21,5 | 6 | 1, no segundo 24 | 2,8 e 6,2 ms | 29,5 | 14%, do trecho sem a proibição |

- **Decisão: recusado.** Faltou 1 rodada de cada para as 8, mas a rodada que faltava não mudaria a conta de 3 a 0. A falha "na borda" da espera atual
  caiu no primeiro segundo da medição e a contagem definida antes não a incluía; contando-a, são 3 contra 1, e a regra também reprova.
- **Somando as duas visitas:** 5 de 11 rodadas por evento com falha, contra 0 de 11 (1, com a da borda) da atual.
- **O sono profundo continua suspeito.** O teste não respondeu, por erro do script: a proibição durava 43 s desde a abertura e a medição ia até
  cerca de 54 s. A única falha desse modo caiu depois do fim dela. As 3 falhas da espera por evento também foram do segundo 24 em diante,
  então o trecho protegido não prova nada a favor. Contra a suspeita, o atraso da thread de som é parecido nos três modos.
- **O clock não explica:** ficou em 1296 MHz em todas as leituras, uma por segundo.
- **A causa continua sem prova.** Das 5 falhas da segunda visita, 3 caíram no mesmo segundo de um dos três maiores atrasos ou intervalos da
  thread de som; em 2 não havia nenhum deles por perto.

**Achado que vale para qualquer espera:** a thread de som do SDL chega a esperar de 5 a 9 ms por um núcleo, também no modo atual. As threads
de tempo real do kernel, nas mesmas rodadas, esperaram no máximo 1,3 ms. O SDL pede prioridade para essa thread, mas ela não a recebe.
Conferido no console: som, emulação, desenho e principal estão todas em nice -5, sem tempo real. O som usa 3,3% de um núcleo.

## PSP no R36S: a thread de som em nice -8 (2026-12-31, RECUSADO)

Imagem 20261231-104055, espera atual, mundo aberto, 4 + 4 rodadas intercaladas. Critério fixado antes: a mediana do pior atraso por rodada
cai pelo menos à metade.

| Thread de som | Mediana do pior atraso | 99% | Imagens/s | Velocidade | Rodadas com falha de som |
|---|---|---|---|---|---|
| nice -5 (atual) | 7,0 ms | 2,8 ms | 29,0 | 100% | 1 de 4 |
| nice -8 | 5,9 ms | 2,6 ms | 28,9 | 100% | 0 de 4 |

Só 15% a menos: recusado, sem mudança no `lume-power`. A falha na rodada atual mostra que ela também acontece sem mudança nenhuma.

**Por que a prioridade não ajuda:** nos kernels de hoje o nice dá mais parte do processador, não resposta mais rápida. Quem acorda espera a
fatia de quem está rodando, a não ser que peça uma fatia mais curta (`sched_setattr` com `sched_runtime`; no código do 7.3.9, a regra
`PREEMPT_SHORT`). A política e o nice continuam os mesmos, sem tempo real. No PC, com duas threads ocupando um núcleo e uma que acorda a cada
10 ms, em duas séries: ajuste comum, 99% dos despertares em até 3,3 ms; as outras com 3 pontos a menos de prioridade, 3,5; fatia de 0,1 ms, de
0,27 a 0,35. Falta medir no R36S.

**Em aberto:** em 2 das 8 rodadas uma thread de tempo real do kernel esperou 14 e 15 ms, o que não apareceu nas 20 da manhã, na imagem anterior.
O nome dela não foi guardado; a repetição com todas as trocas de thread está preparada.

O ganho medido, 7 a 10 pontos de um núcleo, ficou abaixo dos 14% a 18% que os contadores davam à thread. O console estava no carregador:
o consumo não foi medido.

## PSP no R36S: a cena antiga do mundo aberto parava na parede (2027-01-02)

O usuário viu, durante um teste no R36S, que o personagem estava travado numa parede, e o virou para a direita com a mão. Ele tem razão. O mesmo
estado e o mesmo movimento, repetidos no PC com uma foto a cada 2 s, dão: chegada à parede uns 11 s depois de começar a andar e, dos 18 s em
diante, o personagem não sai do lugar. Duas fotos do console, de 2026-12-29, já o mostravam parado no canto.

As medidas desta página que usam o "mundo aberto andando" do R36S começam 22 s depois de abrir o jogo, e o personagem anda a partir dos 12 s.
Delas, só os 8 primeiros segundos, mais ou menos, têm movimento. As mais antigas começam logo depois da carga e misturam parado, andando e na parede.

**O que continua valendo:** A e B tiveram sempre a mesma cena, então a comparação vale **para aquela cena**. **O que não vale:** ler esses números
como os de andar de verdade, que é mais pesado. Quando o usuário virou o personagem, as imagens por segundo caíram de perto de 30 para 23 a 28.

| O que se apoia nessa cena | Fica? | Falta |
|---|---|---|
| 0022, 26,8 para 29,5 imagens/s, e o teste a 816 MHz | fica: o futebol mostra ganho nos dois consoles | medir andando |
| 0014 e 0011, 28,8 para 30,1 quadros/s | fica | medir andando |
| 0019 e 0020, parte do mundo aberto no R36S | fica: o futebol foi medido à parte | medir andando |
| contadores do processador no mundo aberto | valem para a cena quase parada | medir andando |
| espera do botão por evento e nice -8, recusados | as recusas ficam, são o lado seguro | nada mostra o que fariam andando |

**A cena nova:** do mesmo estado, em frente pelo corredor, à direita de 10,0 a 11,3 s depois de começar a andar, e em frente até o fim. Os tempos vêm
do relógio, não da contagem de passos. No PC o personagem anda sem parar até o fim, e sai numa rua aberta. As medidas contam de 25 a 45 s depois de
abrir o jogo, e cada rodada termina com uma foto, tirada depois da parte medida. Rodada com o personagem parado no fim não conta.

## PSP no R36S: fatia curta para a thread de som (2027-01-02, RECUSADO)

A thread de som pede ao kernel uma fatia de 0,1 ms, no lugar dos 2,1 ms lidos no console, com a mesma política e o mesmo nice -5. Imagem
20261231-122556, PPSSPP r16, cena nova do mundo aberto, 1296 MHz, no carregador, rodadas intercaladas de 20 s medidos. Em todas, o personagem
está correndo na foto do fim.

| Fatia do som | Rodadas | Pior atraso do som, mediana | 99% | Falhas de som | Imagens/s, média | Imagens/s, por rodada | Velocidade |
|---|---|---|---|---|---|---|---|
| 2,1 ms (atual) | 7 | 6,2 ms | 2,3 ms | 0 | 25,3 | 24,1 / 25,8 / 24,0 / 26,0 / 24,7 / 25,2 / 27,3 | 100% |
| 0,1 ms | 7 | 1,4 ms | 0,3 ms | 0 | 22,9 | 17,8 / 20,4 / 24,2 / 25,9 / 25,0 / 25,3 / 21,7 | 99,9 a 100% |

**Por que foi recusada:** a regra escrita antes (atraso pela metade, velocidade e falhas de som) passou nas 4 + 4 primeiras rodadas. Mas ela não
olhava as imagens mostradas, e a média caiu. Um critério a mais foi fixado antes das 3 + 3 rodadas seguintes: no total, no máximo 1 imagem/s a
menos. Deu 2,4 a menos. Nenhum lado teve falha de som, então o ganho também não chega ao ouvido nesta cena.

**O que não está provado:** que a fatia cause a perda. O jogo não repete a cena igual, e em 2 das 3 piores rodadas há outros personagens na foto
do fim. Para reabrir: uma cena que se repita igual, ou muito mais rodadas, e um caso com falha de som para corrigir. O futebol, o GA36 e o RetroArch
não foram medidos.

**Andando de verdade, o R36S mostra cerca de 25 imagens/s**, com o pior segundo de 12 a 22, e a velocidade do jogo em 100%. A thread de emulação
usa 92% de um núcleo. Os 29,5 registrados antes eram da cena parada na parede. A meta de 30 andando não está cumprida.

**A espera de 14 e 15 ms de uma thread de tempo real do kernel**, vista em 2026-12-31, não apareceu em nenhuma destas 15 rodadas (máximo de 0,5 ms).
A causa não foi achada.

## PSP no R36S: o que limita o mundo aberto andando (2027-01-02, perfil, sem patch)

Três rodadas da cena nova, com o PPSSPP r16, sem mudança: duas com amostras do processador, em janelas de 2 s, e duas com os trabalhos da GPU
(a última teve os dois). Lento: menos de 24 imagens/s na janela (17 s no total); bom: 27 ou mais (8 s, quase tudo da primeira rodada).

**O limite é a thread de emulação, e ela está cheia também nos momentos bons.** Ela gasta 31 ms por quadro do jogo, de 33,3 disponíveis. Quando o
jogo pesa um pouco mais, o pulo de quadros tira imagens para manter a velocidade em 100%.

| Thread de emulação, ms por quadro do jogo | Lento | Bom | Diferença |
|---|---|---|---|
| código do jogo recompilado | 16,2 | 14,2 | **+2,0** |
| comandos de desenho, shaders e estado | 4,7 | 5,3 | -0,6 |
| texturas e paletas | 2,2 | 3,0 | -0,8 |
| vértices, índices e teste fora da tela | 0,7 | 1,1 | -0,4 |
| contas de vetor em C++ | 1,0 | 0,8 | +0,2 |
| som, biblioteca C e kernel | 1,9 | 1,9 | 0 |
| total, com o que não foi classificado | 31,2 | 30,9 | +0,3 |

- **O desenho só parece menor no lento** porque ali as imagens são puladas. Com todas as imagens desenhadas, um quadro lento custaria cerca de 34 ms.
  É uma estimativa: supõe que um quadro pulado não gasta nada com desenho. Faltam então 1 ms para caber e uns 3 ms, perto de 10%, para ter folga.
- **A GPU não é o limite:** cada uma das duas filas fica ocupada no máximo 48% do tempo em qualquer segundo, e o clock lido no fim foi de 520 e 400 MHz.
- **A thread de desenho também não:** 17 ms por imagem, igual nos dois momentos, e 11,4 deles são o driver.
- **Há núcleos livres:** a emulação enche um, o desenho usa de 27% a 62% de outro.

**Limites do perfil:** poucos segundos bons, e o código recompilado aparece como um bloco só, sem dizer qual parte do jogo pesa.
