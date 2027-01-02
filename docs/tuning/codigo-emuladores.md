# Otimização no código dos emuladores

Change `emulator-code-tuning`. Os jogos são números; o mapa fica fora do git. Todas as medições são A, B, A, na mesma cena, com o clock fixo. O alvo é a velocidade do console original (D8): nenhuma opção de fábrica, resolução ou contagem de ciclos mudou, com uma exceção: o patch 0009 do SNES, que corrige tempos errados do core.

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

### Barra preta que piscava: patch 0009 (tarefa 6.1)

2026-12-28, só no PC; falta medir nos consoles (6.2). Relato do usuário num jogo Super FX: piscadas na beira da faixa preta e som ruim em alguns pontos.

O jogo desliga e liga a tela dentro do retraço horizontal para desenhar a faixa. O core tinha quatro tempos errados, e em parte dos quadros a escrita caía na linha seguinte. Nenhum deles é próprio desse jogo:

| Tempo | Antes | Agora |
|---|---|---|
| Começo do retraço horizontal | ponto 256 | ponto 274, como no console |
| Endereço da próxima entrada de uma tabela indireta de HDMA | cobrado no começo da linha seguinte, 4 bytes | no fim da última linha da entrada, 2 bytes |
| Leitura da tabela de HDMA | cobrada duas vezes | uma vez |
| Espera da interrupção do temporizador | 3 instruções | 2 |

Numa linha com três canais, o HDMA custava 170 ciclos; agora são 98, como no Snes9x atual.

Vezes em que a linha da borda mudou por um quadro só, no jogo relatado, em 7200 quadros:

| Core | Borda de cima | Borda de baixo |
|---|---|---|
| Antes | 676 | 956 |
| Sem a correção da leitura dupla | 219 | 0 |
| Com ela, espera de 3 instruções | 51 | 0 |
| **Patch 0009 (espera de 2)** | **1** | **0** |
| Snes9x atual | 2 | 0 |

- Com outro roteiro de botões e 14400 quadros: 0 e 0, contra 1646 e 2357 antes. O caso que resta no primeiro roteiro é um quadro isolado, que o Snes9x atual também tem.
- **Outros 14 jogos** (5 com Super FX, 9 comuns), 7200 quadros cada: nenhuma linha passou a piscar, e o som tem o mesmo nível e o mesmo espectro. Os quadros não são iguais um a um, porque o tempo do jogo anda um pouco diferente.
- **Velocidade no PC:** igual, dentro do ruído, nos 15 jogos.
- **Estados salvos antes abrem** nos 15 jogos. Imagem, som e estado iguais em armv7, aarch64 e x86_64 (3 jogos, 3600 quadros).
- **Som do relato:** no PC, o core e o Snes9x atual têm o mesmo nível e o mesmo espectro no jogo relatado, e nada satura. A causa não foi encontrada; falta medir no console.
- **Perfil PGO:** treinado sem este patch. A função do HDMA perde o perfil; a parte dela no tempo do quadro é pequena.

### Save state no meio da imagem: patch 0010 (tarefa 6.7)

2026-12-28, no PC. O quadro do core termina quando a imagem acaba, e também quando o jogo apaga a tela no meio dela, o que vários jogos Super FX fazem. O save state não levava os canais de HDMA ligados nesse momento, e a carga os zerava: o resto da imagem saía sem HDMA, a CPU gastava outro tempo, e o jogo carregado seguia outro caminho. Isso importa numa partida entre dois consoles, em que um carrega o estado do outro.

Cargas com imagem ou estado diferente do jogo que não carregou, em 40 quadros:

| Jogos | Antes | Patch 0010 |
|---|---|---|
| Super FX 1 a 6 | 0, 30, 2, 13, 0 e 24 de 53 | 0 em todos |
| 15 jogos (comuns, DSP-4, Cx4, S-DD1, OBC1, ST010 e SA-1) | 0 | 0 |
| DSP-1 e DSP-2 | 4 e 11 de 53 | 4 e 11: outra causa, patch 0012 |

