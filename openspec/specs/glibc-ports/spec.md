# glibc-ports Specification

## Purpose

Permitir que os ports do PortMaster, feitos para sistemas glibc, rodem no Lume (musl) dentro de um ambiente glibc isolado, sem mudar o sistema e com o mesmo controle de encerramento dos outros jogos, e isolá-los das bibliotecas musl: no namespace do `lume-glibc`, o loader glibc só acha a base glibc, os runtimes montados e a pasta do port, e uma biblioteca que falte faz o port sair com a mensagem do loader no log, em vez de cair com SIGSEGV por carregar uma biblioteca musl (P-139, change `glibc-port-isolation`).

## Requirements

### Requirement: Port glibc nunca carrega biblioteca musl
No namespace de um port glibc, o loader glibc MUST achar só as bibliotecas da base glibc, dos
runtimes montados e da pasta do port. As bibliotecas musl do sistema MUST continuar visíveis
para os programas musl do mesmo port, como o shell do script, as ferramentas e o runtime.

#### Scenario: Biblioteca que falta à base
- **WHEN** um programa glibc do port pede uma biblioteca que não está na base, nem no runtime, nem na pasta do port, e o Alpine tem uma com o mesmo nome
- **THEN** o programa não a carrega: sai com a mensagem do loader que diz qual biblioteca não foi achada, sem SIGSEGV

#### Scenario: Programa musl do port
- **WHEN** o script do port roda o shell e as ferramentas do sistema no mesmo namespace
- **THEN** eles abrem com as bibliotecas musl do Alpine, como fora do namespace

#### Scenario: Ports que já abrem
- **WHEN** um port glibc que já abria (Apotris, Starcatcher com o runtime `frt`, GZDoom em OpenGL e em Vulkan) é aberto
- **THEN** ele abre e roda como antes, nos dois consoles em que existe

### Requirement: Biblioteca ausente vira evento
Quando um port glibc sai porque o loader não achou uma biblioteca, o sistema MUST gravar uma
linha no log de eventos. A linha MUST trazer o nome da biblioteca e MUST NOT trazer o nome do
jogo nem o caminho do port.

#### Scenario: Evento da biblioteca ausente
- **WHEN** um port glibc sai pela falta de uma biblioteca
- **THEN** o `events.log` tem uma linha `ports FAIL` com o nome da biblioteca, e nenhum nome de jogo

### Requirement: Base glibc por arquitetura
A distro MUST oferecer uma base glibc somente leitura para cada arquitetura de console (armhf no
GA36, aarch64 no R36S), só com bibliotecas: glibc 2.35 ou mais nova, a do C++, SDL2 com saída
KMS/DRM, Mesa com o driver de GPU do console e ALSA. A base MUST NOT conter o LLVM nem programas
de usuário (shell, Python): os scripts dos ports usam os do sistema.

#### Scenario: versão mínima
- **WHEN** a base de uma arquitetura é montada
- **THEN** a glibc dela tem versão 2.35 ou maior e a versão fica registrada junto da base

#### Scenario: só o que o console usa
- **WHEN** a lista de pacotes da base é conferida
- **THEN** ela tem o driver Mesa do console da arquitetura e não tem `libLLVM`, shell nem Python

### Requirement: Escolha automática do ambiente
O ambiente de cada port MUST ser escolhido sem ação do usuário, pelo carregador que o binário do
port pede: o carregador glibc leva ao ambiente glibc; o musl, um script sem binário ou um jogo
LÖVE rodam direto no sistema. Uma opção para o usuário trocar o ambiente MUST NOT existir.

#### Scenario: binário glibc
- **WHEN** o binário de um port pede `ld-linux-aarch64.so.1` ou `ld-linux-armhf.so.3`
- **THEN** o port abre no ambiente glibc

#### Scenario: binário musl
- **WHEN** o binário de um port pede o carregador musl
- **THEN** o port abre direto no sistema, sem montar a base

### Requirement: Custo zero fora dos ports glibc
A base glibc MUST NOT ser montada no boot nem ter serviço rodando; ela MUST ser montada só
enquanto um port glibc roda, e o boot, a memória e o consumo de energia com nenhum port aberto
MUST ser os mesmos de um sistema sem a base.

