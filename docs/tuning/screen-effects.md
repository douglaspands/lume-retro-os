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

### Água, vidro e degradê ralo (2.6 e 2.7)

O filtro da 2.3 deixava de fora as colunas fortes, a malha sobre cenário e o degradê de um ponto em quatro ou em
oito. A regra ampliada pega os três e, por decisão do usuário (2026-12-26), mantém **metade** do desenho nas cores
fortes: o jogo continua com a aparência dele. Só o degradê, de cores próximas, fica liso.

Tempo no GA36, por quadro, medido no aparelho com cinco imagens de jogo e antes do ajuste da metade (cada quadro
dispõe de 16,7 ms):

| Cena | trechos (2.3 e 2.6) | colunas e malhas (2.7) |
|---|---|---|
| comum | 0,3 ms | 0,8 ms |
| malha | 0,5 ms | 1,1 ms |
| tubo de vidro | 0,5 ms | 2,6 ms |
| cachoeira | 0,6 ms | 3,7 ms |
| água na tela inteira | 0,8 ms | 3,7 ms |

A primeira versão das colunas levava 7 ms na cachoeira; com um bit por ponto, 32 pontos por palavra, caiu para 3,7.
Em 910 cenas no PC a média foi de 83 µs e o pior caso, 228 µs.

### Degradê sem faixa e junção inteira (2.12)

O filtro anterior juntava cada linha sozinha, e o degradê virava faixas claras e escuras. No degradê gerado do teste, a
diferença que sobe e desce de uma linha para a outra caiu 95%. Letras, tijolo e grade saem iguais aos do jogo.

Tempo no PC, 411 cenas de 137 jogos, o melhor de nove voltas; nos consoles, ver o item seguinte:

| Versão | média | trechos | degradê | colunas | pior cena |
|---|---|---|---|---|---|
| anterior | 68 µs | 25 | — | 43 | 287 µs |
| nova | 121 µs | 30 | 36 | 54 | 427 µs |

O valor `full` custa o mesmo. Ele também junta desenho feito em colunas fortes de um ponto, como janelas de prédio.

### O filtro em faixas, com três núcleos (2.12)

A versão nova, numa thread só, custava até 8,5 ms num quadro do GA36. Agora a imagem é dividida em faixas de 32 linhas e
duas threads ajudam a principal. A imagem é a mesma, ponto a ponto (2877 cenas gravadas e 3276 inventadas).

- As ajudantes só são chamadas na primeira etapa se o quadro anterior tinha algo a juntar. Jogo sem malha quase não paga.
- A principal procura as áreas de colunas enquanto as ajudantes tiram as listras do degradê.
- Entre as etapas de um mesmo quadro as threads esperam acordadas por até 0,3 ms: acordar um núcleo do R36S leva até
  0,2 ms. Entre um quadro e outro elas dormem.

Ms por quadro **no R36S, a 1296 MHz**, no ritmo de um jogo, em 2026-12-31 (cenas gravadas, fora do core):

| Cenas | anterior | nova, 1 thread | faixas, 1 | faixas, 2 | faixas, 3 |
|---|---|---|---|---|---|
| média de 35 comuns | 1,08 | 2,06 | 1,71 | 1,05 | 0,89 |
| média das 10 piores de Mega Drive | 2,67 | 5,89 | 5,52 | 3,03 | 2,58 |
| pior de Mega Drive | 4,57 | 7,40 | 7,21 | 4,21 | 3,84 |
| média das 10 piores de 32X | 2,11 | 4,87 | 4,59 | 2,55 | 2,09 |
| pior de 32X | 4,56 | 7,43 | 7,24 | 4,16 | 3,83 |

A régua: o p99 do jogo mais pesado medido, sem filtro, mais a pior cena do mesmo sistema, até 14 ms por quadro. No R36S
dá 9,2 ms no Mega Drive (5,4 + 3,8) e 13,4 no 32X (9,6 + 3,8). A soma junta dois piores casos que ninguém viu juntos.

**No GA36, a 1200 MHz**, a pior cena custa 3,65 ms no Mega Drive (a do filtro anterior, 4,84) e 3,63 no 32X (4,83); a média
das comuns vai de 1,32 para 0,93. Pela régua dá 10,6 ms no Mega Drive (6,9 + 3,7) e 15,4 no 32X (11,8 + 3,6). O 32X do GA36 passa dos
14 ms, como já passava com o filtro anterior (16,6); para ele valeu a regra de não custar mais que o anterior.

**Com o core pronto** (treinado, jogo aberto pelo launcher, cena em movimento, 40 s, A,B,C,C,B,A, no carregador), média das duas voltas:

| Console, sistema | anterior | nova, metade | nova, inteira |
|---|---|---|---|
| GA36, Mega Drive | 912 MHz, 91% | 912 MHz, 108% | 912 MHz, 107% |
| R36S, Mega Drive | 1138 MHz, 89% | 1081 MHz, 113% | 1089 MHz, 106% |
| GA36, 32X pesado | 1170 MHz, 80% | 1170 MHz, 87% | 1177 MHz, 85% |
| R36S, 32X pesado | 1215 MHz, 95% | 1213 MHz, 93% | 1214 MHz, 97% |

Velocidade cheia e nenhuma falha de som nas 24 aberturas. O porcento é o uso somado dos núcleos (100% = um núcleo inteiro). **O clock não
sobe, mas no Mega Drive o uso somado sobe perto de 20%**, e o clock médio sozinho não mostra isso. A causa não foi separada: a espera acordada
entre etapas ou a conta maior do filtro novo. A bateria não foi medida.

**Partida a dois:** a volta de estado, de 0 e de 3 quadros, dá o mesmo estado com as threads ligadas, sem corrida entre threads nos cores
inteiros. O estado é o mesmo em armv7 e aarch64, e o do core anterior abre no novo (6 jogos de Mega Drive e 5 de 32X, no PC).

Entre os dois consoles, em 2026-12-31, cinco partidas de 60 s com os cores treinados: nenhuma perda de sincronia. Falhas de som no R36S / no
GA36: Mega Drive 0 / 0 com o filtro ligado e desligado; 32X, um jogo com 0 / 0 (ligado) e outro com 0 / 5 ligado e 0 / 6 desligado.

**Falta:** baixar o uso somado nas cenas leves; medir um Mega Drive sem malha nenhuma, o caso mais comum; a
bateria fora do carregador; Sega CD num console.

### Sombreado de formas redondas (2.14)

O degradê que segue uma forma tem poucos pontos alternados por linha, e a regra de 7 ou mais não o via. A regra nova mede
cada ponto contra a média dos dois vizinhos e junta os grupos curtos que vão e voltam. Os limites saíram de fotos em que
a primeira versão estragava letra, medidor listrado e folha de palmeira:

- grupos de 2, de 4 ou de 6 em diante, entre cores próximas; 3 e 5 são traços de letra e ficam;
- numa malha, também um contraste um pouco maior, e qualquer contraste a partir de 8 pontos;
- o que sobra encostado num grupo juntado vai com ele.

Tempo no PC, 126 cenas de 16 jogos, uma thread: o filtro anterior inteiro, 99 µs de média e 285 na pior; o novo, 249 e 505.
A estimativa para os consoles era de 2 ms a mais de CPU e só 0,7 ms a mais no quadro. Medido no GA36, o quadro inteiro leva
cerca de 2 ms a mais (abaixo).

Provas no PC: igual à referência lenta em cerca de 110 mil imagens sorteadas, em RGB565 e em 15 bits; nenhuma corrida
entre threads em 432 quadros, e o controle sem a espera acusa a corrida.

A média arredonda para baixo. Nos pontos mudados a cor cai, em níveis de 255 (vermelho, verde, azul): Mega Drive 0,6, 0,9
e 0,7; 32X 1,6, 0,3 e 0,8. Um degrau da cor de 5 bits vale 8, então fica como está. Arredondar a média de dentro para cima
ganhava de 0,03 a 0,17 nível.

