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

### Requirement: Medição do NES e do Super Nintendo
O projeto MUST medir quanto os jogos do NES alternam quadros e quantos do Super Nintendo usam o modo de 512
colunas antes de ligar qualquer efeito neles. O relatório MUST ser agregado por sistema, sem nome de jogo,
caminho nem resultado por jogo. O efeito MUST NOT vir ligado nesses sistemas sem a aprovação do usuário.

#### Scenario: Relatório da medição
- **WHEN** a medição termina
- **THEN** o usuário recebe a parte dos jogos que usa o truque em cada sistema e o antes e o depois na tela, e decide
