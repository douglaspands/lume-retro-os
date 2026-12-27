# Primeiros passos e botões

## Ligar

1. Ponha o cartão do Lume no slot 1 (o mesmo cartão serve no GA36 e no R36S).
2. Ligue no botão de energia. Aparece o logo do Lume com uma barra de progresso (ver [Boot e escolha da tela](pt-Boot-e-escolha-da-tela-DTB)).
3. Em alguns segundos abre a lista de consoles, o **Dock**.

![O Dock](images/pt/dock.png)

Para pôr jogos: no PC, copie cada jogo para a pasta do console dele no cartão, `ROMS/roms/<sistema>/` (por exemplo `ROMS/roms/snes/`). A partição `ROMS` abre em qualquer PC. As listas se atualizam sozinhas no boot ou em **Configurações → Games → Atualizar listas**.

## Os botões no launcher

| Botão | No Dock | Na grade de jogos | Nos menus |
|---|---|---|---|
| Direcional | gira o Dock | move o foco | sobe e desce; ◀ ▶ mudam o valor |
| A | entra no item | abre o menu do jogo | escolhe |
| B | — | limpa a busca; sem busca, volta ao Dock | volta ou fecha |
| X | — | busca por nome | — |
| Y | — | opções do console | — |
| L1 / R1 | — | pula uma parte da lista | — |
| Volume + / − | volume, em qualquer tela e em qualquer jogo | | |

As listas dão a volta: para baixo no último item vai ao primeiro.

## O botão Fn

O Fn é o botão do sistema, como o botão central de um controle moderno. Tem três gestos:

- **Tocar**: abre e fecha o menu (o menu do sistema no launcher, o [menu do jogo](pt-Menu-do-Fn-durante-o-jogo) durante um jogo).
- **Segurar** (meio segundo): mostra os atalhos que valem naquela tela; soltar esconde.
- **Segurar + outro botão**: faz o atalho.

![Segurando o Fn no launcher](images/pt/fn-hint-launcher.png)

### Atalhos com o Fn

| Atalho | Onde | O que faz |
|---|---|---|
| Fn + Volume + / − | em qualquer tela e jogo | brilho da tela, em passos de 5% |
| Fn + Start | no jogo | encerra o jogo na hora e volta ao launcher (também com o menu aberto) |
| Fn + R1 | no jogo | grava o estado no slot atual |
| Fn + L1 | no jogo | carrega o estado do slot atual |
| Fn + ◀ / ▶ | no jogo | slot anterior / seguinte |
| Fn + Y | no jogo | tira uma foto da tela do jogo (ver [Fotos](pt-Fotos)) |
| Fn + X | no jogo | mostra ou esconde a barra de status |
| Fn + B | no jogo | abre e fecha o menu do RetroArch |

Os outros Fn + botão ficam livres e não fazem nada. Num Port ou num jogo LÖVE, só o Fn + Start vale.

O brilho e o volume aparecem como uma linha fina na borda da tela (o brilho à esquerda, o volume à direita) e somem logo depois do último aperto.

![A linha do brilho](images/pt/brightness-edge.png)

No GA36, o painel pode quebrar a imagem com o brilho muito alto: a parte de cima da linha fica âmbar como aviso. O brilho continua permitido.

## Menu do sistema (toque no Fn, fora do jogo)

Abre por cima de qualquer tela do launcher. Outro toque no Fn, ou B, fecha, e a tela de baixo continua como estava.

![Menu do sistema](images/pt/system-menu.png)

- **Desligar**: pede confirmação.
- **Reiniciar**: pede confirmação.
- **Configurações**: abre as [Configurações](pt-Configuracoes).

Toda confirmação do Lume segue a mesma regra: a ação fica em cima e **Cancelar fica embaixo, com o foco**. Só ▲ ▼ mudam a escolha, e B volta sem fazer nada.

![Confirmação de desligar](images/pt/system-menu-power.png)

## Botão de energia: suspender e desligar

- **Tocar** (soltar antes de 1 s): suspende o console, com o launcher ou com um jogo aberto. O jogo pausa e a tela, a luz e o som se apagam. Outro toque acorda no mesmo ponto, e o jogo continua sozinho. Os outros botões não acordam.
- **Segurar 2 s**: desliga, gravando o que estava pendente.
- **Sozinho, sem uso**: com o launcher parado, a tela escurece depois de 2 min e o console suspende depois de mais alguns minutos (ajuste em **Configurações → Energia**). Nunca com um jogo aberto.

Antes de suspender, o que falta gravar vai para o cartão: acabar a bateria com o console suspenso não perde o save.

## Carregar

Use a porta de carga do console. No R36S, carregue pela porta DC (a porta OTG é a do PC e de outro console). Com a **proteção da bateria** ligada (de fábrica), a carga para num nível escolhido para poupar a bateria; ver **Configurações → Energia**.

Com um jogo aberto, qualquer que seja, quando a bateria chega ao nível de aviso (10%) aparece **Bateria fraca** no canto, por uns segundos, sem parar o jogo (em teste).

## Controle externo

Um controle USB ou Bluetooth com botão central (o botão Xbox, o Home, o PS) usa esse botão como o Fn dele: tocar abre o menu, segurar mostra a dica, central + Start encerra o jogo, e os outros atalhos valem do mesmo jeito. Cada controle conectado é o próximo jogador.
