# Lista de consoles e jogos

## O Dock

O Dock é a primeira tela: uma fila de ícones que gira com ◀ ▶. Embaixo do ícone em foco aparecem o nome e quantos jogos ele tem. **A** entra.

![O Dock](images/pt/dock.png)

A ordem é:

- **Favoritos** (a estrela), sempre primeiro;
- os **consoles que têm jogos** no cartão, em ordem alfabética (um console sem jogos não aparece). Cada console tem a sua cor e a sua sigla; o tema "Lume Marcas" mostra a cor da marca e os logos que você puser no cartão;
- **Fotos**, com as fotos tiradas nos jogos, só quando há ao menos uma (ver [Fotos](pt-Fotos));
- **Armazenamento** (o cartão), para copiar, mudar de cartão e apagar jogos e saves (ver [Armazenamento](pt-Armazenamento));
- **Configurações** (a engrenagem), por último.

![Favoritos no Dock](images/pt/dock-favorites.png)

No topo ficam o Wi-Fi e o Bluetooth (quando ligados), o relógio e a bateria. No rodapé, as dicas dos botões, com o **Fn Menu** (o toque no Fn abre o menu do sistema).

## A grade de jogos

![A grade de jogos](images/pt/games.png)

- O direcional move o foco; **L1 / R1** pulam uma parte da lista (mais longe se repetir rápido).
- Embaixo aparecem o nome do jogo em foco e a posição na lista.
- **A** abre o [menu do jogo](pt-Menu-do-jogo).
- **B** volta ao Dock.
- Um jogo com opção própria (emulador, aspecto ou suavização só dele) ganha um ponto no canto da capa.

**Com dois cartões** (em teste), os jogos dos dois aparecem na mesma lista. Um jogo que está nos dois aparece duas vezes, uma ao lado da outra, com **SD1** ou **SD2** na capa e depois do nome: cada um tem o seu save, os seus save states e o seu favorito. Um jogo que está em um cartão só não leva marca. Se você tirar o cartão 2, os jogos dele saem da lista e o foco vai para o mesmo jogo no SD1 ou para um vizinho.

As capas e os nomes vêm das listas do EmulationStation (`gamelist.xml` e a pasta de imagens de cada console), se você as tiver no cartão; sem elas, o Lume desenha uma capa com o nome do arquivo.

## Busca (X)

**X** na grade abre o teclado na tela. Digite parte do nome: a busca ignora maiúsculas e acentos e exige todas as palavras. **OK** ou **B** fecha o teclado e deixa a lista filtrada; **B** de novo limpa a busca.

![Busca](images/pt/games-search.png)

## Opções do console (Y)

**Y** na grade abre as opções do console inteiro: o padrão de todos os jogos dele.

![Opções do console](images/pt/console-options.png)

- **Emulador**, **Aspecto**, **Suavizar** e **Desempenho**: ◀ ▶ mudam o valor. Valem para todo jogo do console que não tem escolha própria.
- **Limpar opções dos jogos**: apaga as escolhas feitas jogo a jogo neste console (o número mostra quantos jogos têm). Pede confirmação, com o foco em Cancelar; com o cartão 2 em uso, mostra a contagem de cada cartão e limpa nos dois. Saves e states não mudam.

A ordem de quem vale é sempre: **o jogo**, depois **o console**, depois **o padrão do Lume**.

O Lume escolhe, para cada console, um emulador que roda bem nos dois aparelhos. Só os consoles de arcade e o Nintendo 64 têm alternativas, porque alguns jogos só rodam num deles.

## Consoles que chegaram

> **Em teste.** Estes consoles estão no sistema e ainda estão sendo provados nos aparelhos.

| Console | Pasta em `ROMS/roms/` | Arquivos | BIOS |
|---|---|---|---|
| MSX | `msx` | `.rom` `.mx1` `.dsk` `.cas` `.m3u` `.zip` `.7z` | cartucho não precisa; disquete e fita precisam da original |
| MSX2 (e MSX2+) | `msx2` | `.rom` `.mx2` `.dsk` `.cas` `.m3u` `.zip` `.7z` | como no MSX |
| ColecoVision | `colecovision` | `.col` `.zip` `.7z` | **`coleco.rom`**, obrigatória |
| WonderSwan e WonderSwan Color | `wonderswan` | `.ws` `.wsc` `.zip` `.7z` | não precisa |
| Neo Geo Pocket | `ngp` | `.ngp` `.zip` `.7z` | não precisa |
| Neo Geo Pocket Color | `ngpc` | `.ngc` `.ngpc` `.npc` `.zip` `.7z` | não precisa |
| Tamagotchi | `tamagotchi` | ver [Tamagotchi](pt-Tamagotchi) | não precisa |

