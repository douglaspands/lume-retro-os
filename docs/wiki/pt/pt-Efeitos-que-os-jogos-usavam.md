# Efeitos que os jogos usavam

> **Em teste.** Os efeitos estão no sistema e ainda estão sendo provados nos consoles (só o do Game Boy Advance já vinha sendo usado). O que ficar pesado ou estranho pode mudar de padrão.

Muitos jogos contavam com a tela da época para formar a imagem: a tela lenta dos portáteis, o fósforo da TV de tubo, um ponto sim e um ponto não que o cabo da TV juntava, um sprite desenhado quadro sim, quadro não para parecer transparente. Numa tela moderna, isso vira algo piscando ou listrado. O Lume devolve o efeito que o jogo esperava, **ligado de fábrica**, e deixa o resto da imagem nítido. Linhas de varredura, grade de LCD e tela curva não entram.

## Suavizar não é a mesma coisa

A linha **Suavizar** do [menu do jogo](pt-Menu-do-jogo) (Desligado ou Suave) muda só o visual da imagem ampliada: é gosto seu. Os efeitos desta página são parte do jogo e ficam ligados com o Suavizar em qualquer valor.

## O que cada console tem

| Console | O que o efeito devolve | Opção do emulador | Para desligar |
|---|---|---|---|
| NES | sprites que se revezam ou piscam para parecer transparentes ficam firmes, sem rastro | Steady Sprites | disabled |
| Mega Drive, Sega CD | sombras, água e vidros desenhados com pontos alternados | Juntar o pontilhado (transparência da TV) | disabled |
| Sega 32X | o mesmo | Juntar o pontilhado (transparência da TV) | disabled |
| Game Gear | a tela lenta do portátil | LCD Ghosting Filter | disabled |
| Game Boy, Game Boy Color | a tela lenta do portátil | Interframe Blending | disabled |
| Game Boy Advance | a tela lenta do portátil | Interframe Blending | disabled |
| Neo Geo Pocket, Neo Geo Pocket Color | a tela lenta do portátil | Persistência da tela LCD | disabled |
| WonderSwan, WonderSwan Color | a tela lenta do portátil | Persistência da tela LCD | disabled |
| MSX, MSX2, ColecoVision | o fósforo da TV de tubo | Persistência da TV | disabled |
| Atari 2600 | objetos que o jogo reveza porque o console não desenhava todos de uma vez | Phosphor mode | off |
| Neo Geo, CPS-2 | sombras e letreiros transparentes, desenhados quadro sim, quadro não | Join what is drawn on every other frame… | disabled |

Os nomes das opções aparecem como o emulador os traz; alguns só em inglês.

O que um efeito não resolve: no NES, um objeto que troca de desenho enquanto pisca continua piscando. O que pisca devagar de propósito (o personagem atingido, por exemplo) em geral continua piscando.

## Desligar um efeito

1. Ligue **Configurações → Games → Menu completo**, abra o jogo e aperte **Fn + B** (menu do RetroArch).
2. No Menu rápido, abra **Opções do núcleo** (Core Options).
3. Mude a opção da tabela.

A escolha é do emulador: vale para todos os jogos que ele abre.

## Game Boy e Game Boy Color: menos tremor

De fábrica, a opção **Interframe Blending** fica em **LCD Ghosting (Accurate)**, que imita a tela do portátil. O que o jogo desenha quadro sim, quadro não, para parecer transparente, ainda treme um pouco: cerca de um terço da força. Para não tremer nada, mude a opção para **Simple**.

## Game Gear, Neo Geo Pocket e WonderSwan: o mesmo rastro

De fábrica, estes portáteis também usam o atraso do Game Boy Color, o valor **ghost**. O que se move deixa um rastro mais longo e mais fraco, e o que o jogo desenha quadro sim, quadro não ainda pisca um pouco. Para um rastro menor e nenhum piscar ali, troque a opção para **blend** no Game Gear, ou **enabled** no Neo Geo Pocket e no WonderSwan.

## Transparência firme

No Neo Geo Pocket, no WonderSwan, no Game Gear, no MSX e no ColecoVision, a mesma opção tem um valor a mais, **steady** (transparência firme). Ele junta também o que aparece por dois quadros e some por dois, que o padrão ainda deixa piscar. Não vem ligado, porque também deixa meio transparente o personagem que pisca depois de um golpe.
