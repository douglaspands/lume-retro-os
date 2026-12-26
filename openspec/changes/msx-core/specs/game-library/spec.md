# Spec Delta

## ADDED Requirements

### Requirement: Sistema MSX no RetroArch
A distro MUST ter dois sistemas: MSX, com a pasta `roms/msx/` e as extensões `.rom`, `.mx1`, `.dsk`, `.cas`, `.m3u`, `.zip` e `.7z`, e MSX2, também para o MSX2+, com a pasta `roms/msx2/` e as extensões `.rom`, `.mx2`, `.dsk`, `.cas`, `.m3u`, `.zip` e `.7z`, abertos pelo core `bluemsx` com as flags de CPU do console, nos dois consoles. A imagem MUST ter um só build desse core. A pasta MUST ser criada no boot, e o sistema MUST NOT aparecer no launcher sem nenhum jogo.

#### Scenario: Cartucho do usuário
- **WHEN** o usuário põe um cartucho em `roms/msx/` ou em `roms/msx2/`
- **THEN** o jogo aparece no launcher no sistema daquela pasta e abre com imagem, som e controle

#### Scenario: Cartão antigo ganha a pasta
- **WHEN** um cartão gravado antes desta versão inicia com a versão nova
- **THEN** `roms/msx/` e `roms/msx2/` passam a existir, um sistema sem jogos não aparece no launcher e nada das outras pastas muda

### Requirement: Sistema ColecoVision
A distro MUST ter o sistema ColecoVision, com a pasta `roms/colecovision/` e as extensões `.col`, `.zip` e `.7z`, aberto pelo mesmo core do MSX nos dois consoles, com cor própria nos temas coloridos, save state e desempenho iguais aos exigidos do MSX. A BIOS do usuário, `coleco.rom` em `bios/`, é obrigatória e MUST NOT vir na imagem. Sem ela, o launcher MUST dizer qual arquivo falta e onde colocar, e MUST NOT abrir o jogo.

#### Scenario: Jogo zipado com a BIOS no cartão
- **WHEN** `coleco.rom` está em `bios/` e o usuário abre um `.zip` de ColecoVision
- **THEN** o jogo inicia, sem nenhuma configuração

#### Scenario: Sem a BIOS
- **WHEN** `coleco.rom` não está em `bios/` e o usuário abre um jogo de ColecoVision
- **THEN** o aviso mostra o nome do arquivo e a pasta, e fechar volta ao mesmo jogo

### Requirement: Controle do ColecoVision pronto para jogar
O controle MUST acionar a direção, os dois botões e o teclado numérico do ColecoVision. O Start MUST começar o jogo no primeiro nível de dificuldade nos jogos que o pedem pelo número 1. De um conjunto de pelo menos 20 jogos, pelo menos 90% MUST começar e ser jogados só com os botões do console.

#### Scenario: Escolha da dificuldade
- **WHEN** um jogo pede o nível pelo teclado numérico e o usuário aperta Start
- **THEN** o jogo começa no nível 1

### Requirement: MSX no tema do Lume
Os sistemas MSX e MSX2 MUST ter cores próprias, diferentes entre si, nos temas coloridos do Lume, com contraste de pelo menos 3:1 no estado normal e no foco. A imagem MUST NOT trazer o logo da marca: sem um logo no cartão, o Dock MUST mostrar a sigla `MSX` ou `MSX2`.

#### Scenario: MSX no Dock
- **WHEN** há um jogo em `roms/msx/` e o tema é o `lume` ou o `lume-marcas`
- **THEN** o MSX aparece no Dock com a cor dele, legível com e sem o foco

### Requirement: MSX pronto só com os jogos
Um cartucho de MSX MUST abrir pronto para jogar só com o arquivo do jogo em `roms/msx/`: máquina, tipo de cartucho, controle, imagem e som MUST vir configurados de fábrica, sem o usuário abrir nenhum menu.

#### Scenario: Primeiro jogo num cartão novo
- **WHEN** o usuário só copia um cartucho para `roms/msx/` e o abre
- **THEN** o jogo inicia e responde ao controle, sem nenhuma pergunta nem configuração

### Requirement: Jogos de MSX zipados
Um cartucho, disquete ou fita de MSX dentro de um `.zip` ou `.7z` MUST abrir direto, sem o usuário extrair nada, com o mesmo controle, saves e save states do arquivo solto. Outros arquivos dentro do pacote, como um texto, MUST NOT impedir o jogo de abrir. O que o jogo grava MUST voltar na abertura seguinte e MUST NOT alterar o `.zip`.

#### Scenario: Cartucho zipado com um texto junto
- **WHEN** o usuário abre um `.zip` com um cartucho e um arquivo de texto
- **THEN** o cartucho inicia

