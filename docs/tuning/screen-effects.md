# Efeitos de tela: o que os jogos usam

Medição no PC da change `game-integrity-effects` (tarefa 1.1, D5). Ela responde a três perguntas:
qual o comprimento mínimo do filtro do Mega Drive (2.3), se a mistura vale a pena no NES e no Super
Nintendo (4.1) e se o efeito dos sistemas que já o têm funciona. Os números são agregados por sistema.

## Resumo

| Pergunta | Resposta medida |
|---|---|
| Mega Drive: comprimento mínimo do trecho A B A B | **7**, e só quando a linha de cima ou a de baixo tem a fase oposta **ou** quando as duas cores são próximas (diferença abaixo de 192). Só o comprimento não protege as letras |
| NES: piscar quadro sim, quadro não | existe: 6,0% dos quadros de jogo, em metade da amostra. A mistura junta os dois quadros, com rastro quando a tela rola |
| Super Nintendo: 512 colunas | **nenhum quadro de jogo**; só apareceu fora do jogo (abertura) em 10% da amostra. A medição não sustenta um filtro |
| Portáteis e MSX: o efeito que já existe | tira todo o piscar de quadro sim, quadro não; **quase não muda** o de dois quadros sim, dois não, que domina no Neo Geo Pocket Color e no WonderSwan |

## Método

`tests/effects/` abre o core fixado da imagem, com os patches do projeto, compilado para o PC, e joga
sozinho: passa os títulos, prefere andar para a direita, pula e atira. A cada 300 quadros ele testa,
numa cópia do estado, se a imagem responde ao controle (esquerda contra direita). Só os quadros que
respondem contam como jogo; títulos, histórias e demonstrações ficam à parte.

- **Alternância:** o ponto faz A B A B por 6 quadros. Se a vizinhança dele aparece deslocada até 16
  pontos no quadro anterior, é movimento (rolagem, tremor da tela) e não conta.
- **Pares A A B B:** a mesma coisa a cada dois quadros. Misturar só o quadro anterior não resolve esse caso.
- **Trechos na linha:** A B A B na horizontal, com o comprimento, o contraste (soma das diferenças de
  R, G e B, de 0 a 765; "alto" a partir de 192) e a linha vizinha: fase oposta (xadrez), mesma fase
  (colunas) ou outra coisa (sozinho).
- **512 colunas:** a largura que o core entrega, e o modo de vídeo que o jogo pediu.

O medidor é provado com imagens geradas de resultado conhecido (`tests/effects/run_tests.sh`):
imagem parada, rolagem de 1 a 8 pontos, tremor, sprite que pisca, letras, xadrez, colunas e dois
programas próprios de Super Nintendo para os modos de 512 colunas. Cada jogo rodou duas vezes, 21.600
quadros (6 minutos) por vez.

## Mega Drive

79% dos quadros foram de jogo. Trechos A B A B, só em jogo:

| A partir de | xadrez | colunas | sozinho | contraste alto | pontos que restam | pontos de xadrez que restam |
|---|---|---|---|---|---|---|
| 3 | 8% | 31% | 61% | 14% | 100% | 100% |
| 5 | 35% | 16% | 48% | 5% | 25,7% | 72,3% |
| 6 | 39% | 11% | 49% | 4% | 18,7% | 55,2% |
| **7** | 40% | 10% | 50% | 4% | 15,9% | 46,5% |
| 8 | 38% | 11% | 52% | 4% | 13,5% | 38,1% |
| 12 | 34% | 11% | 55% | 4% | 8,7% | 22,8% |
| 16 | 32% | 12% | 57% | 6% | 6,6% | 16,7% |
| 24 | 30% | 14% | 56% | 8% | 4,6% | 11,4% |

Xadrez de 7 ou mais aparece em pelo menos 5% dos quadros em 80% da amostra: o truque é comum.

### O que é letra e o que é transparência

Recortes ampliados dos trechos, vistos um a um:

- **Letras finas chegam a 21 pontos** num jogo da amostra: traços de um ponto, com um ponto de
  intervalo, emendam de uma letra para a outra. Medidores divididos em barrinhas passam de 80. Nenhum
  comprimento razoável protege os dois.
