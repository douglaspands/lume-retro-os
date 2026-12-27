# Design

## Context

Lido no código do `libretro/blueMSX-libretro` em 2026-12-26 (commit
`75de53a3c851e1e951f09add6b59314cdf06b46b`); **nada foi compilado nem medido nos consoles ainda**:

- **Controle padrão (`RetroPad`):** direção, A = botão 1 e B = botão 2. O Start vai para um botão que
  o estado do joystick do MSX não lê, então não faz nada.
- **`RetroPad Keyboard Map`:** setas, A = Enter, B = espaço, X = Ctrl e Y = Graph, sem o joystick.
- **Teclado na tela:** já existe, no Select (direção, A aperta, B solta as teclas presas).
- **Save state:** existe, com 4 MB fixos, e o `DETERMINISM.md` o descreve como exato. A página da
  documentação do libretro, que diz o contrário, está desatualizada.
- **Máquina:** no modo automático, todo `.rom`, `.mx1`, `.mx2`, `.dsk`, `.cas` e `.m3u` abre como
  `MSX2+`. Se faltar algum arquivo dela, o cartucho cai para a C-BIOS (MSX2+, MSX2, MSX, nessa ordem);
  disquete e fita não caem, porque a C-BIOS só abre cartucho.
- **Arquivos:** o core procura `Machines/` e `Databases/` direto na pasta de BIOS (`bios/`).
- **BIOS proprietárias:** `Machines/Shared Roms/` e outras pastas do repositório as trazem.
- **Emulação sem ponto flutuante** e sem recompilador: o custo é CPU de um núcleo.

## Goals / Non-Goals

**Goals:** abrir cartuchos sem o usuário configurar nada; jogar a grande maioria sem teclado;
velocidade cheia nos dois consoles no menor clock possível; nenhuma BIOS proprietária distribuída.

**Non-Goals:** os outros computadores e consoles que o core abre, menos o ColecoVision (D10); ser um MSX para programar; partida
pelo `lume-link`.

## Decisions

### D1. Core `bluemsx`, um build por imagem
Escolha do usuário pela licença. O `fmsx` tem um mapa de teclas pronto, mas só permite uso não
comercial. O upstream não tem lançamento, então fica fixado num commit, como a regra dos cores prevê.
O aport segue o do `prboom` e o `cores_lume.py` gera as variantes.

### D2. Dois sistemas, `msx` e `msx2` (pedido do usuário, 2026-12-26)
Uma lista para o MSX e outra para o MSX2, que leva também o MSX2+, como o Neo Geo Pocket e o Color. Quem
define a lista é a pasta. O core e a escolha da máquina são os mesmos: o MSX2+ abre a grande maioria dos
jogos das gerações anteriores, e um jogo que só abra em outra máquina é resolvido pela opção
`bluemsx_msxtype` por jogo. No `msx2`, disquete e fita não aceitam a BIOS do MSX, que não abre esses jogos.
*Antes:* um sistema só, `msx`.

### D2b. Jogos zipados
Os jogos devem abrir zipados, sem extrair (2026-12-26). O core pede o caminho do arquivo e não bloqueia a
extração (`need_fullpath`, `block_extract = false`), então o RetroArch extrai o jogo e entrega o arquivo
de dentro. Lido no código, a provar no console:

- outro arquivo no pacote (um `.html`, um texto) não pode ser escolhido no lugar do jogo;
- a gravação em disquete vai para a pasta de saves, não para a cópia extraída, que some;
- os saves e o save state têm o mesmo nome a cada abertura.

**Vários disquetes:** o RetroArch abre um arquivo só de cada pacote. A 1.4 confere se um `.m3u` pode
apontar para disquetes zipados; se não puder, o `LEIA-ME` diz que esses ficam soltos, com o `.m3u`.

### D3. Perfil combinado, num patch do core
Um remap do RetroArch não resolve: ele liga um botão a um só destino, e aqui o mesmo botão precisa
acionar o joystick **e** a tecla. O patch `0001-lume-gamepad.patch` acrescenta a opção
`bluemsx_lume_pad` (`both`, `joystick`, `keyboard`), lida também com o jogo aberto.

