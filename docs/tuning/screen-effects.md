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
| Portáteis e MSX: o efeito que já existe | tira todo o piscar de quadro sim, quadro não; **quase não muda** o de dois quadros sim, dois não, que domina no Neo Geo Pocket Color e no WonderSwan. O valor novo, `steady`, junta esse caso (tarefa 2.4) |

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

O que resolve o caso de dois quadros está em "Transparência firme", abaixo.

### O que ficou de fora

- **ColecoVision:** nenhum candidato foi medido. O console não tem BIOS livre, e a medição só usa
  arquivos livres.
- **MSX:** todos os candidatos abriram com a C-BIOS.
- **Game Gear:** 17% da amostra não chegou a jogo (parou nos menus) e não entra nos números.
- A amostra do Neo Geo Pocket monocromático é mínima: o número dele só indica a direção.
- Resto de rolagem ainda pode contar como piscar, sobretudo em jogo de poucas cores.

## Transparência firme: o valor `steady` (tarefa 2.4)

Valor novo da opção que já existe em cada core. **Não é o padrão:** o usuário vê as imagens antes.
O mesmo `lume_flicker.h` está nos quatro cores.

### A regra

Cada ponto guarda a última cor, a cor de antes da última troca e em quais dos 6 últimos quadros mudou.

1. Se o ponto **voltou para a cor de antes** e mudou **3 vezes nos últimos 6 quadros**, a mais recente
   agora ou no quadro anterior, ele pisca: mostra a metade de cada uma das duas cores.
2. Nos outros, faz o que o efeito atual faz: metade do quadro anterior.
3. Uma cor nova, diferente das duas, zera a contagem. É o que protege o que se move.

O piscar fica firme a partir do 4º quadro. Quando acaba, o último resto dura um quadro a mais. Um
piscar de 3 quadros sim, 3 não, ou mais lento, sai igual ao efeito atual.

### Alternativas comparadas

As regras rodaram no PC, sobre as mesmas imagens sem efeito. A comparação foi **parcial**: um jogador,
10.800 quadros, só com parte dos candidatos de Game Gear e Neo Geo Pocket. Parou ali para liberar o PC.

| Regra | sobra, Game Gear | sobra, NGP | sobra, NGPC | rastro (GG / NGP / NGPC) | rastro além de 1 quadro |
|---|---|---|---|---|---|
| efeito atual | 27,1% | 90,1% | 100% | 3,8% / 1,9% / 2,3% | 0% |
| média dos 4 últimos quadros | 5,2% | 0,1% | 0% | 8,1% / 5,2% / 6,2% | 3,3% a 4,3% |
| `f[n] = f[n-4]` e `f[n] ≠ f[n-2]` | 9,3% | 8,8% | 0% | 4,1% / 2,1% / 2,5% | 0,2% a 0,3% |
| volta à cor de antes, 2 trocas | 4,0% | 8,5% | 0% | 4,4% / 2,2% / 2,5% | 0,2% a 0,6% |
| **volta à cor de antes, 3 trocas (escolhida)** | **4,0%** | **8,5%** | **0%** | **4,0% / 2,0% / 2,3%** | **0% a 0,2%** |
| volta à cor de antes, 4 trocas | 8,7% | 28,2% | 17,4% | 3,9% / 1,9% / 2,3% | 0% a 0,1% |

A média de quatro quadros junta tudo, mas mais que dobra o rastro. A escolhida junta quase o mesmo com
o rastro do efeito atual, e ainda resolve o ciclo de 3 quadros e o irregular.

### Antes e depois, com os cores de verdade

Mesmos candidatos, botões e duração da tabela acima. As linhas dos valores antigos repetiram os números
já publicados (diferença de até 0,3 ponto só no Neo Geo Pocket Color).