- **Nenhuma letra tinha fase oposta** na linha vizinha a partir de 7. Com 5 ou 6 há algumas. Num texto
  comum em 14 fontes de 8 colunas, os trechos vão até 6, e os de fase oposta param em 5.
- **Trechos de cores próximas, sem fase oposta:** nos 168 recortes vistos, a partir de 7, eram degradê,
  sombra ou textura; nenhum era letra ou medidor. São 58% dos pontos em trechos de 7 ou mais, por isso
  exigir só a fase oposta perderia a maior parte do pontilhado.

### Recomendação para a 2.3

Trocar os pontos do trecho pela média quando:

1. o comprimento é **7 ou mais**; e
2. a linha de cima **ou** a de baixo tem a fase oposta ao longo do trecho (fora as duas pontas), **ou**
   a diferença entre as duas cores é menor que 192.

| Regra, sobre os pontos em trechos de 7 ou mais | pontos cobertos | letras e medidores vistos |
|---|---|---|
| comprimento 7, sem condição | 100% | mudam |
| comprimento 22, sem condição | 31% | letras ficam; medidores mudam |
| comprimento 7 com fase oposta | 37% | ficam |
| **comprimento 7 com fase oposta ou cores próximas** | **95%** | **ficam** |

Os 5% que ficam de fora são de contraste alto e sem fase oposta: colunas fortes (3,8%) e linhas
sozinhas (1,4%). Ali estão as letras e os medidores, e também alguma transparência de verdade, como
folhagem desenhada em colunas claras e escuras. Ela continua listrada.

Isto muda a D4, que descreve um passo por linha: a regra lê também as linhas vizinhas, sempre da
imagem original. O limite de 192 vale para cores de 8 bits por canal; em RGB565 ele precisa ser
convertido.

**Incertezas:** a revisão das letras foi visual e por amostra. Um texto de cor próxima à do fundo (um
texto sumindo aos poucos, por exemplo) seria alterado; não apareceu nos recortes, mas nada o impede. O
Sega CD e o 32X não foram medidos.

### Custo do filtro (2.3), medido no PC

`lume_dither.h`, uma imagem de 320x224. Instruções contadas uma a uma no emulador (`qemu-user`), com as
opções de compilação do `_lume`; tempo no PC (x86_64), sem relação direta com o tempo do console.

| Imagem | armv7 | aarch64 | PC |
|---|---|---|---|
| lisa | 161 mil | 161 mil | 11 µs |
| desenho sem pontos iguais | 118 mil | 119 mil | 5 µs |
| desenho com 1/4 da tela em xadrez | 236 mil | 236 mil | 13 µs |
| xadrez na tela inteira | 714 mil | 391 mil | 22 µs |
| pior caso achado: só trechos de 7 pontos, em xadrez | 1,88 milhão | 1,92 milhão | 102 µs |

**Ordem de grandeza no GA36, estimada e não medida:** a 1,2 GHz um quadro de 1/60 s tem 20 milhões de ciclos.
Com um ciclo por instrução, o filtro usa cerca de 1% do quadro na imagem comum, 3,6% no xadrez de tela inteira
e 9% no pior caso, uma imagem feita para isso. É uma conta otimista: a espera pela memória soma a ela. O tempo
de verdade vem da 3.2.

O que baixou o custo: olhar um ponto em cada cinco (um trecho de 7 não escapa); devolver a própria imagem do
core, sem cópia, quando não há trecho; comparar e pintar dois ou quatro pontos por vez; não usar `memcpy` por
palavra, que no Alpine passa pelas conferências dos cabeçalhos "fortify" (da primeira versão à final, o xadrez
de tela inteira caiu de 1,72 milhão para 714 mil no armv7); e não filtrar o quadro que o RetroArch refaz sem mostrar (partida a dois).
NEON ficou de fora: o caso comum já é pequeno.

### Alternância

19,5% dos quadros têm alternância de 16 pontos ou mais. O número é um teto: na revisão dos maiores
casos, vários eram rolagem ou animação de fundo que a exclusão de movimento não pegou, ao lado de
personagens que piscam de verdade. O filtro da 2.3 não trata disso.

## NES

84% dos quadros foram de jogo.

