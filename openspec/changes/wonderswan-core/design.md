# Design

## Context

Lido no código do `libretro/beetle-wswan-libretro` em 2026-12-26 (commit
`77d26500ac23f7d30ecfd4014a9ce2bdcbe67963`); **nada foi compilado nem medido**:

- **Conteúdo:** extensões `ws`, `wsc` e `pc2`; o jogo vai para a memória, e o RetroArch extrai o `.zip`
  (`block_extract = false`). Não há leitura de arquivo de BIOS.
- **Tela:** 224x144, 14:9. O core pede a rotação ao RetroArch; se ele recusar, gira por conta própria.
- **Orientação:** a opção `wswan_rotate_display` tem `manual` (padrão, começa deitado e gira no Select),
  `landscape` e `portrait`. O core **não usa** a orientação que o cartucho declara.
- **Botões deitado:** direcional = primeiro direcional (X); R2, R1, L2 e L1 = segundo (Y: cima, direita,
  baixo, esquerda); A, B e Start. O X, o Y e os analógicos do console ficam sem função.
- **Botões em pé:** direcional = segundo direcional, já girado; Y, X, A e B = primeiro; L1 = A e R1 = B.
- **Select:** gira ao ser **apertado**, então um Fn+Select poderia girar a tela.
- **Quadros:** 75,47 por segundo no aparelho original. A opção de 60 Hz, ligada de fábrica, mostra 60,38,
  pulando um quadro em cada cinco, sem mudar a velocidade do jogo.
- **Saves:** SRAM, EEPROM e relógio do cartucho são expostos ao RetroArch. O save state existe, mas a
  rotação atual não faz parte dele.
- **Cabo:** o core já emula a porta de comunicação; não é usado nesta change.
- **Compilação:** o Makefile acrescenta às `CFLAGS` do ambiente, sem apagá-las.

## Goals / Non-Goals

**Goals:** abrir o jogo já na orientação certa; todos os botões ao alcance; velocidade cheia no menor clock
possível; um build só na imagem.

**Non-Goals:** `.pc2`, WonderWitch, partida pelo `lume-link` e telas novas no launcher.

## Decisions

### D1. Core `mednafen_wswan`, um build por imagem
É o core do WonderSwan no libretro. O upstream não tem lançamento, então fica fixado num commit, como a
regra dos cores prevê. O aport segue o do `libretro-mednafen-pce-fast`, e o `cores_lume.py` gera as variantes.

### D2. Um sistema só, `wonderswan`
O core reconhece o modelo pelo cartucho, então separar em duas pastas só daria trabalho ao usuário, como no
MSX. O Game Boy e o Game Boy Color são dois sistemas no Lume; a diferença aqui é a biblioteca, bem menor.
Se o usuário preferir dois, muda só o catálogo e o tema.

### D3. Orientação automática, no patch `0001-lume-orientation.patch`
A opção `wswan_rotate_display` ganha o valor `auto`, que vira o padrão:

1. **Ao abrir**, vale a orientação do rodapé do cartucho: o bit 0 do `header[6]` do core (0 deitado, 1 em
   pé). Conferido em 2026-12-26 no código do emulador ares (`mia/medium/wonderswan.cpp`, `metadata[12] & 1`)
   e no rodapé de 13 jogos livres, todos com a soma certa.
2. **Durante o jogo**, valem os ícones de orientação que o jogo acende, como no modo automático do ares
   (`PPU::updateOrientation`). O core já guarda esse registro (`LCDIcons`). Sem nenhum ícone aceso, fica a
   orientação atual. A 1.2 confere no código os bits de cada ícone.
3. **Select** gira à mão em `auto` e em `manual`, agora **ao soltar** e não ao apertar, como o teclado na
   tela do MSX. Depois de um giro à mão, o automático não desfaz a escolha até fechar o jogo.

A rotação atual entra no save state de um jeito que os estados do upstream continuem abrindo.

Uma lista de jogos em pé, por nome ou por soma, foi considerada e fica de fora: exigiria manutenção, e o
cartucho já traz a informação.

### D4. Segundo direcional no analógico direito
Os botões L e R do upstream continuam, e o analógico direito passa a acionar também o segundo direcional
com o jogo deitado. Em pé, ele aciona o primeiro, que é o conjunto que sobra. O analógico esquerdo segue o
direcional, como nos outros sistemas.

