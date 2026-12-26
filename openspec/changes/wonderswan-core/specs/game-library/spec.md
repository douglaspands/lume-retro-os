# Spec Delta

## ADDED Requirements

### Requirement: Sistema WonderSwan no RetroArch
A distro MUST ter o sistema WonderSwan, único para o WonderSwan e o WonderSwan Color, com a pasta `roms/wonderswan/` e as extensões `.ws`, `.wsc`, `.zip` e `.7z`, nos dois consoles, com cor própria nos temas coloridos. Nenhum arquivo de BIOS MUST ser exigido. A imagem MUST ter um só build do core. A pasta MUST ser criada no boot, e o sistema MUST NOT aparecer no launcher sem nenhum jogo.

#### Scenario: Jogo zipado
- **WHEN** o usuário põe um `.zip` com um jogo de WonderSwan ou de WonderSwan Color em `roms/wonderswan/`
- **THEN** o jogo aparece no launcher no sistema WonderSwan e abre com imagem, som e controle, sem configuração

#### Scenario: Cartão antigo ganha a pasta
- **WHEN** um cartão gravado antes desta versão inicia com a versão nova
- **THEN** `roms/wonderswan/` passa a existir vazia, o WonderSwan não aparece no launcher e nada das outras pastas muda

### Requirement: Orientação automática do WonderSwan
Um jogo feito para o aparelho em pé MUST abrir com a imagem em pé, inteira na tela e na proporção certa, e um jogo deitado MUST abrir deitado, sem ação do usuário. O usuário MUST poder girar a tela à mão durante o jogo e MUST poder fixar a orientação por jogo nas opções do core.

#### Scenario: Jogo em pé
- **WHEN** o usuário abre um jogo cujo cartucho declara a orientação vertical
- **THEN** o primeiro quadro já aparece em pé, e os botões seguem a orientação

#### Scenario: Giro à mão
- **WHEN** o usuário aperta e solta o Select, sem o Fn
- **THEN** a imagem e os botões trocam de orientação

#### Scenario: Atalho do sistema com o Select
- **WHEN** o usuário usa uma combinação do Fn com o Select, em qualquer ordem
- **THEN** a tela do jogo não gira

### Requirement: Controle do WonderSwan pronto para jogar
O controle MUST alcançar todos os botões do WonderSwan nas duas orientações: os dois direcionais, A, B e Start. Com o jogo deitado, o segundo direcional MUST ficar nos botões L e R e no analógico direito. Com o jogo em pé, o direcional do console MUST mover na direção que o jogador vê.

#### Scenario: Jogo que usa os dois direcionais
- **WHEN** um jogo deitado usa o segundo direcional
- **THEN** o analógico direito e os botões L e R o acionam nas quatro direções

#### Scenario: Direção com o jogo em pé
- **WHEN** o usuário aperta para cima num jogo em pé
- **THEN** o jogo recebe o para cima da imagem que está na tela

### Requirement: Desempenho e saves do WonderSwan
Os jogos MUST rodar em velocidade cheia nos dois consoles, sem falha de som, sem frequência mínima fixa do processador. Os saves do cartucho e os save states MUST funcionar como nos outros sistemas: pelos atalhos, pelo menu do Fn e pelo launcher.

#### Scenario: Velocidade cheia
- **WHEN** um jogo de WonderSwan Color roda por 5 minutos no GA36 ou no R36S
- **THEN** a velocidade fica em pelo menos 95% da nominal e o som não falha

#### Scenario: Save do cartucho
- **WHEN** o usuário grava dentro do jogo, fecha pelo menu do sistema e abre de novo
- **THEN** o progresso está lá

#### Scenario: Save state com o jogo em pé
- **WHEN** o usuário grava um estado num jogo em pé e o carrega pelo launcher
- **THEN** o jogo volta ao mesmo ponto e em pé
