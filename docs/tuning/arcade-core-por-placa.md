# Arcade: o core de fábrica por placa (estudo, 2026-12-30)

**Recomendação:** a placa **M92** passa a abrir no MAME 2003-Plus quando o jogador não escolheu um core
e o arquivo dele serve para o MAME. As outras placas ficam no FB Alpha 2012. A M72 é a próxima
candidata, depois de medir mais um jogo dela. Nada disto está implementado.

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

1. **Partida entre dois consoles:** o catálogo tem o modo no FB Alpha e no FBNeo, e não no MAME. Um
   jogo da M92 deixa de oferecer a partida, a não ser que o jogador volte ao FB Alpha.
2. **States:** os do FB Alpha não abrem no MAME, e o launcher esconde os de outro core. Nas cópias dos
   dois cartões não há nenhum state de arcade hoje.
3. **Recordes e ajustes da máquina:** cada core guarda os seus; recomeçam no MAME.

## Estar na lista não basta

As posições 1 e 5 estão na lista do MAME e não abrem nele, porque a versão do arquivo é outra. Trocar só
pela placa pode transformar um jogo lento num jogo que não abre. O índice do zip resolve: comparado por
CRC com a lista do MAME, ele acertou os 7 jogos conferidos (faltam 2 e 8 arquivos nos dois que não
abrem; nos cinco que abrem, nenhum). O launcher já lê esse índice sem abrir os jogos (`zipnames.rs`).

## Como seria

- **Tabela:** uma lista curta de placas em `arcade_titles.py`, hoje só a M92, cada uma com a medida que a
  justifica. O gerador marca na `arcade-cores.tsv` os romsets dela que os dois cores conhecem (22) e
  guarda os CRCs que o MAME pede. Nenhum jogo é escolhido à mão.
- **Ordem:** escolha do jogador para o jogo, depois a do sistema, depois a placa com o arquivo conferido
  e, por fim, o padrão. Zip que não dá para ler, 7z ou arquivo faltando: fica no FB Alpha.
- **Critério para outra placa entrar:** o FB Alpha passa do tempo em mais de 5% dos quadros em um dos
  consoles, o MAME não passa ou passa bem menos, e imagem e som conferem, em pelo menos dois jogos da
  placa. A M92 entra com um só por não haver outro no conjunto de teste e pela distância entre os cores.

## O que muda nos dois cartões

| Cartão | Jogos na pasta de arcade | Mudam com a M92 | Mudariam também com a M72 |
|---|---|---|---|
| R36S | 11 | 1 (posição 7) | 1 (posição 6) |
| GA36 | 11 | 0: a posição 7 já está no MAME por escolha do jogador | 0, pelo mesmo motivo |

A leitura dos cartões é de 2026-12-30.

**Antes de instalar:** testes da regra e da tabela; a posição 7 pelo launcher no R36S, com velocidade,
som, botões e save state; e o usuário de acordo com a troca, porque ela tira a partida entre dois
consoles desse jogo.
