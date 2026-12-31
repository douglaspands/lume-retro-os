# Arcade: o core de fábrica por placa (2026-12-30)

**Decisão (usuário, 2026-12-30):** a placa **M92** passa a abrir no MAME 2003-Plus quando o jogador não escolheu um core
e o arquivo dele serve para o MAME. As outras placas ficam no FB Alpha 2012. A M72 é a próxima
candidata, depois de medir mais um jogo dela. Provada no R36S em 2026-12-30 (abaixo); falta o GA36.

## Por que a M92

A regra de hoje troca de core só quando o FB Alpha não conhece o jogo. A M92 ele conhece, mas não
alcança a velocidade. Só o core, 1500 quadros, clock máximo, perfil e patches de antes de 2026-12-30;
tempo médio por quadro em ms e, entre parênteses, os quadros acima do tempo:

| Posição | Placa | R36S: FB Alpha | R36S: MAME | GA36: FB Alpha | GA36: MAME |
|---|---|---|---|---|---|
| 7 | M92 | **16,9 (56%)** | 8,4 (5%) | **20,4 (83%)** | 9,0 (5%) |
| 6 | M72 | 12,7 (0%) | 7,8 (0%) | **16,7 (23%)** | 7,9 (0%) |
| 5 | M72 | 13,3 (0,4%) | não abre | 16,8 (0,7%) | não abre |
| 1 | System 16 | 9,7 (0,3%) | não abre | 11,7 (0,3%) | não abre |
| 8, 9, 10 | Konami, três jogos | 6,3 a 9,0 (0%) | 5,9 a 9,4 (0%) | 7,6 a 10,8 (0%) | 5,7 a 9,6 (0%) |

Nas placas da Konami o MAME também costuma ser mais rápido, mas o FB Alpha já cabe no tempo: trocar
não melhora o jogo e tem os custos abaixo. O FBNeo é mais lento que os dois na M92 (18,6 e 24,4 ms).

## Imagem e som

Demonstração de 7200 quadros sem botões, no PC (armv7), com o FBNeo como referência, por ser o mais
novo dos três; um jogo por placa.

- **Imagem:** as 24 amostras mostram as mesmas cenas, cores e camadas nos três cores, na M92 e na
  M72. Na M92 a imagem muda 49,2 vezes por segundo no MAME e 49,5 no FBNeo; no FB Alpha, 40,4.
- **Som:** mesmo timbre e mesmos momentos (curva de volume com correlação de 0,99 na M92 e 0,96 na
  M72). Na M92 o MAME sai 4 dB mais alto que o FBNeo e corta 0,05% das amostras.
- **Aviso:** o MAME mostra um texto de direitos autorais na abertura; o FB Alpha não.

Falta ouvir e jogar no console, e conferir os botões de cada placa. Só um jogo da M92 foi visto.

## O que o jogador perde

1. **States:** os do FB Alpha não abrem no MAME, e o launcher esconde os de outro core. Nas cópias dos
   dois cartões não há nenhum state de arcade hoje.
2. **Recordes e ajustes da máquina:** cada core guarda os seus; recomeçam no MAME.

**A partida entre dois consoles não se perde.** O MAME não tem esse modo, mas o launcher já abre a
partida no core do sistema quando o do jogo não a tem (lume-link 11.10). Sozinho, o jogo da M92 abre no
MAME; na partida, nos dois lados, no FB Alpha, com a velocidade que ele tem hoje.

## Estar na lista não basta

As posições 1 e 5 estão na lista do MAME e não abrem nele, porque a versão do arquivo é outra. Trocar só
pela placa pode transformar um jogo lento num jogo que não abre. O índice do zip resolve: comparado por
CRC com a lista do MAME, ele acertou os 7 jogos conferidos (faltam 2 e 8 arquivos nos dois que não
abrem; nos cinco que abrem, nenhum). O launcher já lê esse índice sem abrir os jogos (`zipnames.rs`).

## A regra

- **Tabela:** uma lista curta de placas em `arcade_titles.py`, hoje só a M92, cada uma com a medida que a
  justifica. O gerador marca na `arcade-cores.tsv` os romsets dela que os dois cores conhecem e
  guarda os CRCs que o MAME pede. Nenhum jogo é escolhido à mão. Dos 29 romsets da M92 no MAME, 5 têm a
  marca de imagem imperfeita dos próprios autores (`GAME_IMPERFECT_GRAPHICS`) e ficam no FB Alpha; entram
  20. O jogo da posição 7 não tem marca.
- **Ordem:** escolha do jogador para o jogo, depois a do sistema, depois a placa com o arquivo conferido
  e, por fim, o padrão. Zip que não dá para ler, 7z ou arquivo faltando: fica no FB Alpha. O zip de um
  clone pode deixar no do jogo principal, na mesma pasta, os arquivos que divide com ele.
- **Custo:** nada no boot nem na varredura dos cartões: só o launcher usa a tabela, ao abrir a primeira
  lista de arcade, e o índice dos jogos não muda (por isso a regra vale também para um cartão já
  indexado). A tabela passa de 159,5 para 162,7 KB. No PC, ler a tabela leva 15 µs, um jogo de outra
  placa 0,3 µs e um da M92 14 µs, uma vez por jogo enquanto a lista não muda. No R36S o custo não aparece: a CPU do
  launcher para abrir o menu pela primeira vez foi de 24 ms na posição 7 e de 29 e 36 ms em jogos de
  outras placas (uma amostra de cada).
- **Critério para outra placa entrar:** o FB Alpha passa do tempo em mais de 5% dos quadros em um dos
  consoles, o MAME não passa ou passa bem menos, e imagem e som conferem, em pelo menos dois jogos da
  placa. A M92 entra com um só por não haver outro no conjunto de teste e pela distância entre os cores.

## O que muda nos dois cartões

| Cartão | Jogos na pasta de arcade | Mudam com a M92 | Mudariam também com a M72 |
|---|---|---|---|
| R36S | 11 | 1 (posição 7) | 1 (posição 6) |
| GA36 | 11 | 0: a posição 7 já está no MAME por escolha do jogador | 0, pelo mesmo motivo |

A leitura dos cartões é de 2026-12-30.

## Prova no R36S (2026-12-30, imagem `20261230-180931`)

Pelo launcher, sem escolha gravada, saves e states na RAM, 40 s por rodada:

| Posição | Placa | Abriu em | Quadros/s do core | Falhas de som |
|---|---|---|---|---|
| 7, sessão 1 | M92 | MAME 2003-Plus | 59,2 | 0 |
| 7, sessão 2, com o state da 1 | M92 | MAME 2003-Plus | 59,2 | 0 |
| 6 | M72 | FB Alpha 2012 | 55,2 (o jogo pede 55) | 0 |
| 8 | Konami | FB Alpha 2012 | 59,2 | 0 |

O state abriu na mesma cena em outra sessão. Moeda, start, direita e tiro (B) respondem; os outros botões
não foram provados. O MAME cobre o meio da tela com o aviso de direitos autorais nos primeiros segundos
de cada sessão.

**Falta:** o usuário jogar e ouvir; e no GA36, velocidade e save state. Lá o jogo já tem o MAME escolhido
pelo jogador, e essa escolha não é mexida.