#### Custo no GA36 (2027-01-02)

p99 do tempo de um quadro em ms, só o core, a 1200 MHz, com a espera pelas threads auxiliares, duas voltas de 600 a 900 quadros
em cada coluna. "Instalado" é o core da imagem anterior, com o filtro anterior ligado.

| Cena | Instalado | Novo, inteiro | Novo, metade | Novo, desligado |
|---|---|---|---|---|
| Mega Drive, a mais pesada | 9,8 | 12,2 | 12,2 | 8,1 |
| 32X a 60 Hz, jogo A | 13,8 | 15,6 | 15,9 | 12,5 |
| 32X a 60 Hz, jogo B | 10,6 | 13,8 | 13,9 | 9,5 |
| 32X a 50 Hz, jogo C | 16,2 | 18,2 | 18,2 | 14,4 |
| 32X a 50 Hz, jogo D | 18,0 | 20,9 | 20,9 | 16,6 |
| 32X a 50 Hz, jogo E | 14,1 | 16,6 | 16,6 | 12,2 |

"Metade" custa o mesmo que inteiro: só desligar poupa tempo. Um quadro tem 16,7 ms a 60 Hz e 20 ms a 50 Hz.

Jogando pelo launcher, 20 s por volta, do mesmo estado, sem nenhuma falha de som em nenhuma volta. Nas três primeiras linhas as
voltas são instalado, novo, novo, instalado; na última, uma de cada.

| Cena | 3 s mais lentos | Clock médio, MHz | CPU, % de um núcleo |
|---|---|---|---|
| Mega Drive, a mais pesada | 99,9 / 100,0 / 99,7 / 99,7% | 912 / 1200 / 1200 / 912 | 106 / 122 / 119 / 105 |
| 32X, jogo C | 99,7% nas quatro | 1200 nas quatro | 109 / 132 / 139 / 109 |
| 32X, jogo D | 99,7 / 99,3 / 99,0 / 99,7% | 1185 / 1200 / 1200 / 1185 | 88 / 105 / 107 / 89 |
| 32X, jogo A | 100,1 / 100,1% | 1104 / 1200 | 99 / 113 |

**Decisão (coordenadora, 2027-01-02):**

- **Mega Drive: inteiro de fábrica nos dois consoles.** No GA36 o custo é de bateria: o jogo mais pesado medido passa de 912 para
  1200 MHz. O consumo não foi medido.
- **32X: desligado de fábrica só no GA36.** O limite era 15,5 ms a 60 Hz. O jogo A passou por 0,1 ms, menos que o ruído da medida;
  o que decide é que os 32X mais pesados não deixam folga.
- **O que o usuário perde:** a imagem anterior tinha o filtro anterior ligado no 32X do GA36. Agora sombra, água e vidro
  pontilhados aparecem pontilhados ali. Para ligar: no menu do jogo, opções do core, "Juntar o pontilhado (transparência da TV)".
- O cartão que tem `enabled` salvo pelo próprio core recebe `disabled` uma vez (`factory/ga36/PicoDrive.opt` e
  `factory/new-defaults`). Não há como saber se quem tem `enabled` escolheu. O que for escolhido depois fica, e o arquivo de
  opções de um jogo não é tocado. O R36S não muda.
- **Para a próxima change:** um filtro mais barato para o 32X no GA36.

#### Custo no R36S (2027-01-02)

O mesmo método, a 1296 MHz, duas voltas de 600 quadros, p99 em ms. Os jogos têm as letras da tabela do GA36.

| Cena | Instalado | Novo, inteiro | Novo, metade | Novo, desligado |
|---|---|---|---|---|
| Mega Drive, a mais pesada | 8,1 | 10,0 | 9,8 | 6,3 |
| 32X a 60 Hz, jogo A | 11,7 | 13,3 | 13,3 | 10,5 |
| 32X a 50 Hz, jogo C | 14,0 | 15,9 | 15,7 | 12,2 |

Jogando pelo launcher, 20 s por volta: instalado, novo, novo, instalado. Nenhuma falha de som em nenhuma volta.

| Cena | 3 s mais lentos | Clock médio, MHz | CPU, % de um núcleo |
|---|---|---|---|
| Mega Drive, a mais pesada | 98,3% nas quatro | 953 / 1108 / 1145 / 984 | 117 / 145 / 137 / 114 |
| 32X, jogo A | 98,1 / 98,1 / 97,9 / 98,1% | 1062 / 1174 / 1199 / 1046 | 96 / 122 / 140 / 105 |
| 32X, jogo C | 99,3 / 99,7 / 99,7 / 99,3% | 1220 / 1278 / 1280 / 1222 | 99 / 144 / 124 / 103 |

Nos jogos de 60 Hz o core instalado também anda a 59,2 quadros por segundo aqui: os 98% não vêm do filtro.

**Decisão (coordenadora, 2027-01-02): inteiro de fábrica no Mega Drive e no 32X.** Os jogos de 60 Hz ficam abaixo do limite de
14 ms. O jogo C passa dele, mas tem 20 ms por quadro e anda em velocidade cheia. O custo é de clock e de bateria; o consumo não foi medido.

Não medido nos consoles: Sega CD e Master System com o filtro novo, uma segunda cena de Mega Drive, e uma partida entre os
consoles com o PicoDrive treinado. Os jogos D e E não foram medidos no R36S.

### Master System, PC Engine e NES (2.15)

Até 40 quadros por jogo no PC, com botões sorteados. "Mudou" é a parte da tela que o filtro altera na cena em que mais altera.

| Sistema | Jogos | Mudou | O que se vê | Decisão |
|---|---|---|---|---|
| Master System | 1 | 1,3% | sombra e rede em malha viram transparência limpa | entra |
| PC Engine | 11 | 3% ou mais em 3 jogos, menos de 2% nos outros | o chão pontilhado continua granulado | fora |
| NES | 11 | menos de 1% em 7 jogos; 5,9% no que mais muda | texturas pequenas; borra um texto de cor próxima do fundo | fora |

O Master System tem um jogo só na amostra: falta ver outros.

### Alternância

19,5% dos quadros têm alternância de 16 pontos ou mais. O número é um teto: na revisão dos maiores
casos, vários eram rolagem ou animação de fundo que a exclusão de movimento não pegou, ao lado de
personagens que piscam de verdade. O filtro da 2.3 não trata disso.

**Revisão de 2026-12-31** (137 jogos de Mega Drive, 32X e Sega CD, 42 cenas ou mais de cada, quatro quadros seguidos por cena):
83 jogos têm algo que alterna A B A B em pelo menos uma cena. Vista a cena mais forte de 54 deles, quase tudo é o fundo
que vai e volta um ponto (tremor de tela ou rolagem). O que pisca como efeito aparece em poucos: sombra de avião,
clarão de explosão, fumaça, personagem invencível. Decisão: **sem mistura comum de quadros**
nesses sistemas, porque ela borraria o fundo que treme. A mistura seletiva do Neo Geo e do CPS-2 (2.8), que só junta o
ponto que alterna e descarta tremor e rolagem, ainda será testada nessas cenas (2.13).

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

**Decisão nova (2026-12-27):** a mistura de imagens continua fora, mas o rodízio de sprites passou a ser juntado
dentro do desenho de sprites do core (`fceumm_steady_sprites`, D15 da change `game-integrity-effects`). No
acervo de teste, com 325.840 quadros:

| Medida | Valor |
|---|---|
| piscar de dois quadros que sumiu | 64% |
| piscar de três quadros que sumiu | 12% |
| piscar de quatro quadros ou mais que sumiu (é do jogo, tem de ficar) | 5% |