| Medida | Valor |
|---|---|
| quadros com alternância de 16 pontos ou mais | 6,0% |
| quadros com alternância de 64 pontos ou mais (um sprite) | 2,6% |
| amostra com alternância de 16 pontos em 1% / 5% / 20% dos quadros | 50% / 40% / 10% |
| quadros com pares A A B B | 0,3% |
| pontos alternados por quadro, com e sem o limite de sprites | 8,5 e 7,7 |

**O que sustenta:** o jogo pisca por conta própria (personagem invencível depois de um golpe, tiros e
inimigos em quadros alternados). Tirar o limite de sprites do console quase não muda o número, então a
opção `fceumm_nospritelimit` não substitui a mistura. Pares A A B B são raros: misturar um quadro basta.

**O que não sustenta:** que piscar seja sempre transparência. Na maioria dos casos vistos é aviso de
invencibilidade ou revezamento de sprites, e a mistura os deixa meio transparentes. A TV de tubo
também não juntava os dois quadros por completo: meio a meio é uma aproximação.

**Custo:** a mistura vale para a tela toda, então a rolagem ganha um contorno duplo de um quadro.

O número é um piso para o sprite que pisca sobre fundo detalhado que rola (o teste gerado conta cerca
de 20% desses pontos), e ainda traz algum resto de rolagem.

## Super Nintendo

76% dos quadros foram de jogo.

| Medida | Valor |
|---|---|
| quadros de jogo com 512 colunas | 0% |
| quadros, de todos, em que o jogo pediu os modos 5 ou 6 | 0,15%, em 10% da amostra, só fora do jogo |
| quadros que pediram o "pseudo 512" ou o entrelaçado | 0% |
| quadros com alternância de 16 pontos ou mais | 21,6% (teto, ver abaixo) |

**O que sustenta:** nesta amostra, a média dos pares de colunas não mudaria nenhum quadro de jogo.
Além disso, o core já desenha o "pseudo 512" como mistura de meio a meio em 256 colunas, conferido com
um programa próprio: esse caso de transparência já sai certo hoje.

**O que não sustenta:** que nenhum jogo use as 512 colunas. A amostra é pequena e cobre só os primeiros
minutos; os jogos citados nos fóruns podem não estar nela.

A alternância não serve de base para uma decisão: na revisão, um caso era piscar de verdade e o resto
era quase todo tremor de tela, chão em perspectiva e rolagem.

## Sistemas que já têm o efeito: desligado e ligado

`tests/effects/measure_effects.sh` abre o mesmo core uma vez para cada valor da opção e dá a todos os
mesmos botões; a imagem sem o efeito decide o que o jogador faz. Os jogos são candidatos escolhidos por
serem os que mais devem exigir o efeito, então os números são de casos difíceis, não da média.

**Piscar**, aqui, é mais largo que a alternância acima: o ponto se repete a cada 2, 3 ou 4 quadros, ou
fica entre duas cores com um quadro faltando (os 75 quadros do WonderSwan mostrados a 60), sem ser
movimento. **O que sobra** é quanto a cor ainda salta com o efeito ligado, contra o salto original.
**Rastro** é a parte da tela que o efeito muda nos quadros em que nada pisca.

| Sistema | opção | quadros de jogo que piscam | sobra, ciclo de 2 | sobra, ciclo de 4 | sobra, tudo | rastro | rastro além de 1 quadro |
|---|---|---|---|---|---|---|---|
| Game Gear | `blend` | 15,6% | **0%** | 92% | 42,9% | 8,5% | 0% |
| Game Gear | `enabled` | 15,6% | 23% | 44% | 32,9% | 15,8% | 9,4% |
| Neo Geo Pocket | ligada | 7,8% | (quase não há) | 93% | 92,5% | 2,1% | 0% |
| Neo Geo Pocket Color | ligada | 33,6% | **0%** | 99% | 95,5% | 6,5% | 0% |
| WonderSwan, 75 quadros | ligada | 13,7% | **0%** | 88% | 83,4% | 3,1% | 0% |
| WonderSwan, 60 quadros | ligada | 7,3% (piso) | (não se aplica) | (não se aplica) | 46,6% | 4,6% | 0,1% |
| MSX | ligada | 7,9% | **0%** | 68% | 31,1% | 5,4% | 0% |

