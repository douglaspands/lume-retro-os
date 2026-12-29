# Spec Delta

## MODIFIED Requirements

### Requirement: Dock de consoles
A tela inicial MUST mostrar um Dock horizontal, de rotação infinita, com um item por sistema que tenha ao menos um jogo em qualquer dos cartões, mais Favoritos (primeiro item), Recentes, o app de arquivos e Configurações (último item). O D-pad gira o Dock e A entra no item.

#### Scenario: Rotação infinita
- **WHEN** o foco está em Configurações e o usuário aperta direita
- **THEN** o foco vai para Favoritos

#### Scenario: Sistema sem jogos
- **WHEN** `roms/psx/` não tem nenhum jogo listado em nenhum dos cartões
- **THEN** o PlayStation não aparece no Dock

#### Scenario: Abrir o app de arquivos
- **WHEN** o usuário aperta A no item do app de arquivos
- **THEN** o app abre, e B volta ao Dock no mesmo item
