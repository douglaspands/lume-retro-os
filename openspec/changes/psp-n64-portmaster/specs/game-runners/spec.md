# Spec Delta

## MODIFIED Requirements

### Requirement: Runners incluídos
A distro MUST trazer runners para os cores do RetroArch, para o PPSSPP standalone (o PSP), para o LÖVE e para scripts de Ports (`roms/ports/*.sh`). Um script de Ports nativo MUST rodar pelo shell do sistema; um port do PortMaster feito para glibc MUST rodar no ambiente glibc (ver `glibc-ports`), escolhido sem ação do usuário.

#### Scenario: Script de Ports
- **WHEN** o usuário abre um `.sh` de `roms/ports/`
- **THEN** o script roda como o usuário `game` e, ao terminar, o launcher reaparece

#### Scenario: Jogo de PSP pelo PPSSPP standalone
- **WHEN** o usuário abre um jogo de `roms/psp/`
- **THEN** o PPSSPP standalone roda como o usuário `game` com o controle do console, e ao sair pelo menu dele ou com Fn+Start o launcher reaparece

#### Scenario: Port glibc do PortMaster
- **WHEN** o usuário abre o script de um port do PortMaster cujo binário é glibc, num console com a base glibc da sua arquitetura
- **THEN** o port roda no ambiente glibc como o usuário `game` e, ao terminar ou com Fn+Start, o launcher reaparece

#### Scenario: Port glibc sem ambiente
- **WHEN** o usuário abre um port glibc num console sem a base glibc da sua arquitetura
- **THEN** nada é executado, aparece um aviso curto e o launcher reaparece