De que ciclo é o piscar, sem o efeito:

| Sistema | 2 quadros | 3 quadros | 4 quadros | com quadro faltando |
|---|---|---|---|---|
| Game Gear | 37% | 2% | 40% | 21% |
| Neo Geo Pocket | 0% | 0% | 99% | 1% |
| Neo Geo Pocket Color | 3% | 0% | 96% | 1% |
| WonderSwan, 75 quadros | 4% | 1% | 93% | 2% |
| MSX | 33% | 8% | 22% | 37% |

### O que isso mostra

- **Quadro sim, quadro não: resolvido.** A mistura de meio a meio tira todo o piscar de ciclo 2, em
  todos os sistemas, e o rastro dura um quadro só.
- **Dois quadros sim, dois não: não resolvido.** É o caso de quase todo o piscar visto no Neo Geo Pocket
  Color e no WonderSwan. O jogo desenha 30 imagens por segundo, e cada uma fica dois quadros na tela
  (A A B B). Misturar só com o quadro anterior dá A, meio, B, meio: a cor ainda faz o caminho todo. Nas
  imagens conferidas era piscar de verdade (explosões e personagens inteiros que somem por dois
  quadros), não rolagem.
- **Ciclo de 3 quadros:** sobra perto da metade (43% a 52%). É raro, fora o WonderSwan a 60.
- **Game Gear, `blend` contra `enabled`:** `blend` apaga o ciclo 2 por completo, com metade do rastro.
  `enabled` deixa 23% dele e o rastro passa de um quadro, mas reduz mais o ciclo 4 (sobra 44% contra
  92%). A medição favorece o `blend`, que é o padrão atual, para sprite quadro sim, quadro não.
- **WonderSwan a 60:** ao perder um quadro em cinco, o ciclo de 4 vira uma sequência irregular, que o
  medidor reconhece só em parte (em geral como ciclo de 3). Por isso o 7,3% é um piso; o valor de 75
  quadros é o que descreve os jogos.

**Ideia, não medida:** para juntar A A B B é preciso olhar mais longe que um quadro. A média dos quatro
últimos quadros zeraria os ciclos 2 e 4, com rastro de três quadros. Outra saída é misturar com o quadro
`n-2` só nos pontos em que `f[n] = f[n-4]` e `f[n] ≠ f[n-2]`, o que pouparia o que se move. Não foi achada
fonte que diga quanto a tela original juntava nesse ritmo: antes de mudar, é decisão do usuário.

### O que ficou de fora

- **ColecoVision:** nenhum candidato foi medido. O console não tem BIOS livre, e a medição só usa
  arquivos livres.
- **MSX:** todos os candidatos abriram com a C-BIOS.
- **Game Gear:** 17% da amostra não chegou a jogo (parou nos menus) e não entra nos números.
- A amostra do Neo Geo Pocket monocromático é mínima: o número dele só indica a direção.
- Resto de rolagem ainda pode contar como piscar, sobretudo em jogo de poucas cores.

## Limites que valem para todos

- Amostra pequena por sistema, escolhida entre os jogos do conjunto de teste e não ao acaso: as
  porcentagens descrevem a amostra, não a biblioteca do console.
- O jogador automático vê os primeiros minutos. Em parte da amostra ele repete a mesma tela, e um menu
  que responde ao controle também conta como jogo.
- A medição diz o que a imagem faz, não a velocidade: o custo do filtro é medido nos consoles (3.2).

## Parte 3: os outros sistemas e o inventário de todos

Tarefa 1.2. Duas partes: a medição dos sistemas cujo core não tem efeito nenhum e o inventário de todos os
efeitos que dependiam da tela, em todos os sistemas da imagem.

**A medição está incompleta.** Ela parou no meio para liberar o PC. O CPS-1 e o CPS-2 têm números
provisórios; o Neo Geo tem só a confirmação por imagem; PC Engine, Master System e PlayStation **não foram
medidos**. Nenhum filtro foi escrito.

### Método

`tests/effects/measure_candidates.sh` roda poucos jogos, escolhidos por serem os mais prováveis. Como esses
cores não têm opção de mistura, o medidor simula duas sobre as imagens que o core entregou:

