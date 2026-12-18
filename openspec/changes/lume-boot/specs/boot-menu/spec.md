# Spec Delta

## Purpose

Define a interface do primeiro estágio de boot do Lume, parecida com a de um bootloader do Android ou com a BIOS de um PC: um menu inicial e uma tela de configuração navegados pelos botões do console, sem atrasar o boot normal.

## ADDED Requirements

### Requirement: Boot direto sem atraso
Sem a tecla de entrada no menu e sem erro, o primeiro estágio MUST iniciar o kernel sem mostrar o menu e sem esperar por uma tecla. A interface MUST NOT aumentar o tempo do boot normal além da leitura do hardware e do logo.

#### Scenario: Boot normal
- **WHEN** o console é ligado sem nenhuma tecla apertada
- **THEN** o logo aparece e o kernel inicia sem menu e sem pausa, e o log registra o tempo até a entrega do kernel

### Requirement: Entrada no menu pela tecla
Segurar a tecla de menu do console ao ligar, ou um erro do primeiro estágio, MUST abrir o menu inicial. A tecla de cada console MUST ser um dado do console, não código.

#### Scenario: Menu pela tecla
- **WHEN** o usuário segura a tecla de menu ao ligar
- **THEN** o menu inicial aparece na tela

#### Scenario: Menu por erro
- **WHEN** o kernel ou a configuração de boot não pode ser carregado
- **THEN** o menu inicial abre com a mensagem de erro e as opções de recuperação

### Requirement: Menu inicial
O menu inicial MUST ter pelo menos estas entradas: iniciar o sistema, escolher o DTB, ver o hardware e o log do boot, e desligar. A navegação e a confirmação MUST usar só os botões do console (direcional e botão de confirmar e de voltar), e a entrada em foco MUST ser visível.

#### Scenario: Navegar e iniciar
- **WHEN** o usuário move o foco com o direcional e confirma "iniciar o sistema"
- **THEN** o kernel inicia com o DTB escolhido

#### Scenario: Desligar
- **WHEN** o usuário confirma "desligar"
- **THEN** o console desliga pelo caminho que o bootloader tem para isso, sem iniciar o kernel

### Requirement: Tela de configuração
A tela de configuração MUST mostrar o DTB em uso e o motivo, a lista de todos os candidatos do SoC (com rolagem), o último DTB confirmado, o aparelho (número de série) e as versões do primeiro estágio e do sistema, e MUST deixar escolher um candidato e gravar a escolha por aparelho (ver `dtb-selection`).

#### Scenario: Escolher um DTB
- **WHEN** o usuário abre a tela de configuração, rola a lista e confirma um candidato
- **THEN** a escolha é gravada para o aparelho e o boot segue com esse DTB, pedindo a confirmação na tela do DTB novo (ver `dtb-selection`)

#### Scenario: Lista longa
- **WHEN** a pasta de DTBs tem mais candidatos do que cabem numa tela
- **THEN** a lista rola e todos os candidatos podem ser alcançados

### Requirement: Imagem desde o primeiro quadro
O primeiro estágio MUST iniciar o painel com a configuração padrão do R36S V5 e MUST só trocar a configuração depois de ler o ID do painel e reconhecer outra. Antes disso, nenhuma tela do menu MUST depender de um painel que ainda não foi identificado.

#### Scenario: Painel de um clone
- **WHEN** o ID lido do painel indica um painel diferente do padrão
- **THEN** o primeiro estágio reconfigura o painel e as telas seguintes aparecem nele, com o log registrando a troca

### Requirement: Idioma das telas
As telas do primeiro estágio MUST seguir o idioma do usuário quando ele puder ser lido sem montar a `ROMS` (inglês, português ou espanhol) e MUST cair no inglês nos outros casos. Os registros em log MUST ser sempre em inglês.

#### Scenario: Idioma não disponível
- **WHEN** o idioma do usuário não pode ser lido no boot
- **THEN** as telas aparecem em inglês e o log registra o motivo

### Requirement: Sem dispositivo de entrada
Quando o console não tem os botões lidos pelo primeiro estágio, o menu MUST NOT bloquear o boot: ele MUST seguir com a escolha automática e registrar que o menu não está disponível.

#### Scenario: Botões sem resposta
- **WHEN** nenhum botão responde no primeiro estágio
- **THEN** o boot segue direto com a escolha automática e o log registra a falta de entrada
