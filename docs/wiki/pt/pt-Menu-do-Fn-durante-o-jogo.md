# Menu do Fn durante o jogo

## O menu do Lume (toque no Fn)

Com um jogo aberto, **tocar no Fn** pausa o jogo e abre o menu do Lume por cima dele. Outro toque no Fn (ou B) fecha e o jogo continua. Com o menu aberto, os botões não chegam ao jogo.

![Menu do Lume sobre o jogo](images/pt/ingame-menu.png)

| Linha | O que faz |
|---|---|
| **Encerrar jogo** | fecha o jogo e volta ao launcher (pede confirmação) |
| **Reiniciar** | reinicia o jogo do começo (pede confirmação) |
| **Chamar outro console** / **Procurar outro console** | só nos jogos que se ligam a outro console; ver [Jogar com outro console](pt-Jogar-com-outro-console) |
| **Gravar estado** | fecha o menu e grava o estado no slot atual |
| **Carregar estado** | fecha o menu e carrega o estado do slot atual |
| **◀ Slot N ▶** | o slot atual, com a data e a hora dele à direita (ou "Vazio"); ◀ ▶ trocam o slot |

No título ficam o nome do jogo e a hora. O menu lembra a última linha usada enquanto o jogo está aberto.

![O slot atual](images/pt/ingame-menu-slot.png)

As confirmações seguem a regra de sempre: **Sim** em cima, **Não** embaixo com o foco.

![Confirmação de encerrar](images/pt/ingame-end-confirm.png)

Se o emulador travar, o toque no Fn mostra **Forçar fechamento**. Num Port ou num jogo LÖVE o menu só tem **Encerrar jogo**.

## Os atalhos (segurar o Fn)

Segurar o Fn mostra, por cima do jogo, a lista dos atalhos que valem nele, com o slot atual. Soltar esconde. O jogo não pausa.

![Atalhos do Fn](images/pt/ingame-fn-hint.png)

| Atalho | O que faz |
|---|---|
| Fn + B | menu do RetroArch (abre e fecha) |
| Fn + R1 | grava o estado no slot atual |
| Fn + L1 | carrega o estado do slot atual |
| Fn + ◀ ▶ | troca o slot atual |
| Fn + Y | foto da tela do jogo |
| Fn + X | barra de status |
| Fn + Start | encerra o jogo na hora |
| Fn + Volume | brilho |

## Avisos na tela

Depois de gravar, carregar ou trocar de slot, um aviso aparece no canto de baixo, por cima do jogo, que continua rodando:

| Aviso | Quando |
|---|---|
| **Estado gravado** · Slot N · hora, com a imagem nova | gravou |
| **Estado carregado** · Slot N · data | carregou |
| **◀ Slot N ▶** · data ou "Vazio" | trocou de slot |
| **Nada para carregar** | o slot está vazio |
| **Não foi possível gravar** · erro no cartão | o arquivo não mudou |

![Estado gravado](images/pt/ingame-state-saved.png)

![Slot trocado](images/pt/ingame-slot.png)

![Nada para carregar](images/pt/ingame-nothing-to-load.png)

## Barra de status (Fn + X)

Uma faixa no topo com os números do jogo: quadros por segundo, uso e clock da CPU, uso da GPU, memória, temperatura e bateria (nível, consumo e tempo que resta; carregando, o tempo até encher). Fica ligada nos jogos seguintes até outro Fn + X.

![Barra de status](images/pt/ingame-status-bar.png)

## Brilho e volume no jogo

Volume + / − e Fn + Volume mostram a linha do volume (à direita) ou do brilho (à esquerda), como no launcher.

![Brilho no jogo](images/pt/ingame-brightness.png)

## O menu do RetroArch (Fn + B)

O Fn + B abre o menu do próprio RetroArch, limitado ao **Menu rápido**. Para o menu completo do RetroArch, ligue **Configurações → Games → Menu completo**.