- **inteira:** a média dos dois últimos quadros, em todos os pontos;
- **seletiva:** a mesma média, só nos pontos iguais aos de dois quadros antes e diferentes do anterior. O que
  se move quase não se repete assim, e por isso quase não ganha rastro.

### CPS-1, CPS-2 e Neo Geo (core `fbalpha2012_lume`)

Alternância e pares: uma rodada de 9.600 quadros por jogo. O controle chegou a jogo em todos os candidatos do
CPS-1 e do CPS-2, conferido por imagem.

| Medida | CPS-1 | CPS-2 |
|---|---|---|
| quadros de jogo | 79% | 83% |
| alternância de 16 pontos ou mais | 10,4% | 23,4% |
| alternância de 64 pontos ou mais | 6,1% | 14,4% |
| pares A A B B | 1,5% | 11,0% |

Mistura simulada: outra rodada, de 14.400 quadros, interrompida. O CPS-2 vem de uma parte pequena da amostra.

| Sistema | mistura | quadros que piscam | sobra, ciclo de 2 | sobra, ciclo de 4 | sobra, tudo | rastro | quadros com rastro em 5% da tela |
|---|---|---|---|---|---|---|---|
| CPS-1 | inteira | 17,7% | 0% | 69% | 14,0% | 8,9% | 40% |
| CPS-1 | seletiva | 17,7% | 0% | 98% | 21,4% | 0,8% | 4% |
| CPS-2 | inteira | 23,4% | 0% | 55% | 45,3% | 10,1% | 51% |
| CPS-2 | seletiva | 23,4% | 0% | 100% | 80,6% | 1,2% | 7% |

A porcentagem de quadros que piscam é um teto: parte dela é animação e tremor de tela.

**O que as imagens mostram:**

- **Neo Geo: o truque existe e é transparência.** Num quadro só um lutador tem sombra, no seguinte só o outro.
  A sombra é preta e cheia; a mistura a deixa meio transparente. É o que as fontes descrevem. O número ainda
  falta: só um candidato chegou a jogo antes da parada. Outro parou num erro de memória de vídeo na partida
  (`VIDEO RAM ERROR`), sem causa conhecida.
- **CPS-2: o truque existe em parte da amostra.** Letreiros grandes em xadrez trocam a fase do xadrez a cada
  quadro: os pontos cheios de um são os vazios do outro. A média dá uma transparência exata, sem xadrez. O
  resto do piscar visto é clarão de golpe e troca de quadro da animação.
- **CPS-1: nenhuma transparência confirmada.** O que pisca é corpo vencido que some, item, personagem
  invencível e personagem queimado, que alterna silhueta preta e fogo. São avisos, e a mistura os deixaria
  meio transparentes.

### Recomendação por sistema

| Sistema | Recomendação | Risco | Base |
|---|---|---|---|
| Neo Geo | **filtro**: mistura seletiva no `fbalpha2012_lume` | aviso que pisca fica meio transparente; sombra em movimento deixa uma borda | imagem e fonte; falta o número |
| CPS-2 | **filtro**: o mesmo | o mesmo; o ciclo de 4 continua piscando | imagem e número provisório |
| CPS-1 | **nenhum** por enquanto: desligar a mistura nesta placa | perder um caso que a amostra não mostrou | imagem e número provisório |
| PC Engine | sem recomendação para o piscar | — | não medido, e nenhuma fonte achada |
| Master System | candidato: estender o filtro de pontilhado da 2.3 | letras de um ponto | fonte; não medido |
| PlayStation | candidato: filtro de pontilhado, ou `pcsx_rearmed_dithering` desligado | sem o pontilhado, o degradê ganha faixas | fonte; não medido |

A mistura seletiva é melhor que a inteira nos três: apaga o mesmo piscar de ciclo 2 com cerca de um décimo do
rastro. Nem o `fbalpha2012` nem o `fbneo` tem opção parecida hoje. O custo no console não foi medido.

### Inventário

Marcas: **F** fonte publicada; **M** medido neste documento; **C** lido no código do core fixado ou na
configuração de fábrica; **P** palpite, sem fonte achada. "Hoje" é sempre C, salvo aviso.