Mapa proposto do perfil `both`, a confirmar jogando (tarefa 4.2):

| Botão | Joystick | Tecla do MSX | Para quê |
|---|---|---|---|
| Direção | direção | setas | andar e menus |
| A | botão 1 | espaço | tiro, começar |
| B | botão 2 | — | segunda ação |
| X | — | M | segunda ação nos jogos só de teclado |
| Y | — | N | terceira ação nos jogos só de teclado |
| Start | — | F1 | pausa em muitos jogos |
| L1 | — | F2 | escolher a arma, em muitos jogos |
| R1 | — | F3 | escolher o equipamento, em muitos jogos |
| L2 | — | F4 | rádio e outras telas do jogo |
| R2 | — | F5 | continuar |
| L3 | — | 1 | escolha de menu |
| R3 | — | Enter | confirmar |
| Select | — | — | teclado na tela |

*Mudança do usuário (2026-12-26):* faltavam botões para F2, F3 e F4, que jogos de ação usam para arma, equipamento e
rádio. Eles entram em L1, R1 e L2, com o F5 no R2 (`0010-lume-function-keys.patch`); o 1 e o Enter vão para L3 e R3, e
o Esc fica só no teclado da tela.

As funções de X, Y, L e R vêm do conhecimento geral dos jogos de MSX, **não de medição**. Só a direção,
o A, o Start com função e o Select são requisito; o resto muda na prova sem alterar a spec.

Perfil `joystick`: o mapa acima, com a direção e o A só no joystick. Perfil `keyboard`: a direção e o A
só nas teclas, e o B no Graph. O teclado físico e o da tela continuam somando às teclas do controle, e
o segundo jogador fica no joystick da porta 2.

Um mapa único não serve a todos os jogos: a mesma tecla é arma num e pausa em outro. O mapa por jogo, antes
fora do escopo, entrou a pedido do usuário (2026-12-26) e está no D11. Este mapa continua o padrão.

### D4. Select e o Fn
O Select abre o teclado ao ser apertado, então uma combinação Fn+Select poderia abri-lo por engano. O
patch passa a abrir o teclado **ao soltar** o Select. Se o RetroArch ainda entregar o Select ao core
durante uma combinação do Fn, a correção é no bloqueio dos atalhos, não no core.

### D5. BIOS: a original primeiro, a C-BIOS como reserva
Pedido do usuário (2026-12-26): a BIOS original é o padrão e, sem ela, entra a livre do próprio core,
para o usuário só ter de pôr os jogos.

**Ordem de escolha**, no patch `0002-lume-machine.patch`: MSX2+, MSX2 e MSX originais, a primeira que
estiver completa, e depois as C-BIOS na mesma ordem. O upstream só tenta a MSX2+ e a C-BIOS. Disquete e
fita usam a mesma ordem, sem as C-BIOS.

**Máquinas nossas.** A `config.ini` do upstream para o MSX2+ exige também Kanji, Moonsound e X-BASIC,
que quase nenhum jogo usa; a falta de um deles invalida a máquina. As nossas pedem o mínimo, e sem
emular o Moonsound, o que também tira custo de som. A do MSX2+:

| Arquivo em `bios/` | Exigido para |
|---|---|
| `MSX2P.rom`, `MSX2PEXT.rom` | usar a BIOS original do MSX2+ |
| `PANASONICDISK.rom` | também abrir disquete |
| `MSX2PMUS.rom` | também ter o som FM da BIOS original |

Os dois últimos são opcionais: sem eles, o cartucho continua com a BIOS original. O som FM pode vir da
`cbios_music.rom`; se isso funciona junto da BIOS original se confere na 1.4.