| Sistema | sobra, ciclo de 2 | ciclo de 3 | ciclo de 4 | irregular | sobra, tudo | rastro | rastro além de 1 quadro |
|---|---|---|---|---|---|---|---|
| Game Gear | 0% → 0% | 45% → 14% | 92% → **6%** | 24% → 10% | 42,9% → **4,6%** | 8,5% → 8,8% | 0% → 0,3% |
| Neo Geo Pocket | (quase não há) | 47% → 0% | 93% → **7%** | 21% → 10% | 92,5% → **6,8%** | 2,1% → 2,1% | 0% → 0% |
| Neo Geo Pocket Color | 0% → 0% | 43% → 0% | 99% → **0%** | 21% → 15% | 95,6% → **0,4%** | 6,7% → 6,9% | 0% → 0,2% |
| WonderSwan, 75 quadros | 0% → 0% | 45% → 19% | 88% → **19%** | 25% → 8% | 83,4% → **18,4%** | 3,1% → 3,2% | 0% → 0% |
| WonderSwan, 60 quadros | 11% → 1% | 52% → 10% | 61% → 56% | 13% → 4% | 46,6% → **10,9%** | 4,6% → 4,8% | 0,1% → 0,2% |
| MSX | 0% → 0% | 45% → 2% | 68% → **24%** | 33% → 4% | 31,1% → **6,9%** | 5,4% → 5,6% | 0% → 0,2% |

Pela regra, sobra o começo de cada piscar, antes da terceira troca, e o que pisca enquanto se move; a
divisão entre os dois não foi medida. No WonderSwan a 60 a sobra cai, mas a parte dos quadros em que
ainda se vê algum piscar subiu de 2,3% para 3,8%; a causa não foi investigada.

### O que o usuário precisa julgar

A regra vê cores que vão e voltam; não sabe por que o jogo faz isso. Três casos ficam firmes sem serem
transparência:

- **personagem que pisca depois de um golpe**, ou o inimigo que pisca ao sumir: fica meio transparente;
- **tela que treme com o golpe**, dois quadros para cada lado: vira uma imagem dupla parada, em vez do
  tremor. O efeito atual já a mistura na metade dos quadros;
- **desenho repetitivo que anda no mesmo ritmo**, como tiros em fila ou um trilho: vira uma faixa contínua
  e apagada. Aqui o efeito atual mostra melhor.

O medidor conta esses casos como piscar, então a queda da tabela **não é toda ganho**. Nas imagens vistas,
o caso mais forte do WonderSwan era o de tiros em fila, e parte dos mais fortes do Neo Geo Pocket Color era
tela que treme; outros eram golpes, magias e personagens que piscam. A divisão não foi medida.

### Custo, medido no PC

Instruções por quadro no armv7, contadas no `qemu-user`, e tempo no PC (x86_64). Efeito atual → `steady`.

| Imagem | Neo Geo Pocket | WonderSwan | MSX, 512 colunas |
|---|---|---|---|
| parada, armv7 | 247 mil → 35 mil | 326 mil → 45 mil | 1,09 milhão → 137 mil |
| um sprite se move, armv7 | 247 mil → 50 mil | 326 mil → 65 mil | 1,09 milhão → 184 mil |
| tudo muda, armv7 | 247 mil → 106 mil | 326 mil → 137 mil | 1,09 milhão → 446 mil |
| parada, PC | 8,5 → 2,6 µs | 10,7 → 3,3 µs | 37,7 → 10,4 µs |
| tudo muda, PC | 7,8 → 9,7 µs | 10,7 → 12,8 µs | 37,5 → 45,9 µs |

O `steady` compara 16 bytes por vez e pula a linha que não mudou; o efeito atual refaz a tela toda. Contar
instruções não é medir tempo: as de 16 bytes custam mais no Cortex-A7, e com tudo mudando a memória lida e
escrita é perto do dobro. **O tempo nos consoles não foi medido** (3.3), nem as instruções no aarch64.

### O que não foi provado

- ColecoVision: usa o mesmo core do MSX, sem medição própria.
- WonderSwan em 24 bits: só o `lume_flicker.h` foi testado nessa profundidade.

## Limites que valem para todos

- Amostra pequena por sistema, escolhida entre os jogos do conjunto de teste e não ao acaso: as
  porcentagens descrevem a amostra, não a biblioteca do console.
- O jogador automático vê os primeiros minutos. Em parte da amostra ele repete a mesma tela, e um menu
  que responde ao controle também conta como jogo.
- A medição diz o que a imagem faz, não a velocidade: o custo do filtro é medido nos consoles (3.2).
