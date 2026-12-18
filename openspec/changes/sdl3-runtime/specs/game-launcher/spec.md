# Spec Delta

## ADDED Requirements

### Requirement: Sobre nas Configurações
As Configurações do launcher MUST ter um item "Sobre" (en "About", es "Acerca de") que mostra a versão do sistema (versão, build e data), o console, o kernel e as bibliotecas principais com a versão: SDL3, `sdl2-compat`, Mesa, RetroArch e a base glibc dos jogos. Os dados MUST ser lidos ao abrir a tela, e MUST NOT haver leitura nem processo novo no boot.

#### Scenario: Abrir o Sobre
- **WHEN** o usuário abre o item Sobre nas Configurações
- **THEN** a tela mostra a versão e o build gravados no sistema, o console, o kernel e as versões das bibliotecas principais, iguais às do manifesto do build instalado

#### Scenario: Todos os pacotes
- **WHEN** o usuário entra em "Todos os pacotes"
- **THEN** uma lista rolável mostra cada pacote instalado com a versão, sem corte a 640x480 nos três idiomas

#### Scenario: Nada no boot
- **WHEN** o console inicia e o usuário não abre o Sobre
- **THEN** nenhum dado do Sobre é lido, e o tempo até o launcher não muda
