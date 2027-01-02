# Design

## Context

O que os cores fazem hoje, lido no código das versões fixadas:

- **Genesis Plus GX** (Game Gear, Mega Drive, Master System, SG-1000, Sega CD): `genesis_plus_gx_lcd_filter`,
  desligada, guarda 80% do brilho anterior quando o ponto escurece e troca na hora quando clareia
  (`RENDER_PIXEL_LCD`). `config.lcd` não olha o sistema. O filtro lê o quadro anterior do próprio buffer de
  imagem.
- **Stella** (Atari 2600): fósforo com `max(atual, anterior × 60%)`. O modo `auto` do core libretro é o
  "por ROM" do Stella: liga só nos cartuchos marcados na tabela interna (cerca de 670 das 3.661 entradas). O
  Stella tem também um modo que detecta a alternância durante o jogo (`enableAutoPhosphor`), que o core
  libretro não oferece.
- **PicoDrive** (32X): nenhuma opção de imagem desse tipo.
- **FCEUmm** (NES) e **Snes9x 2005** (Super Nintendo): nenhuma mistura. O FCEUmm tem um filtro NTSC, que
  borra a tela inteira.

Fontes de que os jogos usavam a tela:

| Sistema | O que faziam | Fonte |
|---|---|---|
| Atari 2600 | objetos em quadros alternados | [AtariAge](https://forums.atariage.com/topic/195260-multiplexing-and-modern-flat-panel-tvs/); a própria tabela do Stella |
| Mega Drive | pontos ou colunas alternadas, juntados pelo vídeo composto | [Raster Scroll](https://rasterscroll.com/mdgraphics/graphical-effects/transparency/) |
| Game Gear | tela lenta; jogos piscavam cores ou sprites contando com ela | [SMS Power](https://www.smspower.org/forums/20164-OpenSourceGameGearScreenReplacementPicoGGLCD); [RetroBat](https://wiki.retrobat.org/systems-and-emulators/supported-game-systems/portable-game-consoles/sega-portable-game-consoles/game-gear) |
| NES | sprites que piscam para parecer transparentes | [TASVideos](https://tasvideos.org/Forum/Posts/285960) |
| Super Nintendo | modo de 512 colunas em poucos jogos | [fórum do libretro](https://forums.libretro.com/t/a-better-snes-hi-res-blend-shader/1800) |

São fóruns e guias, não documentação dos fabricantes. A 1.1 mede nos jogos antes de fechar os valores.

## Goals / Non-Goals

**Goals:**
- A transparência que o jogo montava com a tela aparece como transparência.
- A imagem que não usa o truque sai igual à de hoje, ponto a ponto.
- Velocidade cheia nos dois consoles.

**Non-Goals:**
- Imitar de fábrica a aparência de uma TV ou de um LCD. As linhas escuras da D24 são só por escolha do usuário.
- Mudar save state, som ou partida a dois.

## Decisions

### D1. No core, e não por shader
Como nos outros sistemas: custa pouco, não depende do driver de vídeo e a opção fica no menu do core. Um
shader pegaria a imagem já pronta e valeria por core, não por sistema.

### D2. Game Gear: a opção do core, limitada ao Game Gear
O patch faz `config.lcd` valer só com `system_hw` de Game Gear, e o arquivo de fábrica liga a opção. Com
80% o rastro pode ser longo demais num jogo rápido: a 2.1 compara esse valor com a mistura de meio a meio
dos outros portáteis, nas mesmas cenas, e o usuário escolhe pela imagem. O valor da mistura entra na mesma
opção.

### D3. Atari 2600: tabela do Stella e detecção
O jogo marcado na tabela continua com o fósforo desde o começo. Nos outros, o modo `auto` do core passa a
usar a detecção do Stella, que liga quando a imagem alterna e desliga quando para. Ligar sempre foi
descartado: deixaria rastro nos jogos que não alternam. `on` e `off` continuam forçando.

O Stella já pede um clock alto no GA36 (P-114): o custo é medido lá primeiro.

### D4. Mega Drive, Sega CD e 32X: só o padrão alternado
Um ponto só muda quando faz parte de um trecho que alterna duas cores na horizontal (A B A B…) com um
comprimento mínimo; ele recebe a média das duas. É o que o cabo de vídeo fazia, porque dois pontos vizinhos
cabiam no mesmo trecho do sinal. Cobre o xadrez e as colunas.

Regra fechada com a medição da 1.1 (`docs/tuning/screen-effects.md`): o trecho tem **7 pontos ou mais** e, além
disso, a linha de cima **ou** a de baixo tem a fase oposta (fora as duas pontas), **ou** as duas cores são
próximas (soma das diferenças de R, G e B abaixo de 192, em 8 bits por canal). Só o comprimento não protege as
letras, que chegam a 21 pontos, nem os medidores de barrinhas. A regra cobre 95% dos pontos em trechos de 7 ou
mais; colunas de contraste alto sem fase oposta continuam listradas.

O código fica num arquivo só, copiado igual para os dois cores (`lume_dither.h`), e trabalha sobre a imagem
pronta antes de ela ir para a tela. Ele lê também as linhas vizinhas, sempre da imagem original, nunca do
próprio resultado.

O filtro NTSC do core foi descartado: borra a imagem toda, inclusive as letras.

### D8. O efeito não pode custar FPS (usuário, 2026-12-26)
Cada efeito é medido nos dois consoles com o A/B do projeto (`tests/device/tuning_ab.py`): ligado contra
desligado, nos jogos mais exigentes do sistema. Ele só fica ligado de fábrica num console se, com ele, a
velocidade continua cheia, os quadros desenhados não caem e o som não falha a mais. O clock e o uso da CPU a mais
são anotados em `docs/tuning/`. Se não passar, o efeito é otimizado; se ainda assim não passar, sai desligado
naquele console, com a opção no menu, e o usuário é avisado.

### D5. Medir no PC
Um programa no PC abre o core, roda cenas e conta, por quadro, os pontos em que `f[n] = f[n-2]` e
`f[n] ≠ f[n-1]` (alternância) e os trechos A B A B na linha (pontos alternados). No Super Nintendo ele conta
os quadros entregues no modo de 512 colunas. O relatório é **agregado por sistema**, sem nome de jogo,
caminho nem resultado por jogo. As fotos ficam em `cache/` e são apagadas ao fim.

### D6. NES e Super Nintendo só com a decisão do usuário
O NES pisca tanto por escolha do jogo quanto pelo limite de sprites por linha, e tem jogos rápidos em que
a mistura pode deixar rastro. A medição mostra o antes e o depois; sem a decisão do usuário nada muda
nesses dois. Se ele aprovar, a implementação entra como tarefas novas.

**Decisão do usuário (2026-12-26): nenhum filtro nos dois.** No NES, 6,0% dos quadros de jogo alternam, quase
sempre por invencibilidade ou revezamento de sprites, e a mistura dá contorno duplo na rolagem. No Super
Nintendo, nenhum quadro de jogo da amostra usou as 512 colunas, e o core já mistura o "pseudo 512".

**Revisto em 2026-12-27:** o NES ganhou um filtro que age só no rodízio de sprites (D15).

### D9. O piscar de dois quadros sim, dois não também entra (usuário, 2026-12-26)
A 1.1 mostrou que misturar só o quadro anterior não junta o piscar A A B B, quase todo o piscar visto no Neo Geo
Pocket Color e no WonderSwan. A dúvida era quanto a tela original o suavizava; o usuário decidiu que isso não
importa: se o jogo simula a transparência, ela é entregue. A versão nova mistura com o quadro de dois atrás só
nos pontos que se repetem a cada quatro quadros, para não deixar rastro no que se move. Fica atrás de uma opção e
só passa a valer de fábrica depois das fotos (um piscar de aviso, como o do personagem atingido, também fica
firme) e da medição de FPS (D8). *Alternativa:* média dos quatro últimos quadros; mais simples, com mais rastro.

### D10. Procurar o mesmo truque nos outros sistemas (usuário, 2026-12-26)
"Se tiver mais filtros nesse cenario eu quero que eles sejam simulados." O medidor da 1.1 roda também nos
sistemas que ainda não foram olhados: arcade (CPS1, CPS2, Neo Geo), PC Engine, Master System e PlayStation. Só
entra filtro onde a medição mostrar o truque. A busca não é só de transparência: a 1.2 faz também o inventário, por
sistema da imagem, dos outros efeitos que os jogos criavam contando com a tela da época (cor e degradê por
pontilhado, borda que a TV escondia, entrelaçamento, cor compensada para tela escura, proporção do ponto), com fonte
e com o que o core já faz. O resto da imagem continua nítido. O NES e o Super Nintendo seguem como na D6.

### D11. Atari 2600: objeto que aparece em um de cada quatro quadros (usuário, 2026-12-26)

O usuário viu no console que os fantasmas de um jogo do Atari 2600 piscam tanto que é difícil enxergá-los.
O cartucho está na tabela do Stella e o fósforo liga sozinho, mas não basta. Medida no PC, brilho dos
pontos que se alternam a cada 3 ou 4 quadros, do menor ao maior, no trecho do quadro 400:

| Fósforo | Menor | Maior |
|---|---|---|
| desligado | 57 | 196 |
| `auto` (mistura da tabela) | 64 | 196 |
| ligado, mistura 60 | 103 | 196 |
| ligado, mistura 75 | 142 | 198 |
| ligado, mistura 85 | 173 | 202 |
| ligado, mistura 95 | 191 | 213 |

A mistura forte segura o objeto, mas deixa rastro atrás do que se move e junta objetos sobrepostos.
Direção: segurar só o ponto que pisca em ciclo de até quatro quadros, e deixar o resto nítido. O objeto
sai cheio, não apagado, porque o jogo o alterna só por falta de objetos na linha. Se o ganho não aparecer
sem rastro, a alternativa é só subir a mistura no `auto`, com a força escolhida pelo usuário nas imagens.

**Regra final** (`0002-lume-hold-flicker.patch`): a cor que volta ao ponto depois de três ou quatro quadros,
sobre um fundo que está lá no resto do tempo e já estava antes dela, aparece em todos os quadros, cheia. Duas
cores que se revezam meio a meio continuam com a mistura, porque isso é transparência. O objeto que sai do
lugar some em até um ciclo, e o que pisca devagar de propósito continua a piscar. Só vale com a opção em
`auto`; ligado e desligado são os do upstream.

### D12. O efeito do jogo e a suavização não se misturam (usuário, 2026-12-26)
"Cuidado para não misturar os filtros solicitados com o filtro de suavização." São duas coisas:

| | Efeito do jogo (esta change) | Suavização (`picture-smoothing`) |
|---|---|---|
| Para quê | entregar a transparência, a cor ou o degradê que o jogo desenhou | aliviar o serrilhado da ampliação |
| Onde age | no core, na imagem do jogo, antes da ampliação | no RetroArch, ao ampliar para a tela |
| De fábrica | ligado | desligado, salvo onde não custa nada |
| Opção | do core | linha Suavizar do menu |

Uma não serve de remendo para a outra: o efeito é provado com a suavização desligada, e a suavização não conta
como efeito entregue.

Uma cena de um jogo do Mega Drive com os dois casos mostrou o que falta no efeito: o xadrez do degradê sai liso,
mas os passos mais ralos, com um ponto diferente em cada quatro, ficam pontilhados, porque a D4 só reconhece A B A B.
A suavização apenas os disfarça. A 2.6 trata desse padrão no filtro do jogo.

**Continua com cara de Mega Drive** (usuário, 2026-12-26): "evite deixar muito diferente esses acertos, pois
precisa continuar parecendo que é um jogo de megadrive". Por isso só as cores próximas, as do degradê, ficam
lisas. Malha ou coluna de cor forte (sombra, asa, escudo, água, vidro) fica com **metade** do desenho: cada ponto
vai até a metade do caminho para a média. A transparência aparece e a trama do jogo continua lá.

### D13. Mega Drive, Sega CD e 32X: água e vidro em colunas (usuário, 2026-12-26)
O usuário lembrou de uma cachoeira e de um tubo de vidro que no console ficam listrados. Conferido no PC, com o
filtro da D4 ligado: as listras continuam. São dois motivos. A D4 deixa de fora as colunas de contraste alto,
para proteger letras e medidores; e uma coluna sim, outra não é o que está **atrás** da água, com cor que
muda de ponto a ponto, então o trecho nunca é A B A B exato.

Regra nova, ao lado da D4: numa linha, o sinal da diferença entre pontos vizinhos se alterna por 7 pontos ou
mais, e isso se repete nas mesmas colunas por mais linhas do que uma letra ou um medidor tem de altura (ponto de
partida: 10 linhas). Nessa área, e só nela, cada ponto recebe metade dele e um quarto de cada vizinho.

**Regra final** (`lume_columns`): colunas de 7 pontos ou mais por 10 linhas ou mais, e malhas que trocam a cada
linha de 5 pontos ou mais por 4 linhas ou mais. A área achada cresce até 31 pontos para os lados enquanto o
desenho continua, mais fraco. O ponto fica com metade do desenho (D12).

**Não é imitar a TV** ("não quero um console retro simulando a tv, eu quero só que a experiência dos filtros
seja atendida"): nada de borrão, linhas ou cor de tubo. Ponto fora dessas áreas sai igual, e grade, bambu,
madeira e outros desenhos de colunas são casos de teste do que não pode mudar.

### D14. Arcade: só o que se alterna a cada quadro, só no Neo Geo e no CPS2
A 1.2 mostrou que o Neo Geo desenha a sombra dos lutadores quadro sim, quadro não em 61,4% dos quadros de jogo, e
que o CPS2 faz o mesmo com letreiros em xadrez (24,9%). No CPS1 o que pisca é o aviso de golpe ou de item que vai
sumir: tem de piscar, e fica fora. A mistura simples de dois quadros deixaria rastro em 14,8% dos pontos que se
movem; a seletiva deixa em 1,7%:

`ponto = ponto de dois quadros atrás é igual ao de agora ? média com o quadro anterior : o de agora`

Fica no `fbalpha2012` (`0008-join-what-alternates-every-frame.patch`), que é o core dessas placas nos dois
consoles, na opção `fbneo-alternate-frames`, ligada de fábrica. Trabalha numa cópia da imagem; o estado salvo não
muda.

### D15. NES: o rodízio de sprites (usuário, 2026-12-27)
O usuário pediu um caminho melhor para o NES, sem rastro, e aprovou este (revê a D6 só para o NES; o Super
Nintendo continua sem filtro). O aparelho desenha no máximo 8 sprites por linha e 64 por quadro, e os jogos
fazem rodízio: cada objeto aparece quadro sim, quadro não. O filtro não mistura imagens prontas. Ele fica dentro
do desenho de sprites do `fceumm` (`0001-lume-steady-sprites.patch`, `lume_sprites.h`), onde se sabe qual ponto
é sprite e qual é fundo:

- **Sprite que passou do limite da linha:** fica, se aquela mesma linha o mostrou num dos 3 últimos quadros. O que
  o jogo esconde de propósito com o limite continua escondido.
- **Sprite desenhado quadro sim, quadro não:** aparece a meio tom em todos os quadros, na posição para onde ele
  se moveu, então não há rastro.
- **Sprites dos dois quadros que juntos não caberiam em 64:** foi falta de espaço, não efeito. Aparecem inteiros.

O fundo não muda, o que pisca mais devagar continua a piscar, e a emulação e os estados salvos são os mesmos.
A opção é `fceumm_steady_sprites`, ligada de fábrica. Um objeto que troca de desenho enquanto pisca não é
reconhecido e continua a piscar: é o limite aceito, para não arriscar juntar objetos diferentes.

No acervo de teste (325.840 quadros), 64% do piscar de dois quadros sumiu, e os jogos sem o truque saem iguais.
O core da imagem passa a ser o `fceumm_lume`, porque o patch vive na compilação própria.

### D16. Game Boy e Color: o LCD Ghosting do core (usuário, 2026-12-30)
O usuário trocou o `mix` pela opção do próprio core que imita a tela, `lcd_ghosting` (Accurate), sem filtro do Lume. Ele
decidiu depois de ver as imagens lado a lado, sabendo que o piscar de quadro sim, quadro não fica com cerca de um terço
da força, enquanto o `mix` o apaga. É uma exceção dele à regra de entregar o efeito inteiro. Quem quiser zero escolhe
Simple no menu do core. O Fast só entraria se faltasse velocidade no GA36: ele não foi melhor ali (medidas em
`docs/tuning/screen-effects.md`).

Nos cartões que já têm o `mix` anotado, o valor novo entra uma vez, e só se o valor do cartão veio da fábrica; a
escolha do jogador fica (`docs/FRONTEND.md`).

### D17. Game Boy Color e GBA: cores mais suaves, no mesmo tom (usuário, 2026-12-31)
Os jogos foram desenhados para telas escuras que lavavam a cor, e num LCD claro ficam fortes demais. A correção dos
cores imita aquela tela e troca o tom: o vermelho vira rosa e o verde vira oliva. O usuário viu as amostras e escolheu
tirar só um pouco da força, sem mexer no tom: menos croma no OKLab, `croma x (1 - k x raiz(min(croma / 0,25; 1)))`, com
k de 0,2 (`light`, o de fábrica), 0,35 (`medium`) e 0,5 (`calm`). Brilho, tom, cinzas e branco ficam.

- **Game Boy Color** (`gambatte_gbc_soft_colors`): na conversão da paleta, só com jogo de Color. O Game Boy fica com a
  tela verde. Cada cor é calculada uma vez e guardada, porque um jogo pode trocar a paleta a cada linha.
- **GBA** (`gpsp_soft_colors`): uma tabela por ponto, montada ao escolher o nível, depois da mistura de quadros. Tem uma
  entrada para cada valor de 16 bits, e não de 15 como a do core, para não perder o sexto bit do verde que a mistura cria.
- Com a Color Correction do core ligada, ela vence e a nova não soma.
- O cabeçalho `lume_soft_colors.h` é o mesmo nos dois patches (teste de unidade).

### D7. Partida a dois e save state
O efeito trabalha numa cópia da imagem e nunca escreve na memória do jogo. No Game Gear o filtro lê o buffer
de imagem, que não entra no estado; o teste confere que o estado é igual com e sem o efeito.

### D18. Mega Drive, Sega CD e 32X: a cor do degradê sai da região, não de cada linha (2026-12-31)
O usuário viu a imagem riscada num jogo. A causa é do nosso filtro: num degradê pontilhado uma linha tem mais pontos
da outra cor do que a seguinte, e juntar cada linha sozinha produz faixas claras e escuras na horizontal.

- **Degraus:** 8 pontos que se repetem por 24 ou mais, com um a quatro da outra cor, nunca lado a lado, e cores próximas.
  As linhas de cima e de baixo têm de ser lisas ou outro degrau, e não iguais: tijolo, grade e textura ficam.
- **Faixas:** só em volta das linhas em que cores próximas foram juntadas, e só onde a linha é lisa e o claro e o
  escuro se alternam de uma linha para a outra. O ponto fica com a média dele e das duas linhas vizinhas.
- **Colunas e malhas** são procuradas na imagem do jogo, e não na já juntada: a segunda forma deixava linhas soltas.
- **Metade ou inteira:** `enabled` mantém a metade da D12. O valor novo `full` ("Inteiro") junta tudo também nas cores
  fortes. Troca do `full`: janelas de prédio e grades desenhadas em colunas fortes de um ponto também se juntam.
  O padrão continua `enabled` até o usuário escolher.

### D19. Mega Drive, Sega CD e 32X: o melhor do cabo e do tubo, em toda a imagem (usuário, 2027-01-01)
O usuário gostou das cores e da transparência de hoje, mas numa tela de abertura as linhas ainda aparecem pouco
misturadas. Pediu para simular, "num modo geral", o que o cabo amarelo e o tubo faziam de bom: "quero o melhor dela".
Isso revê a D12 (metade do desenho nas cores fortes) e a parte da D13 que recusa qualquer mudança fora das áreas achadas.

O que as fontes dizem:
- No modo de 320 pontos o vídeo composto não consegue separar todos os pontos, e colunas alternadas e longas são as que
  melhor viram transparência; o xadrez mistura um pouco menos ([The case for composite](https://nerdlypleasures.blogspot.com/2015/03/the-case-for-composite.html)).
- A cor anda numa onda de 3,58 MHz que passa pelo mesmo fio do brilho, e a TV separa os dois com um filtro: detalhe
  fino de brilho se perde e a cor de pontos vizinhos se mistura ([NTSC video](https://www.nesdev.org/wiki/NTSC_video)).
- O mesmo cabo estraga letras finas e põe cor falsa nas bordas (as duas fontes). Isso **não** entra.

Três candidatos, comparados no PC antes de escolher:
- **A. Inteira:** o filtro de hoje com `full`, sem código novo.
- **B. Cabo limpo:** em toda a imagem a cor (crominância) se espalha para os lados, como no cabo, e o brilho só é
  filtrado onde o desenho troca de ponto em ponto. Sem arco-íris, e letra e contorno guardam o brilho nítido.
- **C. B com o tubo:** a B, e o feixe mais largo no claro que no escuro entre uma linha e outra, sem linha preta
  visível. Só se aparecer na tela de 3,5 polegadas: o jogo tem 224 linhas e a tela 480, e cada linha ocupa dois pontos.

Linhas pretas desenhadas continuam fora de fábrica: escurecem a tela e são enfeite (regra do projeto).

**A causa das linhas que sobravam (2027-01-02):** não era a metade da D12. `full` mudava os mesmos 10,9% dos pontos da
tela relatada. O sombreado de uma forma redonda tem de 2 a 6 pontos alternados por linha, e a regra pedia 7 ou mais.

**Escolha (coordenadora, 2027-01-02; o usuário confere no aparelho):** a parte do brilho da B, sem espalhar a cor.
- Uma regra nova junta os grupos curtos de pontos que alternam, só entre cores próximas ou dentro de uma malha. Letras,
  medidores e traços finos ficam como o jogo desenhou.
- A cor espalhada fica para a próxima change: ela custa mais 186 µs por quadro no PC (o filtro inteiro custa 249), e no
  32X do GA36 a estimativa passa do custo do filtro antigo.
- A não resolvia a tela relatada. C deixou letras moles, a imagem uns 5% mais clara e o branco estourado: recusada.
- A opção tem três valores: `enabled` é o filtro inteiro, de fábrica; `half` deixa metade do desenho nas cores fortes;
  `disabled` desliga. Um `full` já salvo vale como `enabled`.

Ainda passa: uma letra de 7 pontos com quatro traços, em cor próxima da do fundo, é juntada. Fica para a próxima change.

### D20. O filtro do cabo e do tubo nos outros consoles de mesa e nos arcades (usuário, 2027-01-01)
O usuário pediu o filtro da D19 em todo console de mesa e arcade que ganhar com ele. "Ganhar" é ter desenho que
contava com a mistura (tabela e fontes em `docs/tuning/screen-effects.md`); nos outros a imagem só perderia nitidez.

| Sistema | O desenho contava com a mistura? | Decisão |
|---|---|---|
| Mega Drive, Sega CD, 32X | sim, muito | D19 |
| Master System | sim, mesmo núcleo do Mega Drive | entra (2027-01-02) |
| Saturn | sim: a malha é a transparência mais comum dele | entra, se couber no tempo de cada quadro nos dois consoles |
| PlayStation | sim: o próprio console pontilha o degradê | **fora** (2027-01-02): a média não cabe nas cores da tela e a área junta fica mais escura e esverdeada |
| PC Engine e CD | sim, por relato de criador; pouca medida | **fora** (2027-01-02): o chão pontilhado continua granulado |
| NES | arte pensada para a TV, sem caso medido | **fora** (2027-01-02): ganho pequeno, e borra texto de cor próxima |
| Neo Geo, CPS-2, CPS-1 | sim: malha e degradê de pontos, medidos | entra, na parte que o tubo fazia |
| Super Nintendo | poucos jogos, na tela de 512 colunas, que o núcleo já mistura | fora |
| Nintendo 64 | o console já desfaz o pontilhado na saída | fora |
| Atari 2600, MSX, ColecoVision, SG-1000 | sem fonte boa | fora |

O arcade usava monitor RGB, sem cabo composto: lá a cor não se espalhava pelo cabo, só o ponto de luz do tubo juntava os
vizinhos. Por isso o arcade recebe só a mistura do que alterna ponto a ponto, sem espalhar a cor.

A regra é uma só, num arquivo comum aos núcleos (`lume_dither.h`), com a D8 valendo em cada sistema: sem velocidade cheia, não entra.

### D21. As bordas que a TV de tubo escondia (usuário, 2027-01-01)
Os jogos deixavam nas bordas o que ainda não estava pronto: coluna com a cor errada, peça que aparece de repente, linha
de lixo. A TV escondia isso; o LCD mostra tudo. Cada sistema corta só o que é lixo conhecido, ligado de fábrica e com
opção para desligar.

| Sistema | O que aparece | Corte de fábrica |
|---|---|---|
| NES | cor errada nos lados, sobretudo à direita na rolagem, e lixo em cima e embaixo ([Mirroring](https://www.nesdev.org/wiki/Mirroring), [Game bugs](https://www.nesdev.org/wiki/Game_bugs)) | 8 colunas à direita, 16 linhas em cima e 8 embaixo (usuário, 2027-01-02) |
| Master System | coluna vazia de 8 pontos à esquerda nos jogos que rolam de lado ([fórum](https://www.smspower.org/forums/9222-BarOnTheLeftSideOfTheScreen)) | `left border`, só quando o jogo apaga a coluna |
| PC Engine e CD | lixo na primeira e nas três últimas linhas ([fórum](https://forums.libretro.com/t/mednafen-pce-fast-with-overscan-visibility/4510)) | linhas 4 a 235 |
| Neo Geo | 8 colunas de cada lado fora da área visível ([MiSTer](https://github.com/MiSTer-devel/NeoGeo_MiSTer/issues/65)) | 304 colunas também nos jogos que saem em 320 |
| Nintendo 64 | faixa preta e restos no canto ([fórum](https://forums.libretro.com/t/n64-games-show-thick-black-borders-vertical-squashing/49840)) | nenhum: o Glide64, que vai na imagem, não tem a opção |
| Mega Drive, Super Nintendo | quase nada ([fórum](https://forums.libretro.com/t/games-with-bad-overscan-display-defaults/14468)) | nada |
| PlayStation, Saturn, MSX, ColecoVision, CPS-1 e CPS-2 | nada achado, ou já cortado | nada |

Limites: a Nintendo recomendava não escrever nos 16 pontos de cada lado ([Overscan](https://www.nesdev.org/wiki/Overscan)),
mas há jogo que escreve. A mesma página diz que nem toda TV escondia os lados. O corte vale assim mesmo: o que conta é
tirar o defeito da imagem. O formato do ponto não muda (`8:7 PAR` no NES): a imagem fica um pouco mais estreita onde há
corte, e só o Neo Geo sai em 4:3. O save state e a partida não mudam, porque o corte é só na saída.

**Medido na 2.16, e decidido (coordenadora, 2027-01-01):**

- **NES só à direita.** A premissa das 8 colunas de cada lado não se confirmou: um dos 10 jogos do teste escreve o
  placar e os medidores a partir da coluna 0, e o corte da esquerda tira a primeira letra de três rótulos. À direita
  nenhum dos 10 perde texto nem medidor (o texto desse mesmo jogo acaba na coluna 248), e é ali que aparece a cor
  errada da rolagem. À esquerda não apareceu cor errada; a coluna que o próprio jogo apaga continua como uma barra lisa.
- **NES com zoom (usuário, 2027-01-02).** Saem 16 linhas em cima e 8 embaixo: a imagem de 248x216 ocupa 630x480 da
  tela sem esticar. Conferido em amostras de 55 jogos: nenhum perde texto. Com 16 linhas embaixo, três perdiam. A
  esquerda continua inteira para todos.
- **Corte de um jogo só, no cartão (usuário, 2027-01-02).** A coluna que alguns jogos apagam aparece como um bloco de
  cor à esquerda. Os jogos que apagam a coluna na partida (13 dos 55) têm cada um o seu arquivo de opções (`system/retroarch/config/FCEUmm/<jogo>.opt`)
  com `fceumm_overscan_h_left = "8"`. Muda-se com um editor de texto, sem gerar imagem, e não entra no repositório.
- **Nintendo 64 fora.** As opções de corte do `parallel_n64` são do ParaLLEl-RDP, do Angrylion e do GLideN64. O Glide64,
  que vai na imagem, não tem nenhuma, e criar uma não é sem custo.

### D22. Portáteis que não são Game Boy: três telas para o usuário comparar (usuário, 2027-01-01)
O usuário quer ver, no aparelho, o rastro de hoje (metade do quadro anterior) ao lado do rastro do core do Game Boy
Color, no Game Gear, Neo Geo Pocket, Neo Geo Pocket Color e WonderSwan (os dois, que são um sistema só no catálogo).

- **No core, sem shader:** um valor novo, `ghost`, na opção que cada core já tem. É a conta do `lcd_ghosting` do
  Gambatte: do quadro novo, 0,333 do caminho até o anterior, depois 0,333² até o de antes dele, e assim por quatro
  quadros (pesos perto de 56, 28, 11, 4 e 1%). Um `lume_ghost.h` igual nos três cores.
- **O que se espera ver:** sobra menos do piscar de dois quadros sim, dois não, e o que se move deixa um rastro mais longo
  e mais fraco. O piscar de quadro sim, quadro não, que hoje some, volta fraco: perto de um terço do salto (medido no
  Game Boy, `docs/tuning/screen-effects.md`).
- **No launcher:** linha "Tipo de tela", com "Menos rastro", "Mais rastro" e "Transp. firme" (transparência firme, o valor
  `steady` que já existe, incluído pela coordenadora em 2027-01-02), nas opções do sistema e do jogo. A escolha
  vai como opção do core na abertura, sem gravar no cartão; sem escolha, nada é mandado.
- **Padrão:** a "Transp. firme" (`steady`), nos dois consoles (2027-01-02). O usuário comparou as telas no R36S, gostou de
  todas e deixou a escolha com a coordenadora: o `steady` junta os dois tipos de piscar, deixa quase o mesmo rastro do
  valor de antes, menor que o do `ghost`, e custa no GA36 o mesmo. Limite aceito: uma figura que troca de pose a cada
  dois quadros pode mostrar a pose antiga por cima da nova. Os `.opt` de fábrica e a ordem do catálogo mudam juntos: a linha mostra esse valor como o
  herdado. O usuário viu a imagem no R36S em 2027-01-02 e aprovou ("ficou ótimo").
  Velocidade cheia também no R36S (2027-01-02, `docs/tuning/screen-effects.md`).
- **A linha fica** (usuário, 2027-01-02): não há chave para escondê-la. O catálogo aceita um tipo de tela de um sistema só.
- **Game Boy, Game Boy Color e Game Boy Advance** ficam como estão.

### D23. Linhas da tela, desligadas de fábrica (usuário, 2027-01-02)
Linha nas opções do sistema e do jogo, em todo sistema que roda no RetroArch, com os mesmos quatro valores em todos:
Desligado, Horizontais, Verticais e Pixels separados.

- **Desligado** é o padrão em todos: linha de varredura e grade são enfeite (regra do projeto).
- **O jogador escolhe.** Qual combina com cada tela antiga fica para uma change futura. A lista está num lugar só
  (`Lines`, no `lume-core`), para ganhar um valor ou um padrão por sistema.
- O launcher só manda `lume_lines=rows`, `cols` ou `grid` na abertura. Quem desenha é o patch 0047 do RetroArch.
- **Nome na tela:** "Linhas" em português e "Líneas" em espanhol; com o nome inteiro, "Padrão (Pixels separados)" não
  cabe na linha em 640x480.

### D24. Linhas escuras, só por escolha do usuário (usuário, 2027-01-02)
Pedido: uma opção para ligar linhas escuras, **desligada de fábrica em todos os sistemas**. Nos consoles de mesa e nos
arcades, linhas horizontais entre as linhas do jogo; nos portáteis, uma grade fina que parece a separação entre os
pontos. No mesmo dia ele pediu também só as colunas (`cols`), e que a linha siga a resolução do aparelho original, para
encaixar no jogo. Os três valores valem para todos os sistemas do RetroArch, e o jogador escolhe; o melhor para cada tela
antiga fica para uma change futura. Nenhum jogo precisa disso: é enfeite, e a regra do projeto o deixa fora de fábrica.

**Onde fica:** no RetroArch (patch 0047, chave `lume_lines`: vazio, `rows`, `cols` ou `grid`), e não nos cores nem num shader.
Assim vale para todos os sistemas com um código só, e o jogador a usa junto com a suavização. É uma imagem preta e
transparente sobre o jogo, pela mesma interface das bordas dos portáteis (0034). Essa interface guarda um conjunto de
imagens, então as faixas e as linhas são carregadas juntas. A imagem é refeita só quando muda o lugar, o tamanho ou a
rotação do jogo.

**O desenho.** A escala quase nunca é inteira: 224 linhas em 480 dão 2,14 pontos por linha. Três jeitos, comparados com
imagens geradas:

| Jeito | O que se vê | Decisão |
|---|---|---|
| Linha no lugar exato, repartida entre dois pontos | as linhas somem e voltam pela tela: faixas de contraste a cada 15 pontos | não |
| Linha de um ponto inteiro, mais escura na linha do jogo que tem um ponto a mais | uma linha mais escura a cada sete | não |
| Linha de um ponto inteiro, sempre igual; o que falta escurecer vai, fraco, no ponto anterior | regular em todas as escalas | **sim** |

A conta é feita na luz, e não no valor da cor (expoente 2,2): é ela que o olho soma. Toda linha do jogo perde a mesma
parte da luz, então não há faixa mais clara nem mais escura. No cruzamento da grade vale a mais escura das duas linhas.

**Quanto escurece:** na linha fica 26/32 do valor da cor (`LUME_LINES_DARK`), 63% da luz, um valor só para os três modos. O
primeiro teste, com 20/32, ficou escuro demais para o usuário no R36S; 26/32 foi aprovado por ele (2027-01-02). Perda
média de luz: 17% em `rows` com 224 linhas, 15% em `cols` com 256 colunas, e na grade 18% no Game Boy e 22% no GBA. A
tabela por tamanho está em `docs/CATALOG.md`.

**A resolução do aparelho original.** O libretro não diz qual era; só o tamanho da imagem entregue. Para a maioria dos
cores as duas são iguais. Os que entregam maior têm a conta de volta em `lume_lines_original`, pelo nome do core: Doom,
N64, PlayStation com a resolução melhorada, Tamagotchi de 144 linhas e os filtros NTSC (Mega Drive, Master System, NES e
Atari 2600). É uma regra por core, nunca por jogo.

**Menos de 1,8 ponto da tela por linha do jogo:** não se desenha nada naquela direção, porque não sobra lugar para a parte
clara. Acontece com 448 e 480 linhas, com as europeias de 288, com mais de 355 colunas e com o arcade em pé (224 linhas
em 360 pontos, 1,6 por linha). A lista para o jogador está em `docs/CATALOG.md`. Uma linha a cada duas do jogo caberia, mas seria falsa.

**Onde a conta não fica certa:**
- *Tamagotchi em 192x160:* dois modelos, com pontos de 4 e de 6, saem com o mesmo tamanho. Fica sem linhas.
- *PlayStation com a resolução melhorada ligada* (desligada de fábrica): uma imagem que já era de 480 linhas é igual em
  tamanho a uma de 240 ampliada, e recebe 240 linhas.
- *N64:* os raros jogos de 480 linhas recebem 240, as de um campo da TV.

Um jogo que troca de tamanho a cada quadro fica sem linhas até parar por três quadros, para não refazer a imagem sem fim.

## Risks / Trade-offs

- **[Jogo de NES que usa as colunas do canto]** → fotos de vários jogos antes, e opção para desligar por jogo.

- **[Rastro nos jogos rápidos]** → a mistura é a menor que ainda junta dois quadros; o usuário confere.
- **[Filtro do Mega Drive pega um desenho que era para ser listrado]** → comprimento mínimo, fotos do antes e
  depois, e opção para desligar.
- **[Atari sem folga no GA36]** → medir primeiro; sem velocidade cheia, a detecção não entra lá.
- **[PGO do `picodrive_lume` com código novo]** → o perfil guardado pode não valer para a função nova; o build
  confere os avisos e o perfil é refeito se precisar.
- **[Detecção do Atari que liga e desliga no meio do jogo]** → a detecção do Stella já espera alguns quadros;
  a prova olha se a troca aparece.

## Migration Plan

As opções novas entram pelo caminho dos padrões de fábrica (spec `core-tuning`): uma vez por cartão, sem
apagar o que o usuário mudou. Para voltar atrás, a opção desligada devolve a imagem de hoje.

## Decisões tomadas sem o usuário

| Decisão | Por quê | Onde mudar |
|---|---|---|
| Atari 2600: em auto, o core também percebe a alternância pela própria imagem, além da detecção do Stella (muda a D3) | a detecção do Stella só olha a posição dos jogadores e o fundo; nos testes ela perdeu o sprite que pisca no mesmo lugar, a forma que troca e o míssil que alterna, que são o caso da regra do projeto | patch do aport libretro-stella |
| Arcade: a mistura seletiva entrou nesta change (2.8), ligada de fábrica | a 1.2 mediu o truque na maioria dos quadros de jogo do Neo Geo, e a regra do projeto pede o efeito ligado | opção `fbneo-alternate-frames` |
| Mega Drive: a regra lê as linhas vizinhas e o contraste, não só o comprimento do trecho (muda a D4) | a medição mostrou letras com trechos de até 21 pontos | `lume_dither.h` |

## Open Questions

Nenhuma que mude o que será feito. O valor da mistura do Game Gear (D2) é decidido pelo usuário na 4.2.
