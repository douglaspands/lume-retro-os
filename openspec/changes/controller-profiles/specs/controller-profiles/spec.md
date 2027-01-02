## ADDED Requirements

### Requirement: Tipo de controle por console e por jogo
Nos sistemas que tiveram mais de um controle, o launcher MUST oferecer o controle de fábrica e o de mais botões, nas opções do console e do jogo. A escolha do jogo MUST valer sobre a do console, e a do console sobre o catálogo. Sem escolha, o sistema MUST se comportar como antes desta capacidade; no Nintendo 64, MUST valer o perfil de fábrica que a tela mostra.

#### Scenario: Seis botões num jogo só
- **WHEN** o jogador escolhe 6 botões nas opções de um jogo de Mega Drive
- **THEN** esse jogo recebe o controle de seis botões, e os outros continuam com o de fábrica

#### Scenario: Sistema com um controle só
- **WHEN** o jogador abre as opções de um sistema que teve um controle só
- **THEN** a linha "Controle" não aparece

#### Scenario: Seis botões no 32X e no TurboGrafx
- **WHEN** o jogador escolhe 6 botões num jogo de 32X ou de TurboGrafx
- **THEN** o jogo lê os seis botões, sem mudar a configuração gravada do emulador

### Requirement: Perfis de botões
Todo controle com mais botões do que os quatro da frente do aparelho MUST ter mais de um perfil, e o Nintendo 64 e o Saturn MUST ter perfis para os tipos de jogo que pedem arranjos diferentes. O nome do perfil MUST descrever o uso, sem citar jogo. A tela MUST mostrar o que cada botão do aparelho faz no perfil em foco.

#### Scenario: Luta no Mega Drive
- **WHEN** o jogador escolhe 6 botões e o perfil "Luta" no Mega Drive
- **THEN** L1 aciona o Z e R1 aciona o C

#### Scenario: Luta com defesa e corrida no Mega Drive
- **WHEN** o jogador escolhe 6 botões e o perfil "Luta com defesa e corrida"
- **THEN** L1 aciona o Y e R1 aciona o B do Mega Drive

#### Scenario: Tiro com dois analógicos no Nintendo 64
- **WHEN** o jogador escolhe esse perfil
- **THEN** o analógico esquerdo aciona os botões C e o direito move o analógico do Nintendo 64

#### Scenario: Troca do controle
- **WHEN** o jogador troca o tipo de controle
- **THEN** o perfil volta ao primeiro daquele controle

### Requirement: Perfis nos dois consoles
Um perfil MUST ter o mesmo resultado no GA36 e no R36S, mesmo quando o emulador do sistema é diferente em cada um. Um perfil que depende de uma peça ausente no aparelho MUST não ser oferecido nele.

#### Scenario: Saturn nos dois consoles
- **WHEN** o mesmo perfil de Saturn é usado no GA36 e no R36S
- **THEN** cada botão do aparelho aciona o mesmo botão do Saturn nos dois

### Requirement: Troca durante o jogo
O menu do Fn MUST ter a linha "Botões" nos jogos com mais de um perfil. Onde o emulador permite, o perfil novo MUST valer na volta ao jogo; onde não permite, a tela MUST dizer que vale na próxima abertura. A escolha MUST ser guardada para aquele jogo.

#### Scenario: Trocar o perfil no meio do jogo
- **WHEN** o jogador troca o perfil pelo menu do Fn num jogo do RetroArch e volta ao jogo
- **THEN** os botões já seguem o perfil novo, e ele continua na próxima abertura

### Requirement: Partidas entre consoles
Numa partida, cada aparelho MUST usar o seu perfil de botões, e os dois MUST usar o tipo de controle do anfitrião.

#### Scenario: Perfis diferentes na mesma partida
- **WHEN** os dois consoles jogam uma partida com perfis diferentes
- **THEN** cada jogador usa o seu arranjo e os dois jogos continuam iguais, sem perder a sincronia

### Requirement: Turbo só no controle de dois botões
O X e o Y MUST ser o turbo do A e do B só quando o controle em uso tem dois botões.

#### Scenario: Seis botões no TurboGrafx
- **WHEN** o jogo usa o controle de seis botões
- **THEN** X e Y acionam os botões do perfil, sem turbo