O que sobra no piscar de dois quadros é objeto que troca de desenho a cada quadro, que o filtro não junta de
propósito. Os jogos sem o truque saem iguais.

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
  92%). A medição favorece o `blend`, que foi o padrão até 2027-01-02, para sprite quadro sim, quadro não.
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

## Atari 2600: o objeto que se reveza (tarefa 2.5)

Um jogo com quatro objetos e um só desenho mostra cada um em um quadro de quatro. A regra (D11) segura esse objeto,
cheio, em todos os quadros. Com cartuchos feitos pelo teste, no PC:

| Cena | sem o efeito | com o efeito |
|---|---|---|
| quatro objetos parados | 512 pontos piscam | 0 |
| quatro objetos que andam um ponto a cada 12 quadros | um dos quatro aceso por vez | pelo menos 464 dos 512 pontos acesos |
| objetos que se cruzam em alta velocidade | — | até 3 pontos por quadro diferem da mistura |

Custo no PC, por quadro: 496 µs, contra 458 µs só com a mistura e 426 µs sem nada. O objeto que muda de lugar leva
um ciclo (quatro quadros) para firmar no lugar novo, então a borda dele ainda oscila enquanto anda.

## Game Boy e Game Boy Color: LCD Ghosting (tarefa 2.10)

O usuário escolheu em 2026-12-30 o `lcd_ghosting` (LCD Ghosting, Accurate) no lugar do `mix` (Simple), depois de ver
as imagens lado a lado e sabendo que o piscar fica mais fraco, mas não some. O próprio core avisa que os jogos que usam
a tela lenta para transparência precisam do Simple; quem quiser o piscar em zero troca a opção para ele.

O que cada valor faz, pela fonte do core: o `mix` é a média do quadro atual com o anterior; o `lcd_ghosting` junta o
atual e os 4 anteriores, com pesos perto de 56, 28, 11, 4 e 1%; o `lcd_ghosting_fast` soma metade do atual com metade
do que já estava na tela.

Variação do brilho do ponto que pisca, em % do preto ao branco (PC, 3 partidas de 12.000 quadros num jogo que usa muito
o truque, só os quadros em que o que muda é sobretudo o que pisca):

| Ciclo | sem filtro | `mix` | `lcd_ghosting` | `lcd_ghosting_fast` |
|---|---|---|---|---|
| quadro sim, quadro não | 45% | **0%** | 17% | 17% |
| dois sim, dois não (raro ali) | 72% | 71% | 54% | 45% |

No ciclo de dois quadros sobra pouco mais de um terço do salto. Com outras paletas e no modo Color o `lcd_ghosting` fica
entre 16% e 19%.

Rastro, em três jogos cinzas e um colorido:

| Valor | parte da tela | força | depois que o ponto parou |
|---|---|---|---|
| `mix` | 1,7 a 4,9% | 14 a 24% | nada |
| `lcd_ghosting` | 3,8 a 7,2% | 9 a 14% | 20 a 54% do rastro |
| `lcd_ghosting_fast` | 5,2 a 8,3% | 9 a 14% | 30 a 67% do rastro |

O rastro do `mix` é curto e forte; o do LCD Ghosting, mais longo e fraco. Os dois modos do LCD Ghosting também deixam o
branco em 255,251,255.

No GA36 (imagem 20261230-130127, um jogo de cada sistema, 1.500 quadros por rodada, sem botões):

| Sistema | valor | rodadas | fio da emulação, ms por quadro | velocidade | falhas de som |
|---|---|---|---|---|---|
| Game Boy | `mix` | 2 | 4,7 | 100,5% | 0 |
| Game Boy | `lcd_ghosting` | 2 | 9,2 | 100,5% | 0 |
| Game Boy | `lcd_ghosting_fast` | 2 | 6,9 | 100,6% | 0 |
| Game Boy Color | `mix` | 2 | 8,6 | 98,3% | 40 e 42 |
| Game Boy Color | `lcd_ghosting` | 1 | 10,4 | 98,4% | 39 |
| Game Boy Color | `lcd_ghosting_fast` | 1 | 9,7 | 98,6% | 36 |

O tempo em ms depende do clock que o serviço de energia escolheu, então só compara os valores por alto. No jogo de Game
Boy Color a velocidade não ficou cheia e o som falhou **com os três valores**, o `mix` de antes incluído: a causa não é
o efeito, e fica para a tarefa 7.16 da `emulator-code-tuning`. O Fast não resolveria, por isso o Accurate ficou.

No R36S (mesma medida, duas rodadas por valor, sem o Fast):

| Sistema | valor | fio da emulação, ms por quadro | milhões de ciclos por quadro | velocidade | falhas de som |
|---|---|---|---|---|---|
| Game Boy | `mix` | 4,7 | 3,3 | 99,1% | 0 |
| Game Boy | `lcd_ghosting` | 7,2 | 5,8 | 99,2% | 0 |
| Game Boy Color | `mix` | 7,0 | 6,1 | 99,2% | 0 |
| Game Boy Color | `lcd_ghosting` | 9,0 | 8,8 | 99,2% | 0 |

Com os dois valores, 99,7% ou mais das imagens ficam uma atualização da tela cada uma. O efeito custa uns 2,6 milhões de
ciclos por quadro a mais que o `mix`.

## Transparência firme: o valor `steady` (tarefa 2.4)

Valor da opção que já existe em cada core. **É o padrão de fábrica** do Game Gear, do Neo Geo Pocket e do WonderSwan
desde 2027-01-02: o usuário comparou no R36S este, o de antes e o `ghost`, e deixou a escolha com a coordenadora. Motivos:
junta os dois tipos de piscar (com o `ghost` ele viu um texto voltar a piscar), deixa quase o
mesmo rastro do valor de antes, menor que o do `ghost`, e custa no GA36 o mesmo que o valor de antes. O usuário viu a imagem no R36S em 2027-01-02 e aprovou ("ficou ótimo").
No MSX e no ColecoVision é só escolha.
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

### Limites conhecidos

A regra vê cores que vão e voltam; não sabe por que o jogo faz isso. Quatro casos ficam firmes sem serem
transparência:

- **personagem que pisca depois de um golpe**, ou o inimigo que pisca ao sumir: fica meio transparente;
- **tela que treme com o golpe**, dois quadros para cada lado: vira uma imagem dupla parada, em vez do
  tremor. O efeito atual já a mistura na metade dos quadros;
- **desenho repetitivo que anda no mesmo ritmo**, como tiros em fila ou um trilho: vira uma faixa contínua
  e apagada. Aqui o efeito de antes mostra melhor;
- **figura que troca de pose a cada dois quadros** e volta à anterior: a pose antiga aparece por cima da nova. Visto no
  GA36, numa luta do Neo Geo Pocket Color ("Custo, medido no GA36", abaixo).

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
escrita é perto do dobro. As instruções no aarch64 não foram contadas.

### Custo, medido no GA36 (2027-01-02)

`tests/device/driver_ab.py` com `--opt`: jogo aberto pelo launcher, todas as rodadas do mesmo estado salvo, ordem
A,B,B,A, 20 s cada, clock do governador. A é o valor de antes (metade do quadro anterior) e B o `steady`. Trabalho é o tempo da thread da
emulação vezes o clock, em milhões de ciclos por quadro: é ele que se compara, porque o governador muda o clock.
O R36S está logo abaixo.