**Achados da 1.1 no código, para a 1.4:** uma pasta completa do blueMSX que o usuário já tenha guarda a
`config.ini` dela, então Moonsound, Kanji e X-BASIC também precisam ser opcionais no patch; uma fita hoje
cai para a C-BIOS, o que o patch proíbe; a frequência (50 ou 60 Hz) sai do tipo pedido e não da máquina
escolhida, e o patch corrige; o save state já guarda o nome da máquina, mas ninguém o confere ao carregar.
No ColecoVision, sem a `coleco.rom` o core abre o jogo na C-BIOS do MSX: o patch deve recusar com mensagem;
e o `joyMode` (`Src/Board/Coleco.c`) não entra no save state, o que pode trocar a leitura do controle.

**Lugar.** O usuário põe os arquivos soltos em `bios/`, como nos outros sistemas. O core os espera em
`bios/Machines/Shared Roms/`; o patch procura primeiro em `bios/` e aceita também a pasta do blueMSX,
para quem já a tem pronta.

**Na imagem**, uma lista fechada do que entra no semeador (`/usr/share/lume/bios-seed/`): os três
`Machines/… - C-BIOS/` com a licença, as nossas `config.ini` e os `Databases/` do MSX. O `package()`
falha se achar outro arquivo de BIOS. A BIOS original **não pode** vir na imagem, por direitos autorais.

**Limite que fica:** a C-BIOS não abre disquete nem fita. Para esses dois, o usuário precisa da BIOS
original, e o D6 avisa.

### D5b. Save state igual ao dos outros sistemas
O core já serializa, e os recursos do Lume (atalhos, menu do Fn e lista do launcher) passam pelo
RetroArch, então a expectativa é que funcionem sem código novo; a 4.1 prova. O que é próprio do MSX:

- **A máquina faz parte do estado.** Um estado feito com a C-BIOS não serve para a BIOS original. O patch
  grava o nome da máquina junto do estado e recusa um de outra, com mensagem na tela.
- **Tamanho:** 4 MB fixos por estado, com cópia da tela dentro. Medir o tempo de salvar no GA36 e conferir
  que a compressão do RetroArch o reduz no cartão.

### D6. Aviso de BIOS faltando no launcher
O catálogo já lista as BIOS por sistema, mas sem dizer para quais arquivos. O item de `bios` ganha o
campo opcional `extensions`; sem ele, nada muda nos outros sistemas. O `lume-ui` confere antes de
abrir e mostra uma folha com os arquivos e a pasta. A tela passa antes pelo protótipo, com a régua.

Na 2.1 entrou também o campo opcional `set`: os itens do mesmo conjunto são todos necessários e basta um
conjunto completo, o que exprime "qualquer geração completa". Sem nenhum, o aviso pede os do MSX2+.

Num `.zip`, a extensão que vale é a do arquivo de dentro. Se lê-la custar tempo na abertura, o aviso
fica para os arquivos soltos e o `LEIA-ME.txt` diz isso.

### D7. Otimização medida, nesta ordem
1. **Build:** upstream, `_lume` e `_lto_lume`, A/B com a ferramenta de medição do projeto (uso de CPU,
   clock, quadros e falhas de som). PGO só se nenhum der velocidade cheia com folga.
2. **Opções:** corte das bordas (`bluemsx_overscan`, para aproveitar o painel de 640x480), som do
   disquete desligado e `bluemsx_nospritelimits`, que tira o pisca-pisca mas foge do original.
3. **Abertura:** o core lê ao abrir os bancos de dados em XML (cerca de 2,5 MB somados no upstream).
   Medir e, se pesar, instalar só os do MSX.
4. **Clock:** o governor do sistema decide; nenhuma frequência mínima fixa.

Uma opção gráfica só entra com a imagem conferida, não só com os quadros.

### D8. Jogos para a prova
O roteiro abre os jogos pela posição na lista do launcher, sem saber quais são. No conjunto livre entra um
jogo de licença livre, a escolher conferindo a licença. Os documentos registram só se o roteiro passou:
nem nomes de jogos, nem contagens, nem resultados por jogo.

