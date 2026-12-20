# Spec Delta

## MODIFIED Requirements

### Requirement: Menu do jogo
A num jogo MUST abrir o menu do jogo com: Iniciar jogo, Save states, Configurações e Favoritos. Configurações MUST abrir Emulador, Aspecto, Shader, Overclock e Desempenho do jogo; Aspecto e Shader MUST aparecer só quando o emulador efetivo é um core do RetroArch; Overclock e Desempenho MUST aparecer com qualquer emulador, com Padrão, Ligado e Desligado, o Overclock só quando o console publica pontos de overclock. B nas Configurações MUST voltar ao menu do jogo.

#### Scenario: Emulador standalone
- **WHEN** o emulador efetivo de um jogo não é um core do RetroArch
- **THEN** as Configurações do jogo não mostram Aspecto nem Shader, e mostram Overclock e Desempenho

#### Scenario: Core fora do menu principal
- **WHEN** o usuário abre o menu de um jogo
- **THEN** vê Iniciar jogo, Save states, Configurações e Favoritos, e o Emulador só aparece dentro de Configurações

#### Scenario: Overclock do jogo
- **WHEN** o usuário troca a linha Overclock nas Configurações de um jogo
- **THEN** a escolha vale a partir da próxima abertura daquele jogo, sem confirmação e sem reiniciar o console