| Sistema | Cena | Velocidade, A e B | Trabalho, A → B | Clock médio, A → B (MHz) |
|---|---|---|---|---|
| Neo Geo Pocket Color | luta | 99,8% a 99,9% | 8,65 → 8,68 | 912 → 912 |
| Neo Geo Pocket Color | texto parado | 99,8% a 99,9% | 9,74 → 9,55 | 1104 → 1104 |
| Game Gear | nave, com o jogo em pausa | 100,4% a 100,5% | 3,16 → 2,91 | 628 → 656 |
| Game Gear | luta de rua | 100,4% a 100,5% | 3,14 → 2,90 | 628 → 656 |
| WonderSwan | abertura com estrelas | 100,4% | 6,50 → 6,66 | 728 → 746 |
| WonderSwan | luta | 100,4% | 6,67 → 6,77 | 731 → 816 |
| Neo Geo Pocket | escolha de personagem | 99,8% a 99,9% | 10,93 → 10,84 | 1200 → 1104 |
| MSX | nave, até a tela de título | 100,4% | 6,38 → 6,32 | 783 → 750 |

Nenhuma falha de som nas 32 rodadas, e 58 C no máximo. O custo cabe no GA36 em todos: de 8% a menos a 2,5% a mais.
O bench recusou o Neo Geo Pocket pelo clock 8% menor, limite feito para drivers; aqui o trabalho é o mesmo e a
velocidade é cheia, então não é defeito.

**Limite:** nenhuma dessas cenas rola a tela inteira a cada quadro; a do MSX e a da nave do Game Gear são paradas.

**A imagem:** nos quadros guardados dessas cenas (de 8 a 17 seguidos por rodada; no MSX, uma tela parada) os dois valores saem iguais ponto
a ponto. Num outro momento da luta do Neo Geo Pocket Color eles diferem: um lutador que troca de pose a cada dois
quadros e volta à anterior parece, para a regra, um desenho que pisca. Em 3 dos 8 quadros comparados o `steady` o
mostrou com a pose antiga por cima (1,3% da imagem), onde o valor de antes já o mostra limpo. É um rastro a mais
em animação rápida, que a medição no PC conta nos 0,2% de rastro além de um quadro.

**MSX:** fica com o valor de hoje. O `steady` tira mais do piscar (sobra de 31,1% para 6,9% no PC) e não custa
velocidade no GA36, mas no R36S ele não foi medido, nenhuma imagem do MSX com o piscar foi vista no console, e o usuário não o
pediu. Continua como escolha.

### Custo, medido no R36S (2027-01-02)

A mesma medida, com os cores novos montados da RAM e cenas que se movem. 100% é a velocidade do aparelho original; a tela do
R36S faz 59,02 Hz, e é ela que segura os dois valores em 98 a 99%.

| Sistema | Cena | Velocidade, A e B | Trabalho, A → B | Clock médio, A → B (MHz) |
|---|---|---|---|---|
| Neo Geo Pocket Color | luta, a câmera anda | 97,8% a 97,9% | 8,10 → 8,12 | 845 → 840 |
| Neo Geo Pocket Color | tela preta no fim, o resto não foi visto | 97,8% a 97,9% | 8,07 → 8,13 | 840 → 851 |
| WonderSwan | abertura com estrelas andando | 98,0% a 98,1% | 5,71 → 5,83 | 721 → 739 |
| WonderSwan | luta | 98,1% | 5,67 → 6,01 | 721 → 736 |
| Game Gear | nave, até a tela de fim de jogo com estrelas | 98,8% a 98,9% | 3,35 → 3,22 | 696 → 696 |
| Game Gear | luta de rua | 98,8% a 98,9% | 3,27 → 3,02 | 696 → 694 |

**Velocidade cheia nos três sistemas, e nenhuma falha de som nas 26 rodadas.** O trabalho vai de 8% a menos a 6% a mais, 64 C no
máximo, e o maior tempo sem imagem nova é o mesmo (37 ms com o `steady`, 36 ms com o valor de antes).

- **Uma rodada fora da conta:** a primeira da luta do Neo Geo Pocket Color, com o valor de antes, correu a 1130 MHz (trabalho 8,63) e
  fez o bench recusar o par. A luta foi repetida com o `steady` primeiro, e os dois ficaram iguais (848 e 847 MHz). A
  tabela junta as outras cinco rodadas dela.
- **O limite se repete aqui:** em 3 de 8 quadros seguidos da luta, 1,3% da imagem difere do valor de antes, como no GA36. No Game Gear a
  diferença fica entre 0,2% e 0,6% na cena de estrelas e quase zero na luta de rua; nas duas do WonderSwan não há nenhuma.

### O `ghost` no GA36 (2027-01-02)

O valor `ghost` (tarefa 2.17) contra o de hoje, com o mesmo arquivo do core nos dois lados, do mesmo jeito, mais o
maior tempo sem imagem nova na tela. **O R36S não foi medido.**

| Sistema | Cena | Velocidade | Trabalho, hoje → `ghost` | Clock, hoje → `ghost` (MHz) | Maior espera, hoje → `ghost` |
|---|---|---|---|---|---|
| WonderSwan | abertura com estrelas andando | 100,3% a 100,4% | 7,99 → 10,52 (+32%) | 768 → 1008 | 40,8 → 40,0 ms |
| Game Gear | escolha de arma, com movimento (uma passada) | 100,4% a 100,5% | 3,47 → 4,18 (+21%) | 600 → 656 | 33,0 → 37,2 ms |
| Game Gear | nave, em pausa | 100,4% a 100,5% | 3,20 → 3,04 | 628 → 656 | 34,3 → 34,2 ms |
| Game Gear | luta de rua, quase parada | 100,4% a 100,5% | 3,18 → 3,08 | 628 → 656 | 33,7 → 33,4 ms |
| Neo Geo Pocket Color | nave, parada no fim | 99,8% a 99,9% | 12,98 → 12,85 | 1200 → 1200 | 33,6 → 33,7 ms |

Nenhuma falha de som e 58 C no máximo. A velocidade é cheia em todas, mas **o clock do WonderSwan sobe 31%** com só
1,5% a 2,7% dos pontos mudando por quadro. A causa provável está no código: a linha que tem um ponto mudado é
refeita inteira, e as estrelas tocam quase todas. Comparar por grupo de pontos, e não por linha, deve tirar a maior
parte desse custo. Uma versão assim foi escrita e testada só fora dos cores, e parou ali quando o `steady` virou o
padrão.

**Falta:** uma cena que role a tela inteira, nos três sistemas. A do Neo Geo Pocket Color já usa o clock máximo do
GA36 com o valor de antes (10,8 ms dos 16,7 ms do quadro).

### O que não foi provado

- ColecoVision: usa o mesmo core do MSX, sem medição própria.
- WonderSwan em 24 bits: só o `lume_flicker.h` foi testado nessa profundidade.

## Rastro mais longo nos outros portáteis: o valor `ghost` (tarefa 2.17)

Valor novo no Game Gear, Neo Geo Pocket, Neo Geo Pocket Color e WonderSwan, para o usuário comparar com o de antes (D22
da change `game-integrity-effects`). Não é o padrão: em 2027-01-02 ficou o `steady`. É a conta do `lcd_ghosting` do Gambatte, com o verde em 6 bits
onde o core tem 6. O mesmo `lume_ghost.h` está nos três cores.

Provado no PC, contra a conta feita em ponto flutuante: cada ponto igual em 15 e 16 bits, na imagem ao acaso e dentro
dos três cores. Em 24 bits, que os consoles não usam, 4 pontos em 2,4 milhões arredondam uma metade para o outro lado. Save state
e som iguais com e sem. Um quadro pulado não entra na mistura, como nos outros valores.

Tempo por quadro no PC (x86_64), de hoje → `ghost`:

| Imagem | Neo Geo Pocket | WonderSwan | Game Gear |
|---|---|---|---|
| parada | 10,8 → 2,8 µs | 14,0 → 3,2 µs | 9,8 → 2,5 µs |
| um sprite pisca | 10,9 → 31 µs | 13,5 → 40 µs | 9,9 → 32 µs |
| tudo muda | 11,1 → 145 µs | 13,5 → 172 µs | 10,5 → 135 µs |