#### Scenario: boot sem a base
- **WHEN** o console inicia e fica no launcher
- **THEN** nenhuma montagem da base existe e nenhum processo dela roda

### Requirement: Caminhos de bibliotecas do Debian
Dentro do ambiente de um port glibc, as bibliotecas da base MUST aparecer também nos caminhos
multiarquitetura do Debian (`/lib/<triplet>` e `/usr/lib/<triplet>`), para um binário que procura
uma biblioteca por esses caminhos a encontrar.

#### Scenario: biblioteca por caminho do Debian
- **WHEN** um binário glibc abre `/usr/lib/aarch64-linux-gnu/libSDL2-2.0.so.0` pelo caminho completo
- **THEN** a biblioteca da base é carregada

### Requirement: Port glibc roda num namespace próprio
Um port glibc MUST rodar num namespace de montagem só dele, onde a base glibc, o runtime pedido
pelo port e a pasta do port aparecem, e o resto do sistema do console continua como está. A base
e os runtimes MUST ser montados somente leitura. Nada montado para o port MUST ficar visível fora
desse namespace.

#### Scenario: o sistema não muda
- **WHEN** um port glibc está rodando
- **THEN** a tabela de montagens do sistema, vista fora do port, é a mesma de antes dele abrir

#### Scenario: base protegida
- **WHEN** o port tenta gravar num arquivo da base glibc
- **THEN** a gravação falha por sistema de arquivos somente leitura

### Requirement: Port glibc roda como o usuário dos jogos
O processo do port MUST rodar como o usuário `game`, sem privilégios extras, mesmo que a entrada
no ambiente use um ajudante privilegiado. O ajudante MUST ter comportamento fixo: só monta a base,
o runtime declarado e as pastas do port, e MUST recusar qualquer outro pedido.

#### Scenario: usuário do port
- **WHEN** o port glibc está rodando
- **THEN** o processo dele tem o usuário e o grupo `game` e nenhuma capacidade de root

#### Scenario: pedido fora do contrato
- **WHEN** o ajudante recebe um runtime fora da lista conhecida ou um caminho fora da pasta de ports
- **THEN** ele recusa, registra a linha no log e o port não abre

### Requirement: Encerramento universal mantido
Um port glibc MUST rodar no mesmo cgroup do jogo, para o Fn+Start encerrar o port e todos os
processos dele, como em qualquer outro runner.

#### Scenario: Fn+Start no port glibc
- **WHEN** o usuário aperta Fn+Start com um port glibc aberto, travado ou não
- **THEN** todos os processos do port terminam e o launcher volta

### Requirement: Runtimes do PortMaster sob demanda
Os runtimes do PortMaster (por exemplo Godot `frt_*`, Mono, Weston) MUST ser montados só quando o
port que os pede abre, a partir dos arquivos do runtime no cartão, e MUST ser desmontados quando o
port termina.

#### Scenario: port com runtime
- **WHEN** um port que declara um runtime presente no cartão é aberto
- **THEN** o runtime aparece montado só no namespace do port e some quando ele termina

#### Scenario: runtime ausente
- **WHEN** um port declara um runtime que não está no cartão
- **THEN** o port não abre, o launcher volta e o motivo fica no log e num aviso na tela

### Requirement: Aviso quando o port não serve ao console
Um port MUST NOT ser aberto quando a base glibc falta ou quando ele não tem binário para a
arquitetura do console; nesses casos o usuário MUST ver um aviso curto e o launcher MUST voltar.

#### Scenario: port só aarch64 no GA36
- **WHEN** um port que só traz binário aarch64 é aberto no GA36
- **THEN** aparece o aviso de arquitetura, nada é executado e o launcher volta

### Requirement: Identificação da glibc para o PortMaster
O arquivo de informações do dispositivo lido pelo PortMaster MUST declarar a versão da glibc da
base do console, para o app do PortMaster mostrar os ports compatíveis.

#### Scenario: versão declarada
- **WHEN** o app do PortMaster lê as informações do dispositivo num console com a base instalada
- **THEN** a versão de glibc informada é a da base, e não `0.0.0`