### D9. O MSX no tema do Lume
Pedido do usuário (2026-12-26). Os temas `lume` e `lume-marcas` têm uma cor por sistema, e um sistema
novo sem ela falha no teste; os `material-*` usam as cores gerais e não mudam. Cor do MSX2: o vermelho
`#da0b17` do logo colorido dele no tema do cartão, com branco; o MSX leva o preto e branco do primeiro logo. Se houver um arquivo oficial da marca
com o valor, ele vence; se não, o comentário diz de onde a cor veio, como no Doom.

O logo é marca registrada: fica **só no cartão** do usuário, na mesma medida dos outros (640x256, sem
cortar as margens), nunca no repositório nem na imagem. Sem ele, o Dock mostra a sigla `MSX` ou `MSX2`.

### D10. ColecoVision, um segundo sistema no mesmo core
Pedido do usuário (2026-12-26). No código, o `.col` já escolhe a máquina `COL - ColecoVision`, com
joystick próprio e o teclado numérico em botões. O core, o pacote e o A/B são os do MSX; muda isto:

- **Catálogo:** sistema `colecovision`, pasta `roms/colecovision/`, `col`, `zip` e `7z`.
- **BIOS:** `coleco.rom`, solta em `bios/`, obrigatória para todo jogo. O core a espera dentro da pasta da
  máquina; o patch da 1.4 procura em `bios/` primeiro. A imagem leva só a `config.ini` e o `colecodb.xml`.
- **Aviso:** a mesma folha aprovada na 2.3, com o nome do sistema: "Falta um arquivo do ColecoVision" /
  "O ColecoVision precisa da BIOS original. Copie este arquivo para a pasta **bios/** do cartão:".
- **Tema:** o logo colorido do cartão é um arco-íris (do vermelho ao azul), sem uma cor única. Como não se
  achou fonte oficial com valor de cor, o Dock usa o âmbar da paleta do Lume, e o comentário o diz.
- **Teclado na tela:** o core o desliga neste sistema, então o Select fica livre.

Quase todo jogo começa pedindo a dificuldade no teclado numérico. O mapa do upstream deixa o 1 no X e o
Start no `#`; o proposto põe o começo no Start, a confirmar na 4.2:

| Botão | ColecoVision |
|---|---|
| Direção | direção |
| A, B | botão 1, botão 2 |
| Start | 1 (começa no primeiro nível) |
| X, Y, L1 | 2, 3, 4 |
| Select | `*` (repetir o jogo, em muitos) |
| R1 | `#` (voltar às opções, em muitos) |
| L2, R2 | 5, 6 |
| Analógico direito: cima, baixo, esquerda, direita | 7, 8, 9, 0 |
| L3, R3 | botões 3 e 4 do Super Action Controller |

O significado do `*` e do `#` vem do conhecimento geral dos jogos, não de medição.

### D11. Controles por jogo
Pedido do usuário (2026-12-26), para o MSX, o MSX2 e o ColecoVision. O mapa que vale sai de três camadas, da
mais forte para a mais fraca, **botão a botão**: o que o usuário escolheu naquele jogo, o mapa pronto do
jogo e o padrão do sistema (D3 e D10).

**A tela.** Uma linha "Controles" no menu do Fn, só nos sistemas que declaram isso no catálogo. A lista mostra
os botões do console com a tecla de cada um; A abre a escolha, e no fim fica "Voltar ao padrão", que pede
confirmação. No MSX e no MSX2 a escolha tem todas as teclas do teclado, os dois botões do joystick e
"Nenhuma"; no ColecoVision, os números, o `*`, o `#`, os botões do controle e "Nenhuma". A direção, o Fn e
o Select do MSX (que abre o teclado) não mudam: sem eles um mapa errado prenderia o usuário. A tela passa
antes pelo protótipo, com a régua, e espera a aprovação do usuário.

**Onde fica salvo.** Um arquivo de texto pequeno por jogo no cartão, só com os botões trocados, escrito
pelo `lume-run` e lido pelo core. As opções do RetroArch não servem: ele só as lê ao abrir o jogo e as
regrava ao fechar, por cima da mudança. O arquivo segue o **conteúdo** do jogo, não o nome, então
sobrevive a renomear e a mover entre `msx` e `msx2`; dentro de um `.zip`, vale o arquivo de dentro.
Apagar a escolha de um botão devolve o mapa pronto ou o padrão.