A linha que não mudou nos cinco últimos quadros custa só uma comparação. O tempo no GA36 está em "O `ghost` no GA36", acima; o R36S não foi medido.

## Limites que valem para todos

- Amostra pequena por sistema, escolhida entre os jogos do conjunto de teste e não ao acaso: as
  porcentagens descrevem a amostra, não a biblioteca do console.
- O jogador automático vê os primeiros minutos. Em parte da amostra ele repete a mesma tela, e um menu
  que responde ao controle também conta como jogo.
- A medição diz o que a imagem faz, não a velocidade: o custo do filtro é medido nos consoles (3.2).

## Parte 3: os outros sistemas e o inventário de todos

Tarefa 1.2. Duas partes: a medição dos sistemas cujo core não tem efeito nenhum e o inventário de todos os
efeitos que dependiam da tela, em todos os sistemas da imagem.

Nenhum filtro foi escrito nesta tarefa. O Master System ficou sem medição válida (ver "O que falta").

### Método

`tests/effects/measure_candidates.sh` roda poucos jogos, escolhidos por serem os mais prováveis. Como esses
cores não têm opção de mistura, o medidor simula duas sobre as imagens que o core entregou:

- **inteira:** a média dos dois últimos quadros, em todos os pontos;
- **seletiva:** a mesma média, só nos pontos iguais aos de dois quadros antes e diferentes do anterior. O que
  se move quase não se repete assim, e por isso quase não ganha rastro.

Uma rodada de 14.400 quadros (4 minutos) por jogo. Os números só incluem o que chegou a jogo, conferido por
imagem.

### Piscar

| Medida | Neo Geo | CPS-2 | CPS-1 | PC Engine | PlayStation |
|---|---|---|---|---|---|
| quadros de jogo | 77% | 84% | 81% | 57% | 66% |
| alternância de 16 pontos ou mais | **61,4%** | 24,9% | 14,2% | 7,7% | 16,7% |
| alternância de 64 pontos ou mais | **53,0%** | 16,1% | 9,5% | 3,3% | 10,5% |
| pares A A B B | 13,9% | 13,6% | 1,2% | 1,2% | 2,1% |

O que cada mistura faria. A coluna "piscam" é um teto: inclui animação, tremor de tela e textura em movimento.

| Sistema | piscam | mistura | sobra, ciclo de 2 | sobra, ciclo de 4 | sobra, tudo | rastro | quadros com rastro em 5% da tela |
|---|---|---|---|---|---|---|---|
| Neo Geo | 71,2% | inteira | 0% | 94% | 28,0% | 14,8% | 44% |
| Neo Geo | 71,2% | **seletiva** | 0% | 98% | 29,4% | **1,7%** | 12% |
| CPS-2 | 50,7% | inteira | 0% | 77% | 33,6% | 15,9% | 58% |
| CPS-2 | 50,7% | **seletiva** | 0% | 99% | 52,1% | **1,9%** | 13% |
| CPS-1 | 17,7% | inteira | 0% | 69% | 14,0% | 8,9% | 40% |
| CPS-1 | 17,7% | seletiva | 0% | 98% | 21,4% | 0,8% | 4% |
| PC Engine | 10,8% | inteira | 0% | 77% | 35,0% | 3,9% | 14% |
| PC Engine | 10,8% | seletiva | 0% | 99% | 54,0% | 0,4% | 1% |
| PlayStation | 49,9% | inteira | 0% | 78% | 51,6% | 13,7% | 34% |
| PlayStation | 49,9% | seletiva | 0% | 97% | 72,4% | 0,2% | 1% |

**O que as imagens mostram:**

- **Neo Geo: o truque existe e é transparência.** Em todos os jogos de luta medidos a sombra dos lutadores é
  preta, cheia e desenhada quadro sim, quadro não; num deles, a de um lutador num quadro e a do outro no
  seguinte. A mistura a deixa meio transparente, como as fontes descrevem. No ciclo de 4 o que se viu foi
  inimigo que clareia ao ser atingido: aviso, não transparência.
- **CPS-2: o truque existe em parte da amostra.** Letreiros grandes em xadrez trocam a fase do xadrez a cada
  quadro: os pontos cheios de um são os vazios do outro, e a média dá uma transparência exata. O resto é clarão
  de golpe, fundo que pisca num golpe especial e troca de quadro da animação.
- **CPS-1: nenhuma transparência confirmada.** O que pisca é corpo vencido que some, item, personagem invencível
  e personagem queimado, que alterna silhueta preta e fogo.
- **PC Engine: nenhuma transparência confirmada.** Personagem atingido que some e volta, nave que renasce, o
  mesmo personagem queimado, e resto de rolagem.
- **PlayStation: não é truque.** São pontos soltos de textura que trocam de cor quando a câmera se move.

### Pontilhado

Trechos de 7 pontos ou mais, em parte da tela, e os dois casos que a regra da 2.3 não vê, procurados nas
imagens salvas (doze pontos seguidos ou mais; é um localizador, conta textura também):

| Sistema | trechos A B A B, a partir de 7 | um ponto diferente em cada quatro | alternância sobre fundo que muda |
|---|---|---|---|
| PlayStation, como sai de fábrica | 0,91% | 1,21% | 1,45% |
| PlayStation, `pcsx_rearmed_dithering` desligado | **0,03%** | **0,01%** | **0,01%** |
| CPS-2 | 0,32% | 0,63% | 0,45% |
| Neo Geo | 0,22% | 0,54% | 0,43% |
| CPS-1 | 0,14% | 0,31% | 0,28% |
| PC Engine | 0,12% | 0,02% | 0,06% |

- **PlayStation:** o pontilhado é quase todo do console, não do jogo. Ele segue uma matriz de quatro por quatro
  pontos, por isso cai nos dois casos que a regra da 2.3 perde: o filtro pegaria menos da metade. A opção que já
  existe tira os três de uma vez. Lado a lado, sem ela a superfície fica lisa e aparecem manchas leves de cor,
  sem faixas fortes nas cenas vistas. O que sobra é textura pontilhada do próprio jogo, em parte da amostra.
- **CPS-2:** os dois casos existem e são efeito do jogo. O fundo dos medidores é uma malha diagonal, um ponto
  escuro em cada quatro, sobre o cenário (vidro escuro); o céu usa um ponto em quatro no degradê.
- **Neo Geo:** um ponto em quatro em degradês de céu. A alternância sobre fundo que muda, aqui, é **calça
  listrada, medidor em barrinhas e trama de roupa**: desenho que tem de ficar.
- **CPS-1:** o mesmo degradê no céu; o resto é **janela de prédio, papel de parede e grade**.
- **PC Engine:** quase nada; pedra, tijolo e cabelo.
- **Master System:** na única cena vista há xadrez na sombra e na rede, e pontos soltos na grama. Sem número.

**Para quem for ampliar a regra da 2.3:** "um em quatro" de cores próximas parece seguro nas imagens vistas.
"Alternância sobre fundo que muda" também descreve listras de roupa, janelas e medidores; só o vaivém de claro e
escuro ao longo da linha não os separa da transparência.

### PlayStation com o filtro da D19: sem ganho, fica fora (2.15, 2027-01-01)

O core desenha o pontilhado do console como a máquina original: matriz de 4x4, só onde o jogo pede, com
`pcsx_rearmed_dithering` em `enabled`, o padrão do core, que o Lume não muda. Os dois consoles usam o mesmo desenhista
(`gpu_neon`), na resolução do jogo: o dobro vem desligado. O `lume_dither.h` foi comparado no PC, **sem patch no core**: cada
cena parte do mesmo save state e sai com o pontilhado, com o filtro por cima e com a opção desligada, já ampliada para
640x480 com o Suave. Foram 82 cenas com pontilhado, quase todas 3D, mais cenas 2D e menus.

