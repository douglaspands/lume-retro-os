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

### Requirement: Textos do motor do Doom no idioma do sistema
O motor do Doom MUST mostrar os textos que moram no próprio código (mensagens, nomes das fases no mapa, textos da história, perguntas e menus de opções) no idioma do sistema escolhido no launcher, quando for português do Brasil ou espanhol, e em inglês em qualquer outro caso.

#### Scenario: Sistema em português
- **WHEN** o idioma do launcher é português e o usuário abre um jogo do Doom
- **THEN** as mensagens do jogo, as perguntas e os menus de opções aparecem em português do Brasil

#### Scenario: Sistema em espanhol
- **WHEN** o idioma do launcher é espanhol e o usuário abre um jogo do Doom
- **THEN** esses textos aparecem em espanhol

#### Scenario: Sistema em inglês
- **WHEN** o idioma do launcher é inglês
- **THEN** os textos são os originais do jogo, iguais aos de antes desta versão

### Requirement: Traduções de WAD escolhidas pelo idioma do sistema
Num lump `LANGUAGE` de um WAD, o motor do Doom MUST usar a seção do idioma do sistema, com o idioma de base, a seção padrão e o inglês como alternativas, nessa ordem. A tradução de um WAD MUST vencer a tradução que vem com o core, e os patches `.deh`/`.bex` do usuário MUST vencer as duas.

#### Scenario: WAD de tradução
- **WHEN** um WAD carregado traz um lump `LANGUAGE` com as seções `[enu]` e `[ptb]` e o sistema está em português
- **THEN** valem os textos da seção `[ptb]` do WAD, por cima da tradução do core; com o sistema em inglês valem os da `[enu]`

#### Scenario: WAD sem seções
- **WHEN** um WAD traz um lump `LANGUAGE` sem cabeçalho de seção e o sistema está em inglês
- **THEN** os textos dele valem como antes desta versão

### Requirement: Letras acentuadas nos textos do Doom
Uma letra acentuada num texto do Doom MUST aparecer com o desenho da fonte do WAD quando ele existir, e como a letra sem acento quando não existir, sem sumir nem virar outro sinal.

#### Scenario: Fonte sem acentos
- **WHEN** um texto traduzido tem "Ç" ou "Ã" e a fonte do WAD não tem esses desenhos
- **THEN** o texto aparece com "C" e "A" no lugar, legível e com o mesmo número de letras
