# screen-effects Specification

## Purpose

Define os efeitos da tela original (LCD lento, fósforo e sinal de vídeo da TV de tubo) que os jogos usavam
para formar a imagem: em que sistemas entram ligados de fábrica, o que não podem mudar e como são provados.

## ADDED Requirements

### Requirement: Efeito que o jogo usava vem ligado
Num sistema em que o aparelho original tinha a característica e os jogos contavam com ela, o emulador MUST
reproduzir o efeito ligado de fábrica e MUST ter uma opção para desligar no menu do core. A fonte MUST estar
anotada no design da change. Efeito só decorativo (linhas de varredura, grade de LCD, borrão, cor
envelhecida) MUST NOT vir ligado de fábrica.

#### Scenario: Usuário desliga o efeito
- **WHEN** o usuário desliga o efeito no menu do core e instala uma imagem nova
- **THEN** a imagem do jogo sai igual à do core sem o efeito, e a opção continua desligada

### Requirement: Linhas escuras só por escolha do usuário
O RetroArch MUST desenhar linhas escuras entre as linhas do jogo (`lume_lines` com `rows`), entre as
colunas (`cols`) ou as duas (`grid`) quando o usuário escolher, e MUST NOT desenhar nada sem essa escolha, em nenhum
sistema. MUST haver uma linha escura para cada linha da imagem do aparelho original, mesmo com um core que a entregue
ampliada, ou nenhuma quando não couber. Toda linha do jogo MUST perder a mesma parte da luz. As linhas MUST NOT aparecer
sobre o menu.

#### Scenario: Chave vazia
- **WHEN** um jogo abre sem a chave ou com um valor desconhecido
- **THEN** a imagem é igual, ponto a ponto, à do RetroArch sem o patch

#### Scenario: Escala que não é inteira
- **WHEN** um jogo de 224 linhas enche os 480 pontos da tela com `rows`
- **THEN** cada linha do jogo tem uma linha escura, sem faixas mais claras ou mais escuras

#### Scenario: Core que desenha ampliado
- **WHEN** um jogo de 200 linhas sai do core com 400 e `rows` está ligado
- **THEN** aparecem 200 linhas escuras

#### Scenario: Portátil com borda
- **WHEN** um jogo de portátil com borda abre com `grid`
- **THEN** a borda fica nas faixas pretas e a grade fica só sobre o jogo

### Requirement: O efeito só muda a imagem
O efeito MUST NOT mudar o save state, o som, a velocidade do jogo nem a partida a dois. O jogo MUST manter a
velocidade cheia nos dois consoles com o efeito ligado.

#### Scenario: Estado com e sem o efeito
- **WHEN** a mesma cena roda com o efeito ligado e desligado e o estado é salvo no mesmo quadro
- **THEN** os dois estados são iguais

### Requirement: Tela lenta do Game Gear
No Game Gear, o core MUST misturar a imagem com a anterior. O efeito MUST NOT aparecer nos outros sistemas do
mesmo core.

#### Scenario: Sprite em quadros alternados
- **WHEN** um jogo do Game Gear desenha um sprite quadro sim, quadro não
- **THEN** o sprite aparece transparente, sem piscar

#### Scenario: Mega Drive no mesmo core
- **WHEN** um jogo do Mega Drive abre com as opções de fábrica
- **THEN** nenhum quadro anterior aparece na imagem

### Requirement: Fósforo no Atari 2600
O core MUST ligar o fósforo desde o início nos jogos que a tabela dele marca e MUST ligá-lo sozinho num jogo
fora da tabela que alterna quadros. Num jogo que não alterna, MUST NOT deixar rastro.

#### Scenario: Jogo fora da tabela
- **WHEN** um jogo que a tabela não conhece alterna os objetos entre os quadros
- **THEN** o core percebe e junta os quadros

#### Scenario: Jogo sem alternância
- **WHEN** um jogo fora da tabela mostra os mesmos objetos em todos os quadros
- **THEN** a imagem é igual à do core com o fósforo desligado

### Requirement: Transparência por pontos alternados no Mega Drive
No Mega Drive, no Sega CD e no 32X, um trecho que alterna duas cores na horizontal MUST aparecer com a média
delas. Um ponto fora desse padrão MUST NOT mudar.

#### Scenario: Colunas alternadas
- **WHEN** o jogo desenha uma área com uma coluna sim, uma não, sobre o fundo
- **THEN** a área aparece como uma cor só, transparente sobre o fundo

#### Scenario: Letras
- **WHEN** a tela mostra um texto
- **THEN** as letras saem iguais às do core sem o efeito

### Requirement: Objeto do Atari 2600 que se reveza com outros
No Atari 2600, com o fósforo em `auto`, o sistema SHALL mostrar em todos os quadros o objeto que o jogo desenha
em um de cada três ou quatro quadros no mesmo lugar, e SHALL manter piscando o que pisca mais devagar que isso.

#### Scenario: Quatro objetos com um só desenho
- **WHEN** o jogo desenha quatro objetos, um em cada quadro
- **THEN** os quatro aparecem firmes na tela

#### Scenario: Pisca devagar
- **WHEN** um objeto fica oito quadros aceso e oito apagado
- **THEN** ele continua a piscar e não reacende quando apaga

### Requirement: O jogo do Mega Drive continua com a aparência dele
O filtro do Mega Drive, do Sega CD e do 32X SHALL deixar lisos só os pontos alternados de cores próximas, e SHALL
manter metade do desenho nas malhas e colunas de cor forte.

#### Scenario: Água em colunas
- **WHEN** a água é desenhada em colunas alternadas sobre o cenário
- **THEN** o cenário aparece através dela, e as colunas continuam visíveis com metade do contraste

### Requirement: Sombra alternada no Neo Geo e no CPS2
Nos jogos de Neo Geo e CPS2, o sistema SHALL mostrar a meio tom o que o jogo desenha quadro sim, quadro não, e
SHALL deixar igual todo o resto da imagem. Nas outras placas o efeito SHALL ficar desligado.

#### Scenario: Sombra de um lutador
- **WHEN** a sombra é desenhada quadro sim, quadro não
- **THEN** ela aparece firme e transparente, sem piscar

### Requirement: Rodízio de sprites no NES
No NES, o sistema SHALL mostrar em todos os quadros o objeto que o jogo desenha quadro sim, quadro não por causa
do limite de sprites, sem deixar rastro, e SHALL deixar o fundo e todo o resto da imagem iguais. O jogador SHALL
poder desligar o efeito.

#### Scenario: Mais de oito objetos na mesma linha
- **WHEN** o jogo reveza os objetos que passam do limite da linha
- **THEN** todos aparecem firmes

#### Scenario: Objeto escondido de propósito
- **WHEN** o jogo usa o limite da linha para esconder parte de um objeto
- **THEN** essa parte continua escondida

#### Scenario: Piscar lento
- **WHEN** um personagem pisca vários quadros aceso e vários apagado, depois de levar um golpe
- **THEN** ele continua a piscar

### Requirement: Medição do NES e do Super Nintendo
O projeto MUST medir quanto os jogos do NES alternam quadros e quantos do Super Nintendo usam o modo de 512
colunas antes de ligar qualquer efeito neles. O relatório MUST ser agregado por sistema, sem nome de jogo,
caminho nem resultado por jogo. O efeito MUST NOT vir ligado nesses sistemas sem a aprovação do usuário.

#### Scenario: Relatório da medição
- **WHEN** a medição termina
- **THEN** o usuário recebe a parte dos jogos que usa o truque em cada sistema e o antes e o depois na tela, e decide