Um jogo zipado funciona: um jogo por pacote (um texto junto não atrapalha). Um jogo de vários disquetes precisa de um `.m3u` que liste os discos.

### BIOS do MSX e do ColecoVision

O Lume não traz as BIOS originais; quem fornece os arquivos é você. Eles vão soltos na pasta `ROMS/bios/`, sem subpasta.

- **Cartucho de MSX** abre sem copiar nada, com a C-BIOS livre que vem no sistema. Se a BIOS original estiver em `bios/`, ela vale primeiro.
- **Disquete e fita** precisam da BIOS original. Basta um destes conjuntos completo:
  - MSX2+: `MSX2P.rom` e `MSX2PEXT.rom` (disquete: também `PANASONICDISK.rom`);
  - MSX2: `MSX2.rom` e `MSX2EXT.rom` (disquete: também `PHILIPSDISK.rom`);
  - MSX: `MSX.rom` (disquete: também `PHILIPSDISK.rom`); não serve para a lista do MSX2.
- `MSX2PMUS.rom` é opcional (som FM).
- **ColecoVision** precisa de `coleco.rom` em todo jogo: não há uma livre.

**Com dois cartões**, a BIOS pode estar na pasta `bios/` de qualquer um e serve aos jogos dos dois. O Lume usa a do cartão 1 e, se faltar nele o que o jogo pede, a do cartão 2. Os arquivos de um mesmo conjunto precisam estar todos no mesmo cartão.

Se faltar um arquivo, um aviso aparece no lugar do jogo, com os nomes que faltam; **OK** (A ou B) volta para a lista. Num disquete ou fita dentro de um `.7z` o aviso não aparece.

![Faltam arquivos do MSX](images/pt/bios-missing.png)

No MSX, no MSX2 e no ColecoVision dá para escolher a tecla de cada botão, jogo a jogo: ver [Controles](pt-Menu-do-Fn-durante-o-jogo).

### WonderSwan: jogos deitados e em pé

O WonderSwan tem jogos que se jogam com o aparelho em pé. O Lume **gira a imagem sozinho**; o **Select** (ao soltar) também gira.

| Botão | Jogo deitado | Jogo em pé |
|---|---|---|
| Direcional | direcional X | direção na imagem (Y) |
| Analógico direito | segundo direcional (Y) | direcional X |
| A, B | A, B | X3, X4 |
| Y, X | sem função | X1, X2 |
| L1, R1 | Y4, Y2 | A, B |
| L2, R2 | Y3, Y1 | sem função |
| Start | Start | Start |

### Neo Geo Pocket: os botões

O direcional e o analógico esquerdo movem. **B** (o de baixo) é o A do portátil, **A** (o da direita) é o B, e **Start** é o Option. Os demais não fazem nada.

## PortMaster: jogos de PC no console

A lista **PortMaster** é para os ports, os jogos de PC adaptados para portáteis. O nome diz o padrão que eles precisam seguir: o do [PortMaster](https://portmaster.games). Um jogo de PC copiado direto não abre.

Cada port tem duas partes, lado a lado na pasta `ROMS/roms/ports/`:

| O que | Exemplo | Para que serve |
|---|---|---|
| um arquivo `.sh` | `Meu Jogo.sh` | é o que aparece na lista e abre o jogo |
| uma pasta | `meujogo/` | o programa, os dados e o `port.json`, que diz do que o port precisa |

- O `.sh` fica solto em `ports/`: dentro de uma subpasta ele não aparece.
- O port precisa ter versão para o processador do console: `aarch64` no R36S, `armhf` no GA36.
- Alguns ports pedem os arquivos do jogo original, que você copia para a pasta do port; a página dele no site do PortMaster diz quais.

Se o port não serve para o console ou falta uma peça dele, um aviso na tela diz o motivo.

## Favoritos

No [menu do jogo](pt-Menu-do-jogo), **Incluir em favoritos** põe o jogo na lista Favoritos do Dock; **Remover dos favoritos** tira.
