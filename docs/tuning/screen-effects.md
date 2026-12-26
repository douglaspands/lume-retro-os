# Efeitos de tela: o que os jogos usam

Medição no PC da change `game-integrity-effects` (tarefa 1.1, D5). Ela responde a três perguntas:
qual o comprimento mínimo do filtro do Mega Drive (2.3) e se a mistura vale a pena no NES e no Super
Nintendo (4.1). Os números são agregados por sistema.

## Resumo

| Pergunta | Resposta medida |
|---|---|
| Mega Drive: comprimento mínimo do trecho A B A B | **7**, e só quando a linha de cima ou a de baixo tem a fase oposta **ou** quando as duas cores são próximas (diferença abaixo de 192). Só o comprimento não protege as letras |
| NES: piscar quadro sim, quadro não | existe: 6,0% dos quadros de jogo, em metade da amostra. A mistura junta os dois quadros, com rastro quando a tela rola |
| Super Nintendo: 512 colunas | **nenhum quadro de jogo**; só apareceu fora do jogo (abertura) em 10% da amostra. A medição não sustenta um filtro |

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

## Limites que valem para os três

- Amostra pequena por sistema, escolhida entre os jogos do conjunto de teste e não ao acaso: as
  porcentagens descrevem a amostra, não a biblioteca do console.
- O jogador automático vê os primeiros minutos. Em parte da amostra ele repete a mesma tela, e um menu
  que responde ao controle também conta como jogo.
- A medição diz o que a imagem faz, não a velocidade: o custo do filtro é medido nos consoles (3.2).