Aqui a carga foi feita no mesmo processo que salvou. Num jogo recém-aberto, outros chips também falhavam: patch 0012, abaixo.

- **Jogo sem carga nenhuma:** imagem e som iguais nos 23 jogos, 3000 quadros.
- **Tamanho do estado:** o mesmo, 564544 bytes. O dado novo fica num bloco que era sempre zero.
- **Estados de antes:** todos abrem (18 por jogo). Neles, os canais vêm do registrador do jogo: certo na maioria dos casos, aproximado se um canal já tinha acabado naquela imagem.
- **Arquiteturas:** os estados de x86_64, aarch64 e armv7 saem iguais, byte a byte (3 jogos).
- **Aberto:** o som dos quadros seguintes a uma carga difere em quase todas as cargas, com e sem o patch. O estado do jogo não muda por isso.

### Velocidade do Super FX: patch 0011 (tarefa 6.4)

2026-12-28. O core fazia cada rotina do Super FX inteira no momento em que o jogo a pedia, como se não levasse tempo. Agora o chip recebe, a cada linha da tela, o tempo de uma linha, e continua na seguinte. Cada busca, acesso à memória, ponto e multiplicação custa os ciclos que o Snes9x atual cobra. O tempo é **110% do chip do console, igual para todos os jogos**; o limite que o core tinha para dois jogos, pelo nome, saiu.

Imagens novas por segundo no PC, média de 7200 quadros:

| Jogo | Antes | Patch 0011 | Snes9x atual (100%) |
|---|---|---|---|
| Super FX 1 | 43,9 | 39,6 | 43,2 |
| Super FX 2 | 18,3 | 12,2 | 12,0 |
| Super FX 3 | 44,5 | 38,2 | 39,3 |
| Super FX 4 | 47,6 | 44,4 | 43,7 |
| Super FX 5 | 16,9 | 7,2 | 6,8 |
| Super FX 6 | 18,8 | 14,1 | 12,2 |

- No Super FX 1, o personagem perdeu uma vida nessa rodada e a partida seguiu outro caminho. Na mesma cena, a partir de um save state: 59,3 antes e 59,2 agora.
- **Custo nos consoles:** no R36S a 1200 MHz, só o core, o quadro do Super FX 1 leva 8,5% mais tempo (8,57 → 9,30 ms) e o do Super FX 2 leva 6% menos (6,94 → 6,50 ms; o pior, de 22,9 para 12,2 ms). No GA36, dentro do RetroArch, os mesmos quadros mostrados e o mesmo clock (`ga36.md`). O usuário aceitou o custo, com a condição de não perder quadros no GA36.
- **Os outros chips já andavam no ritmo do Snes9x atual e não mudam:** SA-1 (3 jogos), DSP-1 (2), DSP-2, DSP-4, Cx4 (2), S-DD1 (2), OBC1 e ST010. A média difere até 2%; onde o roteiro de botões levou a partidas diferentes, a comparação é a demonstração sem botões. Não medidos, por falta de jogo: DSP-3, SPC7110, ST011, ST018 e S-RTC. O core não emula o DSP-3 e emula só em parte o ST018.
- **Jogos sem o Super FX:** 17 jogos, 3000 quadros, imagem e som iguais.
- **Save state:** o tamanho não muda, os estados de antes abrem (18 por jogo, 23 jogos) e nenhuma de 318 cargas segue outro caminho nos seis jogos, nem com o chip no meio de uma rotina.
- **Não testados:** os dois jogos que tinham o limite pelo nome.

### Save state completo nos chips do cartucho: patch 0012 (tarefa 6.8)

2026-12-28, no PC. O save state levava a memória do console, mas não o que alguns chips do cartucho guardam só para si. Um estado salvo na hora errada saía com a imagem errada, ou seguia outro caminho, principalmente num jogo recém-aberto, onde não sobra nada da partida anterior.

