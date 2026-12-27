## ADDED Requirements

### Requirement: Suavização efetiva só na execução
O runner do RetroArch MUST abrir o jogo com a suavização efetiva sem mudar a configuração salva do usuário. Um valor de suavização que esta versão não conhece MUST ser lido como sem escolha, sem perder as outras opções do arquivo.

#### Scenario: Configuração preservada
- **WHEN** um jogo abre com Suave e o usuário sai dele
- **THEN** a configuração do RetroArch salva no cartão continua com o valor de antes

#### Scenario: Valor que saiu do menu
- **WHEN** o arquivo de opções de um jogo tem `smooth = "sharp"` e um aspecto escolhido
- **THEN** o jogo abre com a suavização padrão e com o aspecto escolhido