#### Transparência e sombra por piscar, e objeto que se reveza

| Sistema | Os jogos contam com isso? | Hoje | Recomendação | Risco para a nitidez |
|---|---|---|---|---|
| Game Boy e Color | sim, F: [persistência e abuso do LCD][nerdly], [IPS que pisca][hackaday], [análise de um caso][zladx] | `gambatte_mix_frames` existe e está **desligado** (o padrão do core; a fábrica não o muda) | **ligar a opção que já existe** (`mix`); decisão do usuário, porque a change deixou estes sistemas de fora | rastro de um quadro na rolagem |
| Game Boy Advance | sim, F: [a mesma lista][nerdly], [lista por jogo][gba] | `gpsp_frame_mixing` ligado de fábrica | nada | o mesmo |
| Game Gear | sim, M | `genesis_plus_gx_lcd_filter=blend` | nada além da 2.4 | medido acima |
| Neo Geo Pocket, Color e WonderSwan | sim, M; quase todo em pares A A B B | `ngp_lcd_ghosting` e `wswan_lcd_ghosting` ligados | 2.4 | medido acima |
| MSX | sim, M; quatro sprites por linha, F: [TMS9918][tms] | `bluemsx_tv_persistence` ligado | nada além da 2.4 | medido acima |
| ColecoVision | provável: mesmo chip de vídeo, F; jogos não medidos | o mesmo core e opção | nada | o mesmo do MSX |
| SG-1000 | provável: mesmo chip, F; jogos P | nada: o filtro do core só vale no Game Gear | medir; se confirmar, liberar a mistura que já existe | rastro de um quadro |
| Master System | revezamento de sprites, F: [fórum][smsflick]; transparência P | nada; `no_sprite_limit` desligado | medir antes | rastro; avisos firmes |
| Atari 2600 | sim, F: [revezamento e telas planas][a26] | `stella_phosphor` automático | nada além da 2.2 | só no jogo detectado |
| NES | sim, M | nada | **recusado pelo usuário** (4.1) | rastro |
| Super Nintendo | não sustentado, M | nada | recusado pelo usuário (4.1) | — |
| Mega Drive, Sega CD e 32X | piscar existe, M (teto); transparência por piscar P | nada | nada por enquanto | — |
| Neo Geo | sim, F: [wiki de desenvolvimento][neodev], [relato no MAME][haze], [fórum][samsho]; M por imagem | nada | **filtro** (acima) | baixo com a mistura seletiva |
| CPS-2 | em parte, M | nada | **filtro** (acima) | o mesmo |
| CPS-1 | não confirmado, M | nada | nenhum | — |
| Outras placas (`arcade`) | ao menos uma, F secundária: [sombra em quadros alternados][s1943] | nada | a mesma opção do Neo Geo, depois de medir | o mesmo |
| CPS-3 | não achado, P | nada (`fbneo`) | medir se houver queixa | — |
| PC Engine e CD | não achado, P | nada; `nospritelimit` desligado | medir | — |
| PlayStation | não achado, P: o console tem transparência própria | nada | medir | — |
| Nintendo 64 e PSP | não achado, P: transparência própria | nada | nada | — |

#### Cor nova e degradê por pontos alternados