Cargas diferentes do jogo que não carregou, em 40 quadros, cada uma num processo que acabou de abrir o jogo (53 por jogo):

| Jogo | O que faltava no estado | Antes | Patch 0012 |
|---|---|---|---|
| DSP-1 | comando em andamento, projeção e matrizes | 5 (3 com imagem errada) | 0 |
| DSP-2 | comando em andamento e tamanhos | 11 (11) | 0 |
| OBC1 | endereço, base e deslocamento da tabela de sprites | 11 (11) | 0 |
| ST010 | registradores | 45 (10) | 0 |
| SA-1, três jogos | laço de espera, leitura de tamanho variável e bancos da ROM | 24, 33 e 34 (0) | 0 |
| DSP-4, Cx4, S-DD1, seis Super FX e sete comuns | nada nestas cenas; o DSP-4 também passa a ser salvo | 0 | 0 |

- **Total:** 163 de 1219 cargas antes, 0 agora. O tamanho do estado não muda (564544 bytes).
- **Bancos da ROM no SA-1:** os registradores já iam no estado, mas o mapa de memória não era refeito a partir deles. Nenhum jogo do conjunto troca os bancos. A prova foi escrever os registradores e comparar os mapas depois da carga: de 512 a 3856 bytes diferentes antes, 0 agora.
- **Jogo sem carga nenhuma:** imagem e som iguais nos 23 jogos, 3000 quadros.
- **Estados de antes:** todos abrem (18 por jogo) e, nos cores de aarch64 e armv7, dão a mesma imagem que no core anterior (10 jogos). O que faltava neles continua faltando: é preciso salvar de novo.
- **Arquiteturas:** estados feitos no x86_64 seguem iguais, em imagem e estado, no aarch64 e no armv7 (10 jogos).
- **Velocidade:** o código que emula o console, o vídeo, o som e os chips é o mesmo de antes, byte a byte (32 dos 34 arquivos compilados, em aarch64 e armv7, com o mesmo perfil PGO). Nos outros dois mudam só salvar, carregar e funções curtas da interface com o RetroArch, entre elas a que chama cada quadro. No GA36, medido na 6.5: a mesma velocidade, os mesmos quadros e o mesmo clock do pacote anterior. No R36S, velocidade cheia e clock na faixa de antes (6.9).
- **Sem correção, por falta de jogo para testar:** ST011, ST018 e S-RTC.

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

## N64: `parallel_n64_lume`, patches 0013 e 0014 (tarefa 2.8)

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
- **`mesa_glthread` não serve no Mesa sem patch:** depende de `map_unsynchronized_thread_safe`, que nenhum
  driver gallium do Mesa 26.3.1 liga. No GA36 o patch `lume-gpu-0005` liga isso no lima desde 2026-12-29
  (`docs/tuning/ga36.md`); no R36S (panfrost) continua sem servir.

### Patches 0015 a 0017: menos trabalho no Glide64 (tarefa 2.9)

- **0015:** o estado do GL só é passado quando algo é desenhado. O que muda e volta antes do desenho não custa nada.
- **0016:** textura e paleta só têm a soma refeita quando foram carregadas de novo.
- **0017:** o triângulo que não precisa de recorte vai direto para o lote, sem as cópias do recortador.

2026-12-28, contra a imagem 20261228-223325 (que já tem o driver e o RetroArch novos), ordem A,B,B,A, uma passada
por jogo, média das duas rodadas de cada lado; as rodadas começaram abaixo de 58 °C:

| Console | Jogo | A, ms por quadro | B, ms por quadro | A, velocidade | B, velocidade |
|---|---|---|---|---|---|
| R36S | 1 | 12,00 | 11,81 | 97,0% | 97,2% |
| R36S | 2 | 16,92 | 16,46 | 94,6% | 96,0% |
| R36S | 3 | 18,77 | 18,47 | 84,5% | 86,1% |
| R36S | 4 | 18,52 | 18,33 | 76,4% | 76,8% |
| GA36 | 1 | 12,39 | 12,44 | 98,2% | 97,9% |
| GA36 | 2 | 17,65 | 16,72 | 92,4% | 96,0% |
| GA36 | 3 | 21,91 | 21,48 | 74,1% | 75,9% |
| GA36 | 4 | 22,35 | 21,70 | 64,4% | 65,9% |