| Medida, média das cenas | Valor |
|---|---|
| força dos pontos no jogo, de 255 | 2,6 |
| a mesma na tela, com o Suave | 1,35 (2,2 nos jogos de 480 linhas, que o Suave quase não amplia) |
| parte dos pontos que o filtro tira | **31%** (16 a 53%) |
| o que o filtro muda fora dos pontos | 1,31, tanto quanto os próprios pontos |
| pontos que o filtro muda: vermelho, verde, azul | **−4,0, −0,9, −3,8** |

- **Por que não serve:** em 99% dos casos os dois pontos vizinhos são tons seguidos de 5 bits, e entre eles não há outro em
  RGB565. A média desce para o mais escuro em vermelho e azul; o verde, com um bit a mais, quase não desce. A área
  juntada perde o tom que o pontilhado fazia e fica mais escura e esverdeada: um céu azul muda de cor, e o degradê volta a ter faixas.
- **No tamanho da tela** os pontos quase não aparecem com o Suave, e a diferença que se nota é a de cor, para pior.
- **Letras e 2D:** letras de menu iguais à vista. Nenhuma transparência em xadrez apareceu nas cenas 2D; esse caso não foi provado.
- **Custo no PC,** com três threads em dois núcleos e o PC ocupado: 0,73 ms por quadro em 512x240, 1,27 em 368x480, e
  1,45 no pior. Não foi medido nos consoles.
- **Pontilhado desligado:** a superfície fica lisa, mas surgem manchas de cor com borda nos degradês escuros e o tom muda.
  Não é claramente melhor. O padrão continua ligado, o que revê a preferência da tabela abaixo.

Um filtro para este console teria de sair em 8 bits por cor, com outra regra, e hoje não há defeito visível que o peça.

### Recomendação por sistema

| Sistema | Recomendação | Risco | Base |
|---|---|---|---|
| Neo Geo | **filtro**: mistura seletiva no `fbalpha2012_lume` | aviso que pisca a cada quadro fica meio transparente; sombra em movimento deixa uma borda | medição, imagem e fonte |
| CPS-2 | **filtro**: o mesmo; a malha dos medidores fica para a regra ampliada da 2.3 | o mesmo | medição e imagem |
| CPS-1 | **nenhum**: desligar a mistura nesta placa, que usa o mesmo core | perder um caso que a amostra não mostrou | medição e imagem |
| PC Engine | **nenhum** | o mesmo | medição e imagem, amostra pequena |
| PlayStation | **nenhum filtro**, e `pcsx_rearmed_dithering` fica ligado (2.15, acima) | desligado: manchas de cor em degradê | medição e imagem |
| Master System | candidato: estender o filtro de pontilhado da 2.3 | letras de um ponto | fonte e uma cena; falta medir |

A mistura seletiva apaga o mesmo piscar de ciclo 2 que a inteira, com cerca de um décimo do rastro. Ela não
resolve o ciclo de 4. Nem o `fbalpha2012` nem o `fbneo` tem opção parecida hoje. **O custo nos consoles não foi
medido**, e nenhum efeito pode custar quadros: ele decide se o filtro sai ligado de fábrica.

### O filtro de pontilhado nas placas (tarefa 2.15)

O filtro da 2.14, o mesmo `lume_dither.h` do Mega Drive, no `fbalpha2012_lume` (patch 0015), que roda os três
sistemas nos dois consoles. Medido no PC, sobre uma imagem a cada 120 quadros de 9.000, com um jogador automático:

| Medida | Neo Geo | CPS-2 | CPS-1 |
|---|---|---|---|
| imagens | 900 | 675 | 525 |
| pontos mudados, média | 7,8% | 7,0% | 5,6% |
| imagens com mais de 1% mudado | 92% | 89% | 84% |
| tempo do filtro sozinho, média (PC ocupado) | 0,45 ms | 0,54 ms | 0,50 ms |
| tempo do filtro sozinho, a pior imagem | 1,5 ms | 0,9 ms | 0,9 ms |
| quadro inteiro do core, a mais com o filtro (três jogos cada) | 0,7 a 0,9 ms | 0,7 a 1,0 ms | 0 |
| imagens diferentes da referência lenta | 8 | 1 | 0 |
| mudança de vermelho, verde e azul nas áreas juntadas (0 a 255) | -3,0 -1,2 -1,7 | -0,9 -0,3 -1,0 | -0,9 -1,0 -0,2 |
| distância de cor nessas áreas (Lab), média e 95% | 1,1 e 1,6 | 0,8 e 2,2 | 0,8 e 1,3 |
| **entra?** | **sim, desligado de fábrica** | **sim, desligado de fábrica** | **não** |

- **Neo Geo e CPS-2: ganho claro.** Céu, grama, água, fumaça, sombra de rocha, vidro dos medidores e caixas de texto
  transparentes ficam lisos. Letras, números, retratos e barras de energia ficam, nas imagens vistas.
- **CPS-1: fica de fora.** Céu, chão e porta melhoram, mas somem janelas de prédio, barras de janela e a trama de
  uma cortina: são desenho, com a mesma alternância de um ponto. A regra não separa os dois casos.
- **Cor:** a média de dois tons vizinhos de 5 bits arredonda para baixo, e a área juntada escurece um pouco. Uma
  diferença começa a ser vista perto de 2,3; passaram disso 4% das áreas do CPS-2 e menos de 1% das do Neo Geo.
- **Perdas pequenas, vistas:** coluna canelada ganha dentes; a malha ao lado das letras não junta; numa caixa de texto em malha, a perna do meio de um "m" some.
- **Diferenças da referência:** o ponto que pertence a dois trechos ao mesmo tempo; o filtro fica com o primeiro.
- **Provado no PC**, do mesmo save state, 240 quadros: save state e som iguais aos do core sem o patch, com a opção
  ligada, em `half` e desligada; imagem igual à da referência, e a do core sem o patch quando desligada; quadros
  que ninguém vê e carga de estado no meio; as threads acabam com o core.
- **Falta:** jogo de tela em pé (só lido no código: a imagem sai deitada, e as linhas
  do filtro são as do tubo) e a conferência do usuário.

#### Nos consoles (2027-01-02): reprovado, a opção sai desligada nos dois

Só o core, no clock mais alto de fábrica, o jogo mais pesado de cada sistema (escolhido pelo tempo no PC), do
começo, com os mesmos botões; 99% dos quadros, em ms. O limite é 14 ms.

| Console | Sistema | Core de antes | Novo, sem o filtro | Novo, com o filtro |
|---|---|---|---|---|
| GA36, 1200 MHz | Neo Geo | 11,0 e 11,0 | 10,9 e 11,0 | **16,3 e 16,3** |
| GA36, 1200 MHz | CPS-2 | 10,1 e 10,1 | 10,1 e 10,1 | **15,2 e 15,4** |
| R36S, 1296 MHz | Neo Geo | 9,7 e 9,6 | 9,6 e 9,9 | **14,1**, mediana de oito |
| R36S, 1296 MHz | CPS-2 | 8,1 e 8,1 | 8,2 e 8,1 | 12,0 e 12,1 |

- **Sem o filtro, o core novo custa o mesmo que o de antes.** A maior diferença é a média do Neo Geo no R36S, de
  7,41 para 7,47 e 7,54 ms.
- **O Neo Geo no R36S ficou na linha.** As oito voltas, na ordem: 14,43, 13,55, 13,97, 13,89, 14,11, 14,14, 14,48 e
  14,51 ms. As duas primeiras não decidiam, então foram feitas mais seis. Regra da coordenadora, fixada antes de ver
  as seis: mediana das oito até 14,0, nenhuma acima de 15,0 e velocidade cheia no launcher. A mediana deu 14,13:
  reprovado. A regra da sessão era mais dura (nenhuma das seis acima de 14) e também reprovava.
