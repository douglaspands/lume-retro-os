# Lista de consoles e jogos

## O Dock

O Dock é a primeira tela: uma fila de ícones que gira com ◀ ▶. Embaixo do ícone em foco aparecem o nome e quantos jogos ele tem. **A** entra.

![O Dock](images/pt/dock.png)

A ordem é:

- **Favoritos** (a estrela), sempre primeiro;
- os **consoles que têm jogos** no cartão (um console sem jogos não aparece). Cada console tem a sua cor e a sua sigla; o tema "Lume Marcas" mostra a cor da marca e os logos que você puser no cartão;
- **Fotos**, com as fotos tiradas nos jogos, só quando há ao menos uma (ver [Fotos](pt-Fotos));
- **Configurações** (a engrenagem), por último.

![Favoritos no Dock](images/pt/dock-favorites.png)

No topo ficam o Wi-Fi e o Bluetooth (quando ligados), o relógio e a bateria. No rodapé, as dicas dos botões, com o **Fn Menu** (o toque no Fn abre o menu do sistema).

## A grade de jogos

![A grade de jogos](images/pt/games.png)

- O direcional move o foco; **L1 / R1** pulam uma parte da lista (mais longe se repetir rápido).
- Embaixo aparecem o nome do jogo em foco e a posição na lista.
- **A** abre o [menu do jogo](pt-Menu-do-jogo).
- **B** volta ao Dock.
- Um jogo com opção própria (emulador, aspecto ou shader só dele) ganha um ponto no canto da capa.

As capas e os nomes vêm das listas do EmulationStation (`gamelist.xml` e a pasta de imagens de cada console), se você as tiver no cartão; sem elas, o Lume desenha uma capa com o nome do arquivo.

## Busca (X)

**X** na grade abre o teclado na tela. Digite parte do nome: a busca ignora maiúsculas e acentos e exige todas as palavras. **OK** ou **B** fecha o teclado e deixa a lista filtrada; **B** de novo limpa a busca.

![Busca](images/pt/games-search.png)

## Opções do console (Y)

**Y** na grade abre as opções do console inteiro: o padrão de todos os jogos dele.

![Opções do console](images/pt/console-options.png)

- **Emulador**, **Aspecto**, **Suavizar**, **Shader** e **Desempenho**: ◀ ▶ mudam o valor. Valem para todo jogo do console que não tem escolha própria.
- **Limpar opções dos jogos**: apaga as escolhas feitas jogo a jogo neste console (o número mostra quantos jogos têm).

A ordem de quem vale é sempre: **o jogo**, depois **o console**, depois **o padrão do Lume**.

O Lume escolhe, para cada console, um emulador que roda bem nos dois aparelhos. Só os consoles de arcade e o Nintendo 64 têm alternativas, porque alguns jogos só rodam num deles.

## Favoritos

No [menu do jogo](pt-Menu-do-jogo), **Incluir em favoritos** põe o jogo na lista Favoritos do Dock; **Remover dos favoritos** tira.