- Ganham os jogos 2 e 3, nos dois consoles, e o 4 no GA36. O jogo 1 (nos dois) e o 4 (no R36S) ficam dentro da variação entre as rodadas.
- **Prova no PC:** imagem, som e memória iguais aos do core da imagem em dez jogos, nas duas arquiteturas.
- **O perfil PGO** é de antes destes patches, e o gcc avisa que algumas funções não combinam mais com ele. Os números
  acima são com esse perfil.
- **A GPU do R36S não é o limite nestas cenas:** lida direto, fica em 200 MHz e no máximo uns 22% ocupada, nas amostras.
- **A medida pesa:** a sonda de onde o jogo dorme (`--waits`) custa 1 a 2 ms por quadro no R36S. Velocidade se mede sem ela.

**Lição da prova:** comparar o core novo com o da imagem não acha um defeito que os dois têm. Em jogo
novo, olhar também a imagem.

### Patch 0018: a imagem desenhada linha por linha vai num lote só (tarefa 2.9)

A abertura do jogo 4 desenha a figura uma linha de cada vez. Cada linha era uma textura própria, com a sua cor
primitiva, e cada uma virava um desenho: cerca de 300 por imagem, com 55% da thread de emulação no driver e no kernel.
O patch guarda as texturas de uma linha em páginas comuns e leva a cor nos vértices, só no que é plano na tela.
Nessa cena, os desenhos caem de 300 para 6 por imagem.

2026-12-29, os dois lados com 0015 a 0017, duas rodadas de cada lado em ordem alternada, média das duas:

| Console | Jogo | Sem o 0018, ms por quadro | Com o 0018 | Velocidade sem | Velocidade com |
|---|---|---|---|---|---|
| GA36 | 4 | 21,87 | 12,38 | 65,5% | 100,0% |
| GA36 | 1 | 12,50 | 12,51 | 97,5% | 98,1% |
| R36S | 4 | 18,17 | 13,15 | 77,6% | 97,4% |
| R36S | 1 | 11,89 | 12,16 | 96,9% | 96,9% |

No R36S o jogo 1 gasta 2% a mais de CPU, sem perder velocidade: a cor vai em todo vértice, mesmo onde não é usada. O
0020 corrige isso.

- **A imagem muda no último bit.** Emulador pausado e avançado quadro a quadro, foto da tela, dos 307.200 pontos: no
  jogo 4, no máximo 2 degraus em 255 e 2164 pontos no GA36, e 1 degrau e 1323 pontos no R36S; no jogo 1, nenhum nos
  dois. O core sem o patch, contra ele mesmo, dá fotos idênticas. Causa provável, não provada: a GPU arredonda
  diferente a cor que vem do vértice. A coordenadora aceitou esse limite para os dois consoles.
- **No PC em aarch64 a imagem 3D também muda 1 degrau**, em muitas imagens, e o R36S não mostra isso. Em duas imagens
  conferidas, as constantes e os limites dos vértices mandados à GPU são iguais em todos os dígitos. Deve vir do
  desenhista por software do PC (llvmpipe). Para esse patch em aarch64, a prova de imagem é a foto do console.
- **Páginas de textura:** dos dez jogos, só o jogo 4 cria alguma nos primeiros 1500 quadros: 7 das 64 possíveis, cerca
  de 1,3 MiB. Não é preciso reaproveitar páginas vazias por enquanto. **Se as 64 encherem, não falha:** `row_take()`
  (`glitch64_textures.c:459`) devolve 0, `row_download()` (linha 483) desiste antes de mexer em algo, e a textura sobe
  inteira pelo caminho antigo, só mais lenta. Provado no PC, em aarch64, com um core de 2 páginas na cena que usa 7:
  1500 quadros com imagem, som e memória idênticos aos do core de 64.
