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

## N64: `parallel_n64_lume`, patches 0013 e 0014 (tarefa 2.4)

Relato do usuário: num jogo só aparecia o quarto superior esquerdo da tela, e ele andava muito devagar.
O defeito é do core original: o primeiro pacote, sem patch nosso, mostra o mesmo. São duas causas.

- **0013, a lentidão.** O RSP HLE reconhece o microcódigo por uma soma dos bytes. A deste jogo é a mesma
  que o core reserva para as listas de desenho que a CPU ainda estende enquanto o RSP as percorre, e só o
  renderizador angrylion atende essas listas. Com o Glide64, toda tarefa caía no RSP LLE (instrução por
  instrução), e o jogo ainda andava no dobro do ritmo. Agora a lista é percorrida antes, só os comandos:
  se todos os ramos terminam, vai para o renderizador, como qualquer outra. A lista ainda em construção
  tem a ponta viva (um desvio para o próprio endereço) e continua no RSP LLE. A escolha só vale no começo
  da tarefa (PC em 0): a que o RSP LLE devolveu pela metade segue nele.
- **0014, o quarto de tela.** O RSP LLE manda os comandos de uma imagem em muitos pedaços, e a cada um o
  Glide64 refazia o recorte com a área do VI, que num modo entrelaçado de 640x480 não é a da imagem. O
  recorte é estado do RDP: agora vale até o jogo pôr outro.

2026-12-28, mesma cena da abertura, rodadas A,B,B,A (A = core da imagem, B = com os dois patches), cada
uma começando abaixo de 58 °C. Máximo de 62,1 °C no R36S e 67,2 °C no GA36, com o relógio em 1296 e
1344 MHz em todas as leituras:

| | A | B | B | A |
|---|---|---|---|---|
| R36S, thread de emulação, ms por quadro | 158,6 | 20,1 | 19,8 | 158,3 |
| R36S, velocidade | 10,4% | 71,4% | 71,5% | 10,4% |
| GA36, thread de emulação, ms por quadro | 193,8 | 17,6 | 17,6 | 191,9 |
| GA36, velocidade | 8,6% | 92,6% | 92,7% | 8,7% |
| GA36, outro jogo, já em velocidade cheia, ms | 12,96 | 12,99 | 12,97 | 12,99 |

A cena é a mesma, mas não os mesmos quadros (A do 500 ao 800, B do 1250 ao 1850), porque o ritmo muda.
Tela inteira conferida por captura nos dois consoles.

**Prova no PC**, nas duas arquiteturas: os outros nove jogos de teste têm todas as imagens, o som e a
memória final iguais aos do core da imagem, em 3000 quadros. O 0014 foi visto também sozinho, no RSP LLE:
tela inteira. A medição nos consoles é de antes da condição do PC em 0; com ela, o jogo corrigido tem as mesmas
imagens e o mesmo som em 1500 quadros, e a prova dos outros nove foi repetida, igual, nas duas arquiteturas.

**Save states de antes:** noutros três jogos, o do core da imagem abre no novo com imagem, som e memória
iguais, nas duas arquiteturas. **No jogo corrigido, não serve:** abre e para na primeira imagem. O defeito
está no save. No core da imagem o jogo perde o som logo depois da abertura (de 2,2 MB de som em 1500 quadros,
só 0,23 MB não são zero; com os patches, 1,84 MB), e nos eventos depois do save só resta o da tela: nem
relógio, nem controle, nem som. O core da imagem ainda mostra imagens a partir dele, sem som. O save feito
pelo core novo abre e segue. O salvamento do próprio jogo é outro arquivo e não passa por aqui.

**Não provado:** nenhum jogo de teste monta a lista aos poucos. A escolha entre os dois caminhos só tem o
teste de unidade (`tests/unit/test_parallel_n64_patches.py`), com listas feitas à mão.

### O que falta para 100% no R36S (2026-12-28, em andamento)

Perfil da mesma cena no R36S, com os patches 0013 e 0014: core 28,9%, libgallium 22,7% (espalhado, sem um
ponto quente), kernel 20,5%, código gerado pelo dynarec 20,4%, musl 3,6%, RetroArch 3,6%. Cada quadro
custa uns 20,4 ms de CPU e 23,3 ms de relógio; o alvo é 16,7 ms.

- **Menos chamadas GL repetidas não bastou.** Três mudanças no Glide64, fora da imagem, tiram quase todas as
  chamadas de parâmetro de textura (de 548 para 0,3 por imagem) e poucas das outras (desenhos, de 132 para
  127). No console, A,B,B,A: 20,25, 19,49, 19,77 e 20,13 ms; 70,1, 72,4, 70,7 e 71,3%. São uns 3% de CPU,
  e o ganho de velocidade fica perto da variação entre as rodadas.
- **Faltas de página:** 90.283 em 600 quadros, uns 150 por quadro; 80% na musl (quase tudo `memcpy`) e 20%
  na libgallium. Nos números do kernel, faltas e mapeamentos somam 7,7% do tempo.
- **A GPU ficou em 200 MHz em todas as leituras** (uma a cada 12 s; o teto é 520). Não está provado que ela
  seja um limite. Um piso mais alto não foi testado: `gpu_min=480000000` já travou o console duas vezes
  (`r36s.conf`).
- **`mesa_glthread` não serve aqui:** depende de `map_unsynchronized_thread_safe`, que nenhum driver gallium
  do Mesa 26.3.1 liga.

**Lição da prova:** comparar o core novo com o da imagem não acha um defeito que os dois têm. Em jogo
novo, olhar também a imagem.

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