- **O CPS-2 passa no R36S**, mas a opção é uma só para o core. Um padrão por placa fica para a próxima change.
- **O filtro leva** perto de 4,5 ms por quadro no GA36 e 3,5 ms no R36S. O pior segundo do Neo Geo é a abertura da
  placa: 17,7 ms no GA36 e 13,5 ms no R36S.
- **O jogador pode ligar** nos dois consoles, e a escolha dele fica.

Aberto pelo launcher, 40 s do mesmo estado, no clock do governador:

| Sistema | Console | Comparação | Quadros por segundo | Falhas de som | Clock médio (MHz) |
|---|---|---|---|---|---|
| Neo Geo | GA36 | core de antes, e o novo sem o filtro | 59,4 e 59,4 | 0 e 0 | 1104 e 1008 |
| Neo Geo | R36S | sem, com, com, sem o filtro | 59,2, 59,3, 59,1 e 59,2 | 0 nas quatro | 919, 1153, 1162 e 908 |
| CPS-2 | R36S | sem, com, com, sem o filtro | 59,2, 59,2, 59,2 e 59,2 | 0 nas quatro | 1007, 1265, 1276 e 1029 |

- No R36S o filtro mantém a velocidade, mas pede perto de 250 MHz a mais nos dois sistemas; no CPS-2 fica quase no clock mais alto.
- As cenas não são iguais até o fim: no GA36 uma volta terminou no fim do jogo e a outra no título, então a
  diferença de clock ali não prova ganho. No Neo Geo do R36S a cena começa na abertura da placa.
- **Não medido:** CPS-2 pelo launcher no GA36, os jogos leves e o filtro ligado por 40 s no GA36.

### Inventário

Marcas: **F** fonte publicada; **M** medido neste documento; **C** lido no código do core fixado ou na
configuração de fábrica; **P** palpite, sem fonte achada. "Hoje" é sempre C, salvo aviso.

#### Transparência e sombra por piscar, e objeto que se reveza

| Sistema | Os jogos contam com isso? | Hoje | Recomendação | Risco para a nitidez |
|---|---|---|---|---|
| Game Boy e Color | sim, F: [persistência e abuso do LCD][nerdly], [IPS que pisca][hackaday], [análise de um caso][zladx] | `gambatte_mix_frames=lcd_ghosting` de fábrica desde 2026-12-30 (`mix` desde 2026-12-28); no Game Boy, a tela verde do core (`TWB64 022`) desde 2026-12-31, escolha do usuário | nada: decisão do usuário (2.10) | rastro fraco de até quatro quadros |
| Game Boy Advance | sim, F: [a mesma lista][nerdly], [lista por jogo][gba] | `gpsp_frame_mixing` ligado de fábrica | nada | o mesmo |
| Game Gear | sim, M | `genesis_plus_gx_lcd_filter=steady` (`blend` até 2027-01-02) | nada além da 2.4 | medido acima |
| Neo Geo Pocket, Color e WonderSwan | sim, M; quase todo em pares A A B B | `ngp_lcd_ghosting` e `wswan_lcd_ghosting` ligados | 2.4 | medido acima |
| MSX | sim, M; quatro sprites por linha, F: [TMS9918][tms] | `bluemsx_tv_persistence` ligado | nada além da 2.4 | medido acima |
| ColecoVision | provável: mesmo chip de vídeo, F; jogos não medidos | o mesmo core e opção | nada | o mesmo do MSX |
| SG-1000 | provável: mesmo chip, F; jogos P | nada: o filtro do core só vale no Game Gear | medir; se confirmar, liberar a mistura que já existe | rastro de um quadro |
| Master System | revezamento de sprites, F: [fórum][smsflick]; transparência P | nada; `no_sprite_limit` desligado | medir antes | rastro; avisos firmes |
| Atari 2600 | sim, F: [revezamento e telas planas][a26] | `stella_phosphor` automático | nada além da 2.2 | só no jogo detectado |
| NES | sim, M | `fceumm_steady_sprites` ligado (D15) | nada além da 2.9 | medido nos consoles: velocidade cheia em 8 de 8 jogos nos dois; no GA36 o trabalho do jogo é o mesmo (x1,00) |
| Super Nintendo | não sustentado, M | nada | recusado pelo usuário (4.1) | — |
| Mega Drive, Sega CD e 32X | piscar existe, M (teto); transparência por piscar P | nada | nada por enquanto | — |
| Neo Geo | sim, M e F: [wiki de desenvolvimento][neodev], [relato no MAME][haze], [fórum][samsho] | nada | **filtro** (acima) | baixo com a mistura seletiva |
| CPS-2 | em parte, M | nada | **filtro** (acima) | o mesmo |
| CPS-1 | não confirmado, M | nada | nenhum | — |
| Outras placas (`arcade`) | ao menos uma, F secundária: [sombra em quadros alternados][s1943] | nada | a mesma opção do Neo Geo, depois de medir | o mesmo |
| CPS-3 | não achado, P | nada (`fbneo`) | medir se houver queixa | — |
| PC Engine e CD | não confirmado, M; o CD não foi medido | nada; `nospritelimit` desligado | nada | — |
| PlayStation | não, M: o console tem transparência própria | nada | nada | — |
| Nintendo 64 e PSP | não achado, P: transparência própria | nada | nada | — |

#### Cor nova e degradê por pontos alternados

| Sistema | Os jogos contam com isso? | Hoje | Recomendação | Risco para a nitidez |
|---|---|---|---|---|
| Mega Drive | sim, M e F: [guia de gráficos][rasterscroll], [relatos de criadores][crtdb] | `genesis_plus_gx_dither_blend` ligado (2.3) | nada além da 2.3 | medido acima |
| Sega CD e 32X | provável; não medido | o mesmo filtro no Genesis Plus GX e no PicoDrive, ligado | nada além da 2.3 | o mesmo |
| Master System | sim, F: [fórum do core][smsdither]; uma cena vista | **nada**: o filtro só vale para Mega Drive e Sega CD | medir e, se confirmar, **estender o filtro** | letras de um ponto |
| PC Engine e CD | a TV misturava as cores, F: [relato de criador][crtdb]; trechos longos quase não há, M | nada; o core não tem opção | nada | tijolo e pedra mudariam |
| PlayStation | sim, M e F: [pontilhado previsto pela Sony][crtdb], [projeto que o remove][undither] | `pcsx_rearmed_dithering` ligado: desenha o pontilhado do console, sem juntá-lo | **opção que já existe**, com fotos (acima) | manchas leves de cor |
| Neo Geo | sim, F: malha de um ponto em dois, [wiki][neodev]; degradê de um em quatro, M | `fbneo-dither-blend` ligado (2.15) | nada além da 2.15 | medido acima |
| CPS-2 | sim, M: malha dos medidores e degradê de um em quatro | o mesmo filtro, ligado (2.15) | nada além da 2.15 | o mesmo |
| CPS-1 | degradê, M; o resto é textura | nada | nada: visto na 2.15 e deixado de fora | janelas, grades, papel de parede |
| Super Nintendo, 512 colunas | sim em poucos jogos, F: [lista][snesmodes] | o core já junta o "pseudo 512", M | nada | — |
| NES | arte pensada para a TV, F: [relatos][crtdb]; sem caso medido | `fceumm_ntsc_filter` desligado | nada: esse filtro borra a tela toda | — |
| MSX, ColecoVision e SG-1000 | P: só fonte fraca | nada | nada | — |
| Nintendo 64 | o console pontilha e desfaz na saída de vídeo, F: [manual][n64vi], [análise][n64filter] | o Glide64 não desenha esse pontilhado | nada | — |
| Atari 2600 | não, segundo fórum da área | — | nada | — |
| Portáteis | não achado, P | — | nada | — |

