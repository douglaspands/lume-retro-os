## ADDED Requirements

### Requirement: Suavização por console e por jogo
O launcher MUST oferecer a suavização da imagem nas opções do console e do jogo, com os valores Desligado, Nítido e Suave, resolvida na mesma ordem das outras opções: escolha do jogo, padrão do console, padrão do catálogo. A linha MUST aparecer só para emuladores do RetroArch, e um valor que o console não executa em velocidade cheia MUST NOT ser oferecido nele.

#### Scenario: Escolha para o console inteiro
- **WHEN** o usuário escolhe Suave nas opções do GBA e um jogo de GBA tem Desligado próprio
- **THEN** os outros jogos de GBA abrem com Suave e aquele jogo abre sem suavização

#### Scenario: Voltar ao padrão
- **WHEN** o usuário escolhe "Padrão" na linha Suavizar de um jogo
- **THEN** a exceção do jogo é apagada e ele volta a seguir o console

#### Scenario: Emulador fora do RetroArch
- **WHEN** o emulador do jogo não é do RetroArch
- **THEN** a linha Suavizar não aparece
