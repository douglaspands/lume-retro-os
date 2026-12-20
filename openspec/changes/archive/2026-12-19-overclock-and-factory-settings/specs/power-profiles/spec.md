# Spec Delta

## MODIFIED Requirements

### Requirement: Perfis dentro dos limites do hardware
Todo perfil MUST ficar dentro da tabela de frequências e tensões do device tree do console e MUST NOT desligar ou mudar as proteções térmicas do kernel. Um ponto acima da tabela mainline MUST vir de uma tabela validada pela fábrica do console, com a tensão dela, e MUST valer só no modo overclock. Um valor fora da tabela MUST ser recusado com uma linha no log, ficando o perfil padrão do kernel.

#### Scenario: Valor inválido
- **WHEN** o arquivo de perfis pede um clock que não existe na tabela do console
- **THEN** o perfil é recusado, o log diz qual valor e qual console, e a CPU fica com o governor padrão do kernel

#### Scenario: Ponto da fábrica sem o modo overclock
- **WHEN** um perfil de jogo pede um ponto acima da tabela mainline e o modo overclock está desligado
- **THEN** o recurso fica limitado ao maior ponto da tabela mainline, e o log diz que o ponto exige o modo overclock

#### Scenario: Ponto acima da tabela de fábrica
- **WHEN** um ponto de clock fica acima da tabela validada pela fábrica do console, como um ponto de teste
- **THEN** ele existe só num kernel de experimento, que não é a imagem, e nunca entra na imagem nem no modo overclock sem uma nova decisão do usuário

## ADDED Requirements

### Requirement: Modo overclock
O console MUST ter um modo overclock, ligado de fábrica só no PSP e no N64 e desligado nos outros sistemas, que nos jogos libera os pontos de clock da tabela validada pela fábrica: no R36S, a GPU até 520 MHz; no GA36, a CPU até 1344 MHz. O launcher e o menu MUST ficar nos clocks de hoje. As proteções térmicas do kernel MUST continuar valendo com o modo ligado.

#### Scenario: Jogo com o modo ligado no R36S
- **WHEN** o modo overclock está ligado e um jogo limitado pela GPU roda no R36S
- **THEN** a GPU pode subir até 520 MHz, e o `events.log` do fim do jogo registra o tempo nesse degrau

#### Scenario: Modo desligado
- **WHEN** o modo overclock está desligado para o jogo aberto
- **THEN** nenhum perfil alcança um ponto acima da tabela mainline, em nenhum cenário

#### Scenario: Calor no modo ligado
- **WHEN** o modo overclock está ligado e a temperatura chega ao limite térmico do kernel
- **THEN** o kernel baixa o clock como faz sem o modo, e o modo não desliga nem muda essa proteção

### Requirement: Overclock na tela Energia
A tela Energia das Configurações MUST ter uma linha "Overclock" (en "Overclock", es "Overclock"), com Ligado e Desligado, sem confirmação. A troca MUST ser gravada no arquivo de ajustes do cartão e MUST valer a partir do próximo jogo, sem reiniciar o console.

#### Scenario: Ligar o overclock
- **WHEN** o usuário liga a linha "Overclock" na tela Energia
- **THEN** o arquivo de ajustes do cartão passa a ter o modo ligado, o estado publicado diz ligado, e o próximo jogo já pode usar os pontos da fábrica

#### Scenario: Desligar o overclock
- **WHEN** o usuário desliga a linha "Overclock" e abre um jogo de um sistema sem escolha própria
- **THEN** o jogo roda só com os pontos da tabela mainline, sem reiniciar o console

### Requirement: Overclock por sistema
Cada sistema MUST poder ter o overclock próprio, acima da linha da tela Energia e abaixo da escolha do jogo. De fábrica, MUST estar ligado no PSP e no N64, nos dois consoles, e em nenhum outro sistema. As opções do console MUST ter a linha Overclock, com Padrão, Ligado e Desligado, só quando o console publica pontos de overclock; Padrão MUST mostrar o valor que vale e MUST NOT deixar linha do sistema no arquivo de ajustes.

#### Scenario: PSP e N64 de fábrica
- **WHEN** um jogo de PSP ou de N64 abre num cartão sem escolha de overclock
- **THEN** ele pode usar o ponto de overclock da fábrica, e um jogo de outro sistema fica na tabela mainline

#### Scenario: Sistema desligado pelo usuário
- **WHEN** o usuário põe Desligado na linha Overclock das opções do N64
- **THEN** os jogos de N64 sem escolha própria rodam só com os pontos da tabela mainline a partir da próxima abertura

### Requirement: Modo desempenho
O console MUST ter um modo desempenho, desligado de fábrica, que nos jogos mantém a CPU no topo permitido pelo governor `performance`. A escolha MUST existir global, por sistema e por jogo, com o jogo acima do sistema e o sistema acima do global, gravada no cartão (o jogo pela chave, nunca pelo nome) e valendo a partir do próximo jogo. O launcher, o menu e as proteções térmicas do kernel MUST NOT mudar.

#### Scenario: Desempenho ligado num jogo
- **WHEN** o modo desempenho está ligado para um jogo e ele abre
- **THEN** a CPU fica no governor `performance` com o mínimo no topo permitido durante o jogo, e o log do perfil diz de que nível veio a escolha

#### Scenario: Sistema ligado, jogo desligado
- **WHEN** o modo desempenho está ligado para um sistema e um jogo desse sistema tem Desempenho Desligado
- **THEN** esse jogo roda com o perfil de hoje, e os outros jogos do sistema no desempenho

#### Scenario: Volta ao menu
- **WHEN** um jogo com o modo desempenho ligado termina
- **THEN** o launcher volta ao perfil de menu de sempre

### Requirement: Overclock por jogo
Cada jogo MUST poder escolher o modo overclock para si: Padrão (segue o sistema e, sem escolha dele, a linha da tela Energia), Ligado ou Desligado. A escolha do jogo MUST valer acima da do sistema e da linha da Energia, só enquanto aquele jogo roda. Ela MUST ser gravada no arquivo de ajustes do cartão pela chave do jogo, nunca pelo nome dele, e Padrão MUST NOT deixar linha do jogo no arquivo.

#### Scenario: Jogo ligado com a Energia desligada
- **WHEN** o modo overclock está desligado na tela Energia, um jogo tem Overclock Ligado e o usuário abre esse jogo
- **THEN** esse jogo pode usar os pontos da fábrica, e outro jogo aberto depois, no Padrão, fica na tabela mainline

#### Scenario: Jogo desligado com a Energia ligada
- **WHEN** o modo overclock está ligado na tela Energia e um jogo tem Overclock Desligado
- **THEN** esse jogo roda só com os pontos da tabela mainline

#### Scenario: Voltar ao Padrão
- **WHEN** o usuário escolhe Padrão na linha Overclock de um jogo
- **THEN** a linha daquele jogo sai do arquivo de ajustes e o jogo segue o sistema e, sem escolha dele, a linha da tela Energia