#### Sujeira de borda que a TV escondia

| Sistema | Os jogos contam com isso? | Hoje | Recomendação | Risco |
|---|---|---|---|---|
| NES | sim, F: [área visível][nesover], [colunas com defeito na rolagem][nesmirror] | 8 colunas à direita, 16 linhas em cima e 8 embaixo de fábrica, como um zoom que ocupa 630x480 sem esticar (usuário, 2027-01-02, `fceumm_overscan_*`) | não cortar a esquerda de todos: há jogo que escreve o placar a partir da coluna 0. O corte de um jogo só fica no arquivo de opções dele, no cartão | a coluna que alguns jogos apagam à esquerda aparece como barra lisa |
| Master System | sim, coluna da esquerda, F: [fórum][smsbar] | `genesis_plus_gx_left_border=left border` de fábrica (2.16): 248 colunas quando o jogo apaga a coluna | nada | a imagem fica 8 colunas mais estreita, com o mesmo formato de ponto |
| PC Engine e CD | sim, F: [fórum][pceover]; o Mednafen mostra as [linhas 4 a 235][pcedoc] | linhas 4 a 235 de fábrica (2.16) | nada | jogo que usa a altura toda perde 8 linhas |
| Neo Geo | sim, F: [304 de 320 colunas][neoedge], [relato no MAME][neoedge2] | 304 colunas em todos os jogos (2.16, opção `fbneo-neogeo-crop-sides`) | nada | — |
| Nintendo 64 | faixa preta e restos no canto, F: [fórum][n64over] | sem corte: o Glide64, que vai na imagem, não tem opção (só o ParaLLEl-RDP, o Angrylion e o GLideN64) | nada (2.16) | — |
| Atari 2600 | barras pretas à esquerda, F: [fórum][hmove] | `stella_crop_hoverscan` desligado | nada: a barra também aparecia na TV | — |
| MSX e ColecoVision | borda sem desenho | `bluemsx_overscan` automático, patch do projeto | nada | — |
| PlayStation | P | `show_overscan` desligado, centralização automática | nada | — |
| Mega Drive e Super Nintendo | não achado, P | `overscan` desligado; o Super Nintendo sem opção | nada | — |

**Medido no PC (2.16, 2027-01-01).** Dois exemplares do núcleo fixado, com os mesmos botões, sem e com o corte:
a imagem cortada é igual, ponto a ponto, ao miolo da imagem inteira, e o save state é igual.

- **NES** (10 jogos): 248x224 em `8:7 PAR`, formato de 1,306 para 1,265; estado igual nos 10. Nenhum texto nem
  medidor cortado à direita (num deles o texto acaba exatamente na coluna 248). Num jogo, a faixa de cor errada na borda
  direita durante a rolagem sai. À esquerda não apareceu cor errada em nenhum; em 2 a coluna que o jogo apaga se vê como
  barra lisa. Com 8 de cada lado, um jogo perde a primeira letra de três rótulos do placar.
- **Master System** (1 jogo): o formato vai de 1,524 para 1,476. Game Gear (97 jogos) e Mega Drive (5 jogos) não
  mudam um ponto; o núcleo só corta no modo Master System. Sega CD não foi medido: o corte passa por fora dele
  no código.
- **PC Engine** (10 jogos, 3 em tela branca nos dois lados): 256x232, formato de 1,215 para 1,257, mesmo formato
  de ponto. Nenhum texto nem medidor cortado nos 7 que desenharam.
- **Neo Geo** (12 jogos, 4 em 320 colunas): 304x224 em 4:3; os 8 que já saíam em 304 não mudam um ponto.
  Medidores e placar inteiros.

#### Outros

| Efeito | Sistemas | Os jogos contam com isso? | Hoje | Recomendação |
|---|---|---|---|---|
| Ponto que não é quadrado | consoles de mesa | sim, F: [o caso do CPS-1][sf2]; o valor exato é [discutido][par] | `screen_aspect` 4:3 nos sistemas de mesa; a proporção do jogo nas placas | nada |
| Entrelaçado de altura dobrada | Mega Drive (raro), F: [tela de dois jogadores][sonic2] | sim, poucos | `render` em "single field": metade das linhas por quadro | comparar com "double field" por imagem |
| Entrelaçado | PlayStation, Super Nintendo | no PlayStation, parte da amostra joga em 480 linhas, M; no Super Nintendo nenhum quadro, M | automático no PlayStation | nada |
| Cor exagerada para LCD escuro | Game Boy Advance | sim, F: [emulação de cor][near] | `gpsp_color_correction` desligado, porque troca o tom; `gpsp_soft_colors` em `light` de fábrica desde 2026-12-31 | nada: escolha do usuário entre três níveis (D17 da `game-integrity-effects`) |
| A mesma coisa | Game Boy Color | a tela misturava os tons, F: [emulação de cor][near] | `gambatte_gbc_color_correction` desligado e `gambatte_gbc_soft_colors` em `light` de fábrica desde 2026-12-31 | nada: a mesma escolha (D17) |
| A mesma coisa | Neo Geo Pocket Color, WonderSwan Color e Game Gear | P: a [mesma fonte][near] diz que não há filtro bom para os dois primeiros | nada | nada |
| Troca rápida de cores que contava com tela lenta | todos | não achado, P | a mistura, onde existe, já suaviza | nada |
| LCD lento | PSP | não achado, P | nada | nada |
| Doom, LÖVE e ports | — | feitos para monitor ou para o próprio console, P | — | nada |

### Por onde começar

Do mais barato ao mais caro:

1. Opções que já existem: `gambatte_mix_frames` (Game Boy e Color; **feito na 2.10**) e a borda esquerda do Master System.
2. Opções que pedem fotos antes: `pcsx_rearmed_dithering`, bordas do NES e do PC Engine, cor do Game Boy
   Advance, "double field" do Mega Drive.
3. Filtro que já existe e pode ser estendido: pontilhado no Master System; com a regra ampliada, CPS-2 e
   Neo Geo.
4. Filtro novo: mistura seletiva no `fbalpha2012_lume`, para Neo Geo e CPS-2. **Feito na 2.8**: 13 µs por quadro
   no PC, numa imagem de 320x224.

### O que falta

- **Master System:** a amostra é mínima e o jogador automático não chegou a jogo. Os números dela foram
  descartados.
- **Neo Geo:** parte da amostra não abriu no PC (`VIDEO RAM ERROR` na partida, ou o core encerrado por instrução
  inválida), sem causa conhecida. Não se sabe se acontece nos consoles.
- **PC Engine:** metade da amostra ficou de fora: tela branca na partida, ou o jogador automático preso.
- **CPS-1:** um candidato travou no meio e está fora dos números; as imagens dele foram vistas.
- O custo da mistura seletiva nos consoles e a conferência do usuário.
- Uma rodada só, por poucos minutos, com poucos jogos escolhidos: descreve a amostra, não a biblioteca.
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
[n64over]: https://forums.libretro.com/t/n64-games-show-thick-black-borders-vertical-squashing/49840
[pceover]: https://forums.libretro.com/t/mednafen-pce-fast-with-overscan-visibility/4510
[pcedoc]: https://mednafen.github.io/documentation/pce_fast.html
[neoedge]: https://github.com/MiSTer-devel/NeoGeo_MiSTer/issues/65
[neoedge2]: https://mametesters.org/view.php?id=4494
[hmove]: https://atariage.com/forums/topic/83289-the-hmove-artifacts/
[sf2]: https://fabiensanglard.net/sf2_sheets/
[par]: https://forums.libretro.com/t/correct-geometry-aspect-ratio-for-different-systems/1502
[sonic2]: https://tcrf.net/Notes:Sonic_the_Hedgehog_2_(Genesis)
[near]: https://archive.ares-emu.net/near.sh/articles/video/color-emulation.html