- **Save state antigo:** um state gravado antes do 0018 abre no core novo, e 1500 quadros têm som e memória iguais aos do
  core sem o patch, no PC, nas duas arquiteturas.
- **Uma série sem explicação:** numa série anterior do jogo 4, com outra forma do mesmo patch, as rodadas deram
  21,8 / 21,6 / 12,1 / 29,9 ms, com e sem o patch fora do normal. As rodadas seguintes foram todas normais.
- **Perfil PGO novo, recusado (GA36):** o jogo 3 ganha 0,4 ms por quadro (76,6 para 77,5%), os jogos 1, 2 e 4 ficam
  empatados, e algumas imagens mudam 1 degrau. Fica o perfil anterior.

### Patches 0019 e 0020: carga de textura numa passada e cor só onde é usada (tarefa 2.9)

- **0019:** quase todo desenho vem depois de uma carga de textura. Ela copiava palavra por palavra e depois passava de
  novo pelas linhas com as metades trocadas. Agora é uma passada só, 16 bytes por vez com NEON. Uma carga de 4 KB cai de
  13,9 para 3,6 µs no GA36 (1200 MHz) e de 11,4 para 3,7 µs no R36S (600 MHz).
- **0020:** a cor por vértice do 0018 vai numa lista separada, enviada só nos lotes que a usam.

2026-12-29, R36S, rodadas alternadas (duas de cada core), média, thread de emulação em ms por quadro:

| Jogo | Sem o 0018 | Com o 0018 | Com 0018 a 0020 | Velocidade com o 0018 | Velocidade com 0018 a 0020 |
|---|---|---|---|---|---|
| 1 | 12,01 | 12,29 | 12,04 | 96,9% | 96,9% |
| 3 | não medido | 18,99 | 18,42 | 82,8% | 85,3% |
| 4 | não medido | 13,09 | 12,67 | 97,6% | 98,5% |

- **Prova:** contra o core com o 0018, imagem, som e memória idênticos nos dez jogos, nas duas arquiteturas, no PC. No
  R36S, 7 fotos do jogo 4 no mesmo quadro, todas idênticas. A carga nova e a antiga deram os mesmos bytes em 400 mil
  casos aleatórios em cada arquitetura.
- **GA36, 0019 a 0021 contra o 0018 instalado (r14):** empate, sem piora. 2026-12-29, A,B,B,A, quadros 1500 a 2100,
  1344 MHz, com o driver que põe o GL noutra thread:

  | Jogo | Thread de emulação, sem | Com | Velocidade sem | Velocidade com |
  |---|---|---|---|---|
  | 3 | 14,96 / 14,81 ms | 14,95 / 14,94 ms | 99,0 / 99,6% | 100,4 / 100,4% |
  | 1 | 10,49 / 10,45 ms | 10,43 / 10,40 ms | 100,8 / 100,7% | 100,5 / 100,7% |

  A CPU do processo inteiro também não muda (20,7 ms no jogo 3 e 12,3 a 12,4 ms no jogo 1). Os três patches entram no
  GA36 só para manter um código único nos dois consoles (decisão da coordenadora), não por ganho.
- **Ideias medidas e descartadas:** guardar o hash da textura por região da TMEM evitaria só mais 0,4 a 33% dos bytes em
  seis jogos, porque a textura quase sempre é nova; um hash com duas correntes ganha no máximo 13% de um trecho que
  pesa 2%.
- **O que sobra no jogo 3 do R36S:** o core e o driver de vídeo pesam 32% e 31% da mesma thread, o código recompilado
  17% e o kernel 11%.

### Patch 0021: o CRC das texturas sem um teste inútil (tarefa 2.9)