| Sistema | Os jogos contam com isso? | Hoje | Recomendação | Risco para a nitidez |
|---|---|---|---|---|
| Mega Drive | sim, M e F: [guia de gráficos][rasterscroll], [relatos de criadores][crtdb] | `genesis_plus_gx_dither_blend` ligado (2.3) | nada além da 2.3 | medido acima |
| Sega CD e 32X | provável; não medido | o mesmo filtro no Genesis Plus GX e no PicoDrive, ligado | nada além da 2.3 | o mesmo |
| Master System | sim, F: [fórum do core][smsdither] | **nada**: o filtro só vale para Mega Drive e Sega CD | medir e, se confirmar, **estender o filtro** | letras de um ponto |
| PC Engine e CD | sim quanto à mistura de cores da TV, F: [relato de criador][crtdb]; a forma exata P | nada; o core não tem opção | medir os trechos; se confirmar, o mesmo filtro | letras; modo de 512 colunas |
| PlayStation | sim, F: [pontilhado previsto pela Sony][crtdb], [projeto que o remove][undither] | `pcsx_rearmed_dithering` ligado: desenha o pontilhado do console, sem juntá-lo | medir as duas saídas (acima) | desligar dá faixas; filtrar pode tocar em textura |
| Neo Geo | sim, malha de um ponto em dois, F: [wiki][neodev] | nada | medir com o filtro da 2.3 | letras e malha de propósito |
| CPS-1 e CPS-2 | há xadrez de 7 pontos ou mais, M; se é transparência ou textura, não separado | nada | separar por imagem antes de decidir | o mesmo |
| Super Nintendo, 512 colunas | sim em poucos jogos, F: [lista][snesmodes] | o core já junta o "pseudo 512", M | nada | — |
| NES | arte pensada para a TV, F: [relatos][crtdb]; sem caso medido | `fceumm_ntsc_filter` desligado | nada: esse filtro borra a tela toda | — |
| MSX, ColecoVision e SG-1000 | P: só fonte fraca | nada | nada | — |
| Nintendo 64 | o console pontilha e desfaz na saída de vídeo, F: [manual][n64vi], [análise][n64filter] | o Glide64 não desenha esse pontilhado | nada | — |
| Atari 2600 | não, segundo fórum da área | — | nada | — |
| Portáteis | não achado, P | — | nada | — |

#### Sujeira de borda que a TV escondia

| Sistema | Os jogos contam com isso? | Hoje | Recomendação | Risco |
|---|---|---|---|---|
| NES | sim, F: [área visível][nesover], [colunas com defeito na rolagem][nesmirror] | corta 8 linhas em cima e embaixo; **nada nos lados** | testar `fceumm_overscan_h_left` e `_h_right` em 8, com fotos | perde 8 colunas de desenho útil em cada lado |
| Master System | sim, coluna da esquerda, F: [fórum][smsbar] | `genesis_plus_gx_left_border` **desligado** | **ligar a opção que já existe** (`left border`), com fotos: ela só corta quando o jogo apaga a coluna | a imagem fica 8 colunas mais estreita |
| PC Engine e CD | sim, F: [fórum][pceover]; o Mednafen mostra as [linhas 4 a 235][pcedoc] | linhas 3 a 242 | testar o corte de 4 a 235 pelas opções que já existem | jogo que usa a altura toda perde linhas |
| Neo Geo | sim, F: [304 de 320 colunas][neoedge], [relato no MAME][neoedge2] | a maioria dos jogos já sai em 304 colunas; os outros em 320 | nada; conferir os de 320 | — |
| Atari 2600 | barras pretas à esquerda, F: [fórum][hmove] | `stella_crop_hoverscan` desligado | nada: a barra também aparecia na TV | — |
| MSX e ColecoVision | borda sem desenho | `bluemsx_overscan` automático, patch do projeto | nada | — |
| PlayStation | P | `show_overscan` desligado, centralização automática | nada | — |
| Mega Drive e Super Nintendo | não achado, P | `overscan` desligado; o Super Nintendo sem opção | nada | — |

#### Outros

| Efeito | Sistemas | Os jogos contam com isso? | Hoje | Recomendação |
|---|---|---|---|---|
| Ponto que não é quadrado | consoles de mesa | sim, F: [o caso do CPS-1][sf2]; o valor exato é [discutido][par] | `screen_aspect` 4:3 nos sistemas de mesa; a proporção do jogo nas placas | nada |
| Entrelaçado de altura dobrada | Mega Drive (raro), F: [tela de dois jogadores][sonic2] | sim, poucos | `render` em "single field": metade das linhas por quadro | comparar com "double field" por imagem |
| Entrelaçado | PlayStation, Super Nintendo | em menus e telas paradas, P | automático no PlayStation; no Super Nintendo nenhum quadro na amostra, M | nada |
| Cor exagerada para LCD escuro | Game Boy Advance | sim, F: [emulação de cor][near] | `gpsp_color_correction` existe e está **desligado** | mostrar fotos ao usuário e deixar que ele escolha: a correção escurece a imagem |
| A mesma coisa | Game Boy Color | a tela misturava os tons, F: [emulação de cor][near] | `gambatte_gbc_color_correction` ligado | nada |
| A mesma coisa | Neo Geo Pocket Color, WonderSwan Color e Game Gear | P: a [mesma fonte][near] diz que não há filtro bom para os dois primeiros | nada | nada |
| Troca rápida de cores que contava com tela lenta | todos | não achado, P | a mistura, onde existe, já suaviza | nada |
| LCD lento | PSP | não achado, P | nada | nada |
| Doom, LÖVE e ports | — | feitos para monitor ou para o próprio console, P | — | nada |