**Quando vale.** Ao fechar a tela, com o jogo aberto. O core relê o arquivo quando ele muda, solta as teclas
presas e atualiza os nomes dos botões. Um arquivo ilegível é ignorado, com uma linha no log.

**Mapas prontos.** Uma tabela na imagem, do conteúdo do jogo para os botões que mudam. Os códigos vêm da
base pública de jogos que o próprio blueMSX traz, e as teclas, de manuais e guias públicos, com a fonte
anotada ao lado de cada entrada. Sem fonte, o jogo fica no padrão. Começa pelos mais
conhecidos dos três sistemas. Um arquivo que a base não conhece, como um jogo traduzido, pode ter o mapa
numa segunda tabela, no cartão (`/storage/system/lume/keys/table.txt`, mesmo formato), que vence a da
imagem e perde para a escolha feita na tela. O perfil do D3 (`joystick`, `keyboard`) também pode vir da tabela.

**Partida entre dois consoles.** Hoje viajam os botões, e cada console os traduz com o próprio mapa. Com
mapas diferentes, as duas máquinas emuladas se separariam. O mapa passa a ser aplicado **antes** do envio:
viajam as teclas e o estado do joystick já traduzidos, com a versão do protocolo aumentada, para que um
console antigo recuse a partida em vez de sair de sincronia.

**Alternativas recusadas:** o remapeamento do RetroArch, que liga um botão a outro botão e não a uma tecla, e
fica num menu que o Lume esconde; e descobrir as teclas observando o que o jogo lê, porque a BIOS lê o
teclado inteiro a cada quadro.

### D12. Teclado e mouse de verdade (usuário, 2026-12-27)
Vale para os sistemas que são computadores (MSX e MSX2) e para o Doom.

- **Tecla é só tecla.** O RetroArch também lia o teclado como controle e como atalho. As linhas desses cores no
  `retroarch-core.keys` desligam isso só enquanto o jogo deles está aberto.
- **O mouse do MSX.** O blueMSX emula o aparelho, mas no libretro ninguém o movia. O `0012-lume-mouse.patch` o liga
  ao mouse real, na porta 1. A porta é de quem foi usado por último, sem opção para escolher. Com um mouse
  ligado, o jogo começa com ele na porta, porque muitos programas só o procuram ao abrir.
- **Partida entre consoles:** as duas portas são joysticks. O mouse não viaja.
- **Doom:** o `0004-lume-keyboard-mouse.patch` lê os dois ao lado do controle.

**Prova automática** (`tests/device/keyboard_check.py`, 2026-12-27), com teclado e mouse virtuais e um cartucho do
próprio projeto: 16 de 16 em cada console. Falta o usuário conferir com aparelhos de verdade.

## Decisões tomadas sem o usuário (noite de 2026-12-26)

O usuário autorizou decidir ajustes e melhorias durante a noite, com cada decisão anotada aqui para ele
conferir. Cada linha diz o que foi decidido, por quê e como desfazer.