| Console | Deitado | Em pé |
|---|---|---|
| Direcional | X1 a X4 | direção da imagem (Y1 a Y4) |
| Analógico direito | Y1 a Y4 | X1 a X4 |
| L1, R1, L2, R2 | Y4, Y2, Y3, Y1 | L1 = A, R1 = B |
| A, B | A, B | X3, X4 |
| X, Y | sem função | X2, X1 |
| Start | Start | Start |
| Select (ao soltar) | girar | girar |

### D5. Opções de fábrica, medidas
- **60 Hz ligado** (padrão do upstream): os painéis trabalham perto de 60 Hz. Conferir a rolagem a olho.
- **Paleta dos jogos em preto e branco:** cinza (padrão) ou a cor da tela original; o usuário escolhe na 4.1.
- **Som a 44100 ou 48000 Hz**, conforme o que o sistema usa, sem conversão a mais.
- **Cor de 16 bits**, frameskip desligado.

### D6. Imagem
Deitado, a tela inteira dá 640x411; em pé, 309x480. A escala segue a regra dos outros portáteis. A foto do
save state também precisa sair na orientação certa, no menu do Fn e no launcher: a 3.3 confere, porque o
giro pode ser feito pelo RetroArch e não estar na imagem gravada.

### D7. Tema e logo
Cor própria nos temas `lume` e `lume-marcas`, com contraste de pelo menos 3:1 e a fonte anotada. Sem uma
cor oficial documentada, vale a paleta do Lume, como no ColecoVision. O logo é marca registrada: fica só no
cartão, nunca no repositório nem na imagem; sem ele, o Dock mostra a sigla `WS`.

### D8. Prova
O roteiro abre os jogos pela posição na lista, sem saber quais são. Os documentos registram só se passou,
sem nomes, contagens nem origem dos jogos. O teste do patch no PC usa cartuchos gerados pelo próprio teste.

**Jogos livres** (achados em 2026-12-26, com a fonte e a licença anotadas no conjunto de exemplo, P-113): os dez
do SwanSong Originals, o WonderBreakanoid e o Snail Maze+ (MIT) e o 144p Test Suite (GPLv3). Há jogos em cores,
um em preto e branco e um cujo cartucho declara memória de save. **Todos declaram a orientação deitada**: não se
achou jogo livre em pé, então essa parte é provada com um cartucho gerado pelo teste, que declara a vertical e
acende os ícones.

## Risks / Trade-offs

- **[O rodapé de um jogo declara a orientação errada]** → Select gira à mão, e a opção por jogo fixa.
- **[Jogo que muda de orientação no meio]** → os ícones do aparelho; se falharem num jogo, Select.
- **[Um quadro em cinco não aparece]** → limite do painel; a velocidade e o som não mudam.
- **[Patch difícil de levar para um commit novo do upstream]** → patch pequeno, com teste próprio.

## Decisões tomadas sem o usuário (noite de 2026-12-26)

| Decisão | Por quê | Como desfazer |
|---|---|---|
| Fn e depois Select não gira a tela; Select e depois Fn gira (a spec pedia as duas ordens) | o core já recebeu o Select quando o Fn chega e nunca vê o Fn; outro toque no Select volta | mudar o `lume-input`, para os outros cores também |
| O Select só gira se for apertado e solto sozinho; com outro botão junto, não | não girar no meio do jogo | `0001-lume-orientation.patch` |
| Depois de girar à mão, os ícones do jogo não mandam mais, até escolher `auto` de novo nas opções ou reabrir o jogo | a escolha do jogador vence | o mesmo patch |
| O analógico esquerdo é o direcional dentro do core | o RetroArch deixa de fazer isso quando o core lê um analógico | o mesmo patch |
| Vermelho `#e60012` no Dock, o da Bandai; é o mesmo do NES, GB e N64 | não se achou cor oficial do WonderSwan | `[systems.wonderswan]` nos temas `lume` e `lume-marcas` |

## Migration Plan

Só acrescenta: um cartão antigo ganha a pasta no boot. Voltar ao build anterior deixa a pasta sem uso.

## Open Questions

- (respondida pelo usuário em 2026-12-26: um sistema só)
- Cor da tela nos jogos em preto e branco? Proposto: escolher olhando, na 4.1.
