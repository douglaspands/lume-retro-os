## ADDED Requirements

### Requirement: Suavização efetiva só na execução
O runner do RetroArch MUST abrir o jogo com a suavização efetiva sem mudar a configuração salva do usuário. No Nítido, só a emenda entre dois pontos da imagem MUST ser misturada, e uma ampliação exata MUST sair igual à do Desligado. Um shader escolhido pelo usuário MUST vencer o Nítido.

#### Scenario: Nítido em ampliação exata
- **WHEN** um jogo com imagem de 320x240 abre com Nítido na tela de 640x480
- **THEN** a imagem é igual, ponto a ponto, à do Desligado

#### Scenario: Configuração preservada
- **WHEN** um jogo abre com Suave e o usuário sai dele
- **THEN** a configuração do RetroArch salva no cartão continua com o valor de antes

#### Scenario: Shader do usuário
- **WHEN** o jogo tem um shader escolhido e a suavização efetiva é Nítido
- **THEN** o jogo abre só com o shader escolhido