#### Scenario: Disquete zipado que grava
- **WHEN** um jogo de um disquete zipado grava, o usuário fecha pelo menu e o abre de novo
- **THEN** a gravação está lá, e o `.zip` continua igual

### Requirement: BIOS original do MSX primeiro, a livre como reserva
O console MUST usar a BIOS original do MSX quando os arquivos dela estiverem em `bios/`, como nos outros sistemas. Com só parte dos arquivos, MUST usar a geração mais nova que estiver completa (MSX2+, MSX2, MSX). Sem nenhuma completa, MUST abrir o cartucho com a C-BIOS que vem da imagem. O boot MUST NOT sobrescrever um arquivo do usuário.

#### Scenario: BIOS original no cartão
- **WHEN** as BIOS do MSX2+ do usuário estão em `bios/` e ele abre um cartucho
- **THEN** o jogo abre com elas, e os arquivos continuam iguais depois de um novo boot

#### Scenario: Só a BIOS do MSX2
- **WHEN** `bios/` tem a BIOS completa do MSX2 e não a do MSX2+
- **THEN** o jogo abre com a do MSX2, e não com a C-BIOS

#### Scenario: Cartão sem BIOS
- **WHEN** `bios/` não tem nenhuma BIOS de MSX do usuário e ele abre um cartucho
- **THEN** o jogo abre com a C-BIOS, sem aviso de erro

### Requirement: Nenhuma BIOS proprietária de MSX na imagem
O pacote do core e a imagem MUST trazer só a C-BIOS, com o texto da licença dela, e MUST NOT trazer nenhuma outra BIOS do repositório do core. O build MUST falhar se um arquivo de BIOS fora dessa lista entrar no pacote.

#### Scenario: Conteúdo do pacote
- **WHEN** o pacote do core é montado
- **THEN** os únicos arquivos de BIOS nele são os da C-BIOS, junto da licença

### Requirement: Aviso de BIOS faltando em disquete e fita
Ao abrir um `.dsk`, um `.cas` ou um `.m3u` de MSX sem as BIOS exigidas em `bios/`, o launcher MUST dizer quais arquivos faltam e onde colocá-los, no idioma do sistema, e MUST NOT abrir o jogo. O `LEIA-ME.txt` MUST dizer a mesma lista.

#### Scenario: Disquete sem BIOS
- **WHEN** o usuário abre um `.dsk` sem as BIOS do MSX2+ no cartão
- **THEN** uma tela diz os arquivos que faltam e a pasta, e fechá-la volta ao launcher no mesmo jogo

#### Scenario: Disquete com BIOS
- **WHEN** as BIOS exigidas estão no cartão
- **THEN** o disquete inicia sozinho, sem o usuário digitar nada, quando o próprio disco é de início automático

### Requirement: Controle do MSX pronto para a maioria dos jogos
No perfil de fábrica, o controle MUST acionar ao mesmo tempo o joystick da porta 1 e as teclas equivalentes do MSX: a direção com as setas e o botão A com o espaço. Os outros botões MUST trazer as teclas que os jogos mais pedem, e o Start MUST ter uma função. Num conjunto de pelo menos 20 cartuchos variados, pelo menos 90% MUST começar, ser jogados e pausar, quando o jogo tiver pausa, sem abrir o teclado na tela e sem trocar nenhuma opção.

#### Scenario: Jogo que começa pelo teclado
- **WHEN** um jogo pede o espaço para começar e aceita o joystick na partida
- **THEN** o botão A começa o jogo e serve de tiro, sem o teclado na tela

#### Scenario: Jogo só de teclado
- **WHEN** um jogo lê só as setas e o espaço
- **THEN** a direção e o botão A o controlam

### Requirement: Perfis de controle do MSX por jogo
O usuário MUST poder escolher, por jogo, entre os perfis combinado (de fábrica), só joystick e só teclado, com a troca valendo sem fechar o jogo.

#### Scenario: Teclado e joystick são jogadores diferentes
- **WHEN** num jogo em que o teclado move um jogador e o joystick move o outro, o usuário escolhe o perfil só joystick
- **THEN** o controle passa a mover só o jogador do joystick, e a escolha volta na próxima abertura desse jogo

### Requirement: Controles por jogo no MSX, no MSX2 e no ColecoVision
Com um jogo desses sistemas aberto, o menu do Fn MUST ter a linha "Controles", no idioma do sistema, que mostra a tecla de cada botão e deixa trocá-la: por qualquer tecla do MSX, um botão do joystick ou nenhuma, no MSX e no MSX2; por um número, `*`, `#`, um botão do controle ou nenhuma, no ColecoVision. A troca MUST valer sem fechar o jogo, só naquele jogo, e voltar nas próximas aberturas. "Voltar ao padrão" MUST desfazer todas as trocas do jogo. A direção, o Fn e o Select do MSX MUST NOT ser trocados. Os outros sistemas MUST NOT mostrar a linha.