O compilador do Alpine liga `_FORTIFY_SOURCE=2`. Com os cabeçalhos do musl, cada `memcpy` ganha um teste de sobreposição
das duas áreas. No CRC-32 que identifica as texturas no R36S, isso era 8 das 12 instruções do laço, para ler 8 bytes numa
variável local. Ali o teste não protege nada: o tamanho é fixo e o destino é da própria função. O patch tira o teste só
dessa leitura; o resto do core continua protegido. O GA36 usa outro hash e não muda.

2026-12-29, R36S, contra o core com 0018 a 0020, thread de emulação em ms por quadro:

| Jogo | Sem o 0021 | Com o 0021 | Velocidade sem | Velocidade com |
|---|---|---|---|---|
| 1 | 12,35 / 12,23 | 12,21 / 12,17 | 96,8 / 96,9% | 97,1 / 97,1% |
| 3 | 18,24 / 18,53 / 18,35 | 18,18 / 18,12 / 18,11 | 86,1 / 85,2 / 86,1% | 86,5 / 87,0 / 87,3% |

- **Ganho:** 1,3% menos tempo no jogo 3 e 0,8% no jogo 1.
- **Ressalva:** no jogo 3 a ordem não foi A,B,B,A. A conexão com o console caiu depois das duas primeiras rodadas, e as
  outras quatro foram B,A,B,A.
- **Prova:** CRC igual ao antigo em 81 mil casos de tamanho e alinhamento; imagem, som e memória idênticos nos dez jogos
  no PC, nas duas arquiteturas.
- **Perfil PGO novo do R36S, fora por enquanto:** treinado com 0018 a 0020 e comparado só no PC, onde muda 4 de 1204
  imagens do jogo 1 (teste interrompido ali). A velocidade no console está abaixo. A causa é o `-Ofast` do core, que
  deixa o compilador reordenar as contas em ponto flutuante, e o perfil muda essa ordem: sem ele
  (`-O3 -ffp-contract=off`), o perfil atual e o novo dão as mesmas 692 imagens, incluindo as quatro que mudavam. A conta
  exata também difere do core de hoje (252 dessas 692 imagens; tamanho da diferença não medido).
- **Perfil gravado e funções alteradas:** o GCC 15.2 acha o perfil pelo nome da função e o descarta quando o fluxo dela
  muda; mudar só de linha não perde nada. Com 0001 a 0021, 51 funções perderam o perfil e 48 são novas no aarch64 (48 e
  50 no armv7). No jogo 3 elas pesam cerca de 14,5% da thread de emulação no R36S e 12,5% no GA36. Mover a função para
  outro arquivo não devolve o perfil. Teto medido no R36S, jogo 3, A,B,B,A, só trocando o perfil: 18,32 / 18,41 ms com o
  atual e 17,91 / 17,78 ms com o novo, 2,8% menos tempo. O perfil novo inteiro não entra, porque muda a imagem.
- **Perfil novo só em três arquivos** (carga de textura, lista de som e recompilador), R36S, jogo 3, contra o core com 0001
  a 0021, A,B,B,A e depois B,A,A,B: 18,12 / 18,30 / 18,16 / 18,46 ms sem e 18,28 / 17,77 / 17,97 / 18,08 ms com. A média
  cai 1,3% (86,3 → 87,1%), mas as rodadas do mesmo core variam até 2,8% entre si: ganho pequeno e incerto. Também não
  entra: no recompilador, 12 funções com ponto flutuante mudam de código, e não está provado que o resultado é o mesmo.
- **Assunto do perfil encerrado** (decisão da coordenadora, 2026-12-29): sem o recompilador, o ganho seria ainda menor que
  1,3%. Reabrir na próxima troca grande do código do vídeo, treinando com o core compilado na pasta do pacote.
- **Jogo 2 no R36S, 0018 a 0021 contra 0017, A,B,B,A:** 17,09 / 17,28 ms sem e 17,17 / 17,34 ms com. Empate: esse jogo não
  ganhou nada.