| Decisão | Por quê | Como desfazer |
|---|---|---|
| ColecoVision no âmbar da paleta do Lume | o logo é um arco-íris e não se achou cor oficial | `[systems.colecovision]` nos temas `lume` e `lume-marcas` |
| 7, 8, 9 e 0 do ColecoVision no analógico direito; L3 e R3 nos botões 3 e 4 do Super Action | todos os números ao alcance | `0001-lume-gamepad.patch` |
| Disquete e fita de MSX em `.7z` abrem sem o aviso de BIOS faltando (em `.zip` ele aparece) | ler `.7z` pediria uma biblioteca nova no launcher | acrescentar um leitor de `.7z` ao `lume-core` |
| Título do aviso do ColecoVision em duas linhas | o nome não cabe em uma, com a letra aprovada | textos `ms*` do launcher |
| O som FM com a BIOS original só vem com a `MSX2PMUS.rom`, não com a `cbios_music.rom` | a da C-BIOS só imita a assinatura, e o jogo ficaria mudo em vez de usar o som comum | `0002-lume-machine.patch` |
| Um save state só carrega com os mesmos arquivos de BIOS com que foi feito; acrescentar ou tirar a ROM de disquete ou de FM também o recusa, com mensagem | o estado guarda endereços de dentro da BIOS e travaria o jogo | `0002-lume-machine.patch` |
| O limite de sprites por linha do MSX fica ligado, como no aparelho | tirá-lo reduz o pisca-pisca, mas há jogos que usam o limite para esconder personagens | opção "No Sprite Limit" do core |
| A imagem ocupa a tela toda em 4:3, sem a moldura colorida em volta: 192 linhas no ColecoVision e 212 no MSX. Um jogo de MSX de 192 linhas ainda mostra 10 linhas de moldura em cima e embaixo | o core mostrava a moldura inteira, com pixel quadrado, e o jogo usava 512x384 da tela de 640x480; os outros consoles de TV já saem em 4:3 | opção "Crop Overscan" do core em `disabled`; `0004-lume-picture.patch` |
| O core da imagem é o build LTO (`bluemsx_lto_lume`); os outros dois saem dela | os três rodam em velocidade cheia; o LTO pede o menor clock no GA36 (636 MHz, contra 654 do `_lume` e 659 do original) e empata no R36S (775, 782 e 773) | `ADOPTED` em `src/lume_tool/cores_lume.py`, `systems.json` e `rootfs/packages.txt` |
| Correção de um erro do core original no chip de som MSX-AUDIO: duas tabelas recebiam 76 valores e tinham lugar para 75 | gravava fora da memória reservada, com risco de travar | `0003-lume-fmopl-tables.patch` |
| Sem arquivo de opções de fábrica do blueMSX: os valores escolhidos são o padrão do próprio core | um arquivo a menos para manter; a escolha do usuário no menu continua valendo | criar `factory/retroarch/config/blueMSX/blueMSX.opt` |
| O analógico esquerdo move o personagem no ColecoVision, pelo próprio core (corrigido em 2026-12-26) | o RetroArch deixa de fazer isso quando o core lê o analógico direito | `0005-lume-left-stick.patch` |
| Apertar o Select e só depois o Fn ainda abre o teclado do MSX (Fn primeiro não abre) | o sistema solta o Select no jogo quando o Fn entra, e o core não tem como saber que era um atalho; nenhum atalho do Lume usa o Select | nada a desfazer |
| MSX-AUDIO e Moonsound fora das máquinas | custo de CPU, e quase nenhum jogo usa | `machine-*.ini` do aport |

## Risks / Trade-offs

- **[Teclado e joystick são jogadores diferentes em alguns jogos]** → no perfil combinado o controle
  move os dois; o perfil `joystick`, por jogo, resolve.
- **[A C-BIOS não abre todos os cartuchos]** → a BIOS original
  entra sozinha quando está no cartão, e o `LEIA-ME.txt` explica.
- **[O GA36 não chega à velocidade cheia no MSX2]** → PGO e as opções do D7; se ainda faltar, levar a
  medição ao usuário antes de aceitar menos.
- **[Fechar o jogo antes de gravar]** → o core grava a memória do cartucho ao descarregar e o disquete
  depois de cerca de 1 s; a prova fecha o jogo pelo menu do sistema.
- **[BIOS proprietária escapa para a imagem]** → lista fechada no `package()` e teste sobre o pacote.
- **[O upstream muda]** → commit fixo e patches pequenos e numerados.

## Migration Plan

Só acrescenta: um cartão antigo ganha a pasta e os arquivos semeados no boot. Voltar ao build anterior
deixa a pasta e os arquivos sem uso, sem afetar os outros sistemas.

## Open Questions

- Jogo em `.7z`: o `lume-run` não consegue o código do conteúdo (não lê `.7z`), então a linha "Controles" não
  aparece nesses jogos (5.3). Falta decidir se o core passa a escrever o código para o menu, o que pede um patch.
- Os nomes dos três perfis nas opções do core: propostos em inglês, como as outras opções dos cores.