#### Scenario: Trocar uma tecla com o jogo aberto
- **WHEN** o usuário escolhe outra tecla para um botão e fecha a tela
- **THEN** o botão aciona a tecla nova no jogo, sem nenhuma tecla presa, e a escolha está lá na próxima abertura

#### Scenario: Só naquele jogo
- **WHEN** o usuário troca um botão num jogo e abre outro do mesmo sistema
- **THEN** o outro jogo continua com o mapa dele

#### Scenario: Voltar ao padrão
- **WHEN** o usuário escolhe "Voltar ao padrão" e confirma
- **THEN** o jogo volta ao mapa pronto dele, ou ao do sistema se não houver um

#### Scenario: Jogo renomeado
- **WHEN** o usuário renomeia o arquivo do jogo ou o põe num `.zip`
- **THEN** os controles que ele escolheu continuam valendo

### Requirement: Mapas prontos para jogos conhecidos
A imagem MUST trazer mapas de controle para jogos conhecidos do MSX, do MSX2 e do ColecoVision, aplicados sozinhos pelo conteúdo do arquivo, sem pergunta. A escolha do usuário MUST vencer o mapa pronto, botão a botão. Um jogo fora da tabela MUST usar o mapa do sistema.

#### Scenario: Jogo da tabela
- **WHEN** o usuário abre pela primeira vez um jogo que tem mapa pronto
- **THEN** os botões já acionam as teclas daquele jogo, e a tela "Controles" as mostra

### Requirement: Partida com mapas diferentes
Numa partida de MSX ou de ColecoVision entre dois consoles, cada jogador MUST usar os controles do seu console, e mapas diferentes MUST NOT separar as duas máquinas emuladas.

#### Scenario: Dois mapas
- **WHEN** os dois consoles têm mapas diferentes para o mesmo jogo e jogam uma partida
- **THEN** a partida segue em sincronia e cada botão faz o que o mapa do seu jogador diz

### Requirement: Teclado do MSX na tela
O Select MUST abrir e fechar um teclado do MSX na tela, com todas as teclas alcançáveis pelo controle. Com ele aberto, os botões MUST NOT chegar ao jogo. As combinações do Fn do sistema MUST continuar funcionando nos dois casos.

#### Scenario: Digitar um nome ou senha
- **WHEN** um jogo pede um texto e o usuário aperta Select
- **THEN** o teclado aparece, ele escolhe as letras com a direção e o A, e o Select o fecha

#### Scenario: Atalho do sistema
- **WHEN** o usuário usa uma combinação de Fn com Select
- **THEN** a ação do sistema acontece e o teclado do MSX não abre

### Requirement: Desempenho do MSX nos dois consoles
Um jogo de MSX, MSX2 ou MSX2+ MUST rodar em velocidade cheia, sem falhas de som, no GA36 e no R36S, com o governor normal do sistema e sem frequência mínima fixa. O build e as opções de fábrica MUST ser escolhidos por medição nos dois consoles.

#### Scenario: Jogo pesado
- **WHEN** um jogo de MSX2 com som SCC ou FM roda por 5 minutos
- **THEN** a média de quadros fica na velocidade do jogo, sem falha de som registrada

### Requirement: Saves do MSX
O MSX MUST ter os mesmos recursos de save state dos outros sistemas do RetroArch: salvar e carregar pelos atalhos e pelo menu do Fn, e a lista de save states do launcher. Um save state feito com uma BIOS MUST NOT ser carregado em silêncio com outra: o jogo MUST abrir com a máquina em que ele foi feito ou avisar que não pode. O que um jogo grava na memória do cartucho ou no disquete MUST ficar em `saves/`, sem alterar o arquivo do jogo, e MUST voltar na próxima abertura.

#### Scenario: Save state
- **WHEN** o usuário salva o estado, fecha o jogo e carrega o estado
- **THEN** o jogo continua do mesmo ponto, com imagem e som corretos

#### Scenario: Save state e BIOS acrescentada depois
- **WHEN** o usuário salva o estado com a C-BIOS, copia as BIOS originais e carrega esse estado
- **THEN** o jogo continua com a máquina em que o estado foi feito, ou uma mensagem diz que ele é de outra BIOS, sem travar nem mostrar imagem corrompida

#### Scenario: Gravação em disquete
- **WHEN** um jogo grava no disquete e o usuário o fecha pelo menu do sistema
- **THEN** a gravação volta na próxima abertura, e o `.dsk` original continua igual