### Por onde começar

Do mais barato ao mais caro:

1. Opções que já existem: `gambatte_mix_frames` (Game Boy e Color) e a borda esquerda do Master System.
2. Opções que pedem fotos antes: bordas do NES e do PC Engine, cor do Game Boy Advance, "double field".
3. Filtro que já existe e pode ser estendido: pontilhado no Master System; depois PC Engine, Neo Geo e
   PlayStation.
4. Filtro novo: mistura seletiva no `fbalpha2012_lume`, para Neo Geo e CPS-2.

### O que falta

- A medição completa do Neo Geo, do PC Engine, do Master System e do PlayStation; no PlayStation, também com
  o pontilhado do console desligado, para separar o que é do jogo.
- A rodada longa do CPS-1 e do CPS-2 e a separação entre xadrez de transparência e textura.
- A amostra do Master System é mínima.
- Uma fonte de fórum mostra que alguém viu o efeito, não quantos jogos o usam. As buscas sem resultado estão
  marcadas P: não provam que o truque não existe.

[nerdly]: https://nerdlypleasures.blogspot.com/2019/05/screen-persistence-and-gba-lcd-abuse.html
[hackaday]: https://hackaday.com/2023/10/27/why-game-boy-ips-screens-flicker
[zladx]: https://zladx.github.io/posts/links-awakening-partial-translucency
[gba]: https://docs.libretro.com/library/compatibility/gba
[tms]: https://en.wikipedia.org/wiki/TMS9918
[smsflick]: https://racketboy.com/forum/viewtopic.php?p=1158382
[a26]: https://forums.atariage.com/topic/195260-multiplexing-and-modern-flat-panel-tvs/
[neodev]: https://wiki.neogeodev.org/index.php/Transparency_effects
[haze]: https://mametesters.org/view.php?id=3813
[samsho]: https://retropie.org.uk/forum/post/194899
[s1943]: https://engineered.at/articles/1943-retro-shadows
[rasterscroll]: https://rasterscroll.com/mdgraphics/graphical-effects/transparency/
[crtdb]: https://crtdatabase.com/articles/art-design
[smsdither]: https://forums.libretro.com/t/genesis-plus-gx-internal-composite-filter-vs-artifact-colors/25502
[undither]: https://alex-free.github.io/psx-undither
[snesmodes]: https://snes.nesdev.org/wiki/Uncommon_graphics_mode_games
[n64vi]: https://ultra64.ca/files/documentation/online-manuals/functions_reference_manual_2.0i/os/osViSetSpecialFeatures.html
[n64filter]: https://filthypants.blogspot.com/2017/10/n64-vi-filter.html
[nesover]: https://www.nesdev.org/wiki/Overscan
[nesmirror]: https://nesdev.org/wiki/Mirroring
[smsbar]: https://www.smspower.org/forums/9222-BarOnTheLeftSideOfTheScreen
[pceover]: https://forums.libretro.com/t/mednafen-pce-fast-with-overscan-visibility/4510
[pcedoc]: https://mednafen.github.io/documentation/pce_fast.html
[neoedge]: https://github.com/MiSTer-devel/NeoGeo_MiSTer/issues/65
[neoedge2]: https://mametesters.org/view.php?id=4494
[hmove]: https://atariage.com/forums/topic/83289-the-hmove-artifacts/
[sf2]: https://fabiensanglard.net/sf2_sheets/
[par]: https://forums.libretro.com/t/correct-geometry-aspect-ratio-for-different-systems/1502
[sonic2]: https://tcrf.net/Notes:Sonic_the_Hedgehog_2_(Genesis)
[near]: https://archive.ares-emu.net/near.sh/articles/video/color-emulation.html
