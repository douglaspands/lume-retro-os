# Save states e cópias do save

Há dois tipos de save:

- **O save do jogo** é o que o próprio jogo grava (a bateria do cartucho, o cartão de memória). O Lume o grava no cartão ao fechar o jogo e também durante o jogo, poucos segundos depois de ele mudar, para a bateria que acaba não levar o progresso (em teste). Ele passa de um console para o outro.
- **O save state** é uma foto do momento do jogo, que o emulador grava e carrega a qualquer hora, num **slot**. Um save state só funciona no emulador que o gravou e pode não passar entre o GA36 e o R36S.

## A lista de save states

No [menu do jogo](pt-Menu-do-jogo), **Iniciar de um save state** abre a lista dos slots do jogo, com a imagem de cada um e a imagem grande do slot em foco.

![Save states](images/pt/savestates.png)

- **Novo slot**: começa o jogo do início, gravando no próximo slot livre (o Fn + R1 grava nele).
- **Auto**: o estado gravado sozinho ao sair do jogo.
- **Slot 1, Slot 2…**: os estados que você gravou, com a data e a hora.
- **A** abre o jogo no estado em foco, **X** apaga o slot, **B** volta.

![Começar num slot novo](images/pt/savestates-new.png)

Apagar pede confirmação ("Apagar" em cima, **Não** com o foco). O estado e a imagem saem do cartão.

![Apagar um slot](images/pt/savestates-delete.png)

## O slot atual no jogo

Com o jogo aberto, o **slot atual** é o que o Fn + R1 (gravar), o Fn + L1 (carregar) e as linhas do [menu do Fn](pt-Menu-do-Fn-durante-o-jogo) usam. O jogo abre no slot de onde foi iniciado, ou no Slot 1. **Fn + ◀ ▶** (ou ◀ ▶ na linha "◀ Slot N ▶" do menu) trocam o slot: até um slot vazio depois do último usado, e de volta ao Slot 1.

## Cópias do save (antes de jogar com outro console)

Antes de cada partida com outro console, o Lume guarda uma **cópia do save** do jogo (as 5 últimas). Se a partida estragar o seu progresso, dá para voltar.

1. No menu do jogo, abra **Iniciar de um save state**; a última linha é **Cópias do save**, com a data da mais nova.
2. **A** abre a lista, a mais nova em cima.

![Cópias do save](images/pt/link-copies.png)

3. **A** numa cópia pergunta **Voltar a esta cópia?** (a ação em cima, **Não** com o foco). Confirmando, o save atual é trocado pelo da cópia, e o atual vira uma cópia nova: a troca pode ser desfeita.

![Voltar a uma cópia](images/pt/link-restore.png)

## Onde ficam no cartão

- Saves dos jogos: `ROMS/saves/`
- Save states e as imagens deles: `ROMS/states/`
- Cópias do save: `ROMS/saves/.link-copies/`

Para guardar tudo no PC, copie essas pastas.