- **Onde o jogo 3 gasta a thread de emulação no R36S** (perfil do console com 0001 a 0020; o 0021 veio depois):

  | Parte | Peso | Maior ponto isolado |
  |---|---|---|
  | Driver de vídeo (Mesa) | 31% | 1,6%; espalhado em 346 funções, as 30 maiores somam 18% |
  | Desenho no core (Glide64 e a camada GL) | cerca de 20% | CRC das texturas 3,2%, antes do 0021 |
  | Código do jogo, recompilado | 17% | não separado por função |
  | Kernel | 11% | 1,1%; cerca de 6% é o envio de trabalho à GPU |
  | Som | 5,6% | 1,4% |
  | RetroArch e musl | 4% e 4% | 2% num trecho da musl, provavelmente cópia de memória |

  - **Nenhuma mudança local passa de 3%.** O que falta (de 87 para 100%) só pode vir de dividir o trabalho entre núcleos.
  - **Thread de GL no driver:** tiraria da thread de emulação uma parte dos 31% do driver e do envio à GPU. O ganho não
    foi medido no R36S. Exige um patch só do Lume na pasta do panfrost; o usuário aprovou criar e testar (2026-12-29). No
    GA36 (lima) já existe: com ele, o jogo 3 passou de 72 para 98% (`docs/tuning/ga36.md`).
  - **Som em outra thread:** o core avisa o jogo que o som ficou pronto 4000 contagens depois, uns 85 µs no tempo do N64,
    e o trabalho leva cerca de 1 ms no R36S. A thread de emulação ficaria esperando quase todo esse tempo. Dar um prazo
    maior mudaria o ritmo do jogo, e a prova de memória idêntica deixaria de valer.
- **Vale procurar em outros emuladores:** no aarch64, uma instrução `brk` perto de um laço quente. Corrigir só o laço, sem
  desligar a proteção do core.

### Recusado: o tempo do desenho estimado pelo trabalho da lista (tarefa 7.18)

O core avisa que o RDP terminou 4.000 contagens depois de toda lista. Um jogo que anda um passo fixo por imagem pode então
rodar mais rápido que no console. O patch soma o trabalho da lista (pontos, linhas, triângulos, preenchimentos, cargas de
textura e o trabalho do RSP), só com inteiros e com a memória do jogo, e termina a lista depois do **menor** tempo que o
console poderia levar.

**Não corrige a cena relatada, e por isso não entra no pacote** (coordenadora, 2027-01-02). Fica em
`openspec/changes/emulator-code-tuning/refused-n64-rdp-time.patch`, feito sobre os patches 0001 a 0021. Os custos, as
fontes, o que falta medir e os comandos estão na tarefa 7.18.

**Provas no PC (QEMU, 1.900 quadros, salvo onde diz outro número):**

- **Ligado, onze jogos sem botões:** oito ficam com as mesmas imagens novas em cada segundo, ou com uma a menos (jogo 4).
  Mudam o 9 (308 → 318), o 10 (747 → 739) e o 11 (719 → 697; uma carga do início acaba um segundo depois).
- **Desligado (aarch64, com botões):** som e memória idênticos aos do core de hoje nos jogos 1, 2, 3, 4 e 10 (4 e 10 em
  1.240 quadros). A imagem é idêntica em quatro deles; no jogo 1, 4 de 965 imagens mudam (na que foi comparada ponto a
  ponto, 1 ponto em 1 nível de cor).
- **Por que o jogo 1 muda:** é o compilador, não o código. Sem o perfil PGO, os cores com e sem o patch dão as mesmas 670
  imagens, e o core de hoje compilado sem o perfil muda nessas mesmas 4. Um patch que mexe nas funções quentes do Glide64
  pode fazer o mesmo: elas perdem o perfil gravado, e o efeito na velocidade dos consoles precisa ser medido.
- **Dois consoles:** ligado, o armv7 e o aarch64 dão o mesmo tempo nas 3.291 listas do jogo 3, com som e memória iguais.
- **Save state:** um estado gravado pelo core de hoje abre com a opção ligada (jogo 2).
- **Custo ligado:** 28 µs no PC numa lista de 1.000 triângulos. Nada foi medido nos consoles.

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
