# Spec Delta

## ADDED Requirements

### Requirement: Sistema Doom no RetroArch
A distro MUST ter o sistema Doom, com a pasta `roms/doom/` e a extensão `.wad`, aberto no RetroArch pelo core `prboom` com as flags de CPU do console como padrão e o `prboom` do upstream como alternativo, nos dois consoles e na VM. A pasta MUST ser criada no boot como as dos outros sistemas, e o sistema MUST NOT aparecer no launcher sem nenhum WAD.

#### Scenario: WAD do usuário abre no core do Doom
- **WHEN** o usuário põe um IWAD de Doom, Doom II, Final Doom ou Freedoom em `roms/doom/`
- **THEN** o jogo aparece no launcher no sistema Doom e abre no core `prboom` com as flags de CPU do console, com som e com o controle do console

#### Scenario: Core alternativo
- **WHEN** o usuário troca, no menu do RetroArch, o core de um jogo de `roms/doom/`
- **THEN** o `prboom` do upstream está instalado e pode ser escolhido

#### Scenario: Pasta vazia
- **WHEN** `roms/doom/` não tem nenhum arquivo `.wad`
- **THEN** o sistema Doom não aparece no launcher

#### Scenario: Cartão antigo ganha a pasta
- **WHEN** um cartão gravado antes desta versão inicia com a versão nova
- **THEN** `roms/doom/` passa a existir vazia e nada das outras pastas muda

### Requirement: Arquivo de dados do motor do Doom sem ação do usuário
O arquivo de dados que o motor do Doom exige (`prboom.wad`) MUST vir da imagem e ser posto em `bios/` sem o usuário copiar nada. Um arquivo com esse nome que o usuário já tenha em `bios/` MUST NOT ser sobrescrito. O `LEIA-ME.txt` MUST dizer a pasta, a extensão e que o usuário só precisa trazer o WAD do jogo.

#### Scenario: Cartão novo
- **WHEN** o console inicia com um cartão sem `bios/prboom.wad`
- **THEN** o arquivo aparece em `bios/` e o primeiro jogo de Doom abre sem erro de arquivo faltando

#### Scenario: Arquivo do usuário preservado
- **WHEN** o usuário já tem um `bios/prboom.wad` próprio
- **THEN** o arquivo dele continua igual depois do boot
