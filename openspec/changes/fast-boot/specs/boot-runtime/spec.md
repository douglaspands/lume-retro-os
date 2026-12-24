# Spec Delta

## ADDED Requirements

### Requirement: Tempo até o launcher
Num boot normal, sem verificação do cartão, sem troca de device tree e sem primeiro uso, o primeiro quadro do launcher MUST aparecer em até 8 segundos no GA36 e em até 10 segundos no R36S, contados do início do kernel, na mediana de 5 boots seguidos.

#### Scenario: Boot normal nos dois consoles
- **WHEN** o console é reiniciado 5 vezes seguidas com o cartão limpo e a biblioteca de jogos já indexada
- **THEN** a mediana do tempo registrado até o primeiro quadro do launcher é de no máximo 8 s no GA36 e 10 s no R36S

#### Scenario: Launcher pronto para uso
- **WHEN** o primeiro quadro do launcher aparece
- **THEN** o controle já navega no launcher, sem apertos perdidos depois desse momento

### Requirement: Medição por etapa em todo boot
Cada boot MUST registrar nos logs o tempo, contado do início do kernel, de cada etapa até o primeiro quadro do launcher: início do initramfs, raiz montada, partição de jogos montada, início dos serviços, início do frontend e primeiro quadro. O registro MUST NOT atrasar o launcher.

#### Scenario: Etapas no log
- **WHEN** um console termina o boot
- **THEN** o `events.log` tem o tempo do início do frontend e o do primeiro quadro, e o log do boot tem o tempo de cada etapa

#### Scenario: Launcher que não desenha
- **WHEN** o frontend começa mas o launcher não mostra nenhum quadro
- **THEN** o evento de fim de boot registra que o primeiro quadro não aconteceu, em vez de um tempo

### Requirement: Boot sem espera por números aleatórios
Nenhuma etapa antes do primeiro quadro do launcher MUST esperar o gerador de números aleatórios do kernel ficar pronto. A semente do gerador MUST ser guardada no cartão e renovada, sem que a mesma semente valha para dois boots.

#### Scenario: Gerador ainda não pronto
- **WHEN** o boot chega à criação das pastas de jogos antes de o kernel ter o gerador pronto
- **THEN** as pastas são criadas e o boot segue sem esperar

#### Scenario: Semente ausente ou ilegível
- **WHEN** o cartão não tem semente ou ela não pode ser lida ou gravada
- **THEN** o boot segue até o launcher e o log registra a falta da semente

### Requirement: Jogo aberto logo depois do boot
Um jogo aberto assim que o launcher aparece MUST ter som, controle, gravação de saves e perfil de energia funcionando, mesmo que algum serviço ainda esteja subindo.

#### Scenario: Jogo aberto no primeiro instante
- **WHEN** o usuário abre um jogo no primeiro segundo do launcher
- **THEN** o jogo abre com som no volume salvo, responde ao controle, e um save gravado nele está no cartão depois de desligar

## RENAMED Requirements

- FROM: `### Requirement: Resumo de hardware antes do frontend`
- TO: `### Requirement: Resumo de hardware do boot`

## MODIFIED Requirements

### Requirement: Resumo de hardware do boot
Depois de iniciar o frontend, sem atrasá-lo, o boot MUST registrar um resumo com o estado de vídeo (driver de GPU), áudio, controle, bateria e partição de jogos, marcando cada item como ok ou falha. O resumo MUST ficar no log do boot.

#### Scenario: Resumo na VM
- **WHEN** a VM sobe
- **THEN** o resumo mostra o driver de vídeo virtual como ok, o controle virtual ou teclado como ok e a partição de jogos como ok, e a bateria como ausente sem bloquear o boot

#### Scenario: Resumo não segura o launcher
- **WHEN** um console sobe
- **THEN** o log do boot mostra o frontend iniciado antes do resumo, e o resumo completo está no log do boot no cartão

### Requirement: Boot verboso
O log do boot no cartão MUST ter todas as mensagens do kernel e de cada serviço iniciado. Nos consoles, a serial de debug MUST mostrar por padrão só avisos e erros; com o modo verboso ligado por um arquivo na `BOOT`, ela MUST mostrar as mesmas mensagens do log. Uma falha que impede o boot MUST aparecer na tela e na serial nos dois modos.

#### Scenario: Mensagens visíveis
- **WHEN** o console é ligado com o modo verboso
- **THEN** a serial mostra as mensagens do kernel e a lista de serviços com o resultado de cada um, até o frontend assumir a tela

#### Scenario: Boot padrão
- **WHEN** o console é ligado sem o arquivo do modo verboso
- **THEN** a serial só mostra avisos e erros, e o log do boot no cartão continua com todas as mensagens

#### Scenario: Falha no boot
- **WHEN** a raiz não pode ser montada, com ou sem o modo verboso
- **THEN** o motivo aparece na tela e na serial

### Requirement: Serviços que o jogo não usa depois do frontend
O boot MUST iniciar os serviços em paralelo quando as dependências permitem, e MUST iniciar depois do frontend os serviços que nenhum jogo usa (Bluetooth, NetworkManager, playlists do RetroArch, índice do launcher). A rede USB MUST começar a subir sem esperar o frontend, MUST NOT atrasá-lo e MUST funcionar mesmo que ele falhe.

#### Scenario: Frontend antes do Bluetooth
- **WHEN** um console inicia
- **THEN** o log do boot mostra o frontend iniciado antes do Bluetooth e do NetworkManager, e o `boot OK completed` chega mais cedo que antes desta mudança no mesmo console

#### Scenario: Cabo USB logo no boot
- **WHEN** o console inicia com o cabo do PC na porta OTG
- **THEN** o PC alcança o console pela rede USB em até 5 s depois do primeiro quadro do launcher

#### Scenario: Launcher que falha
- **WHEN** o frontend falha 3 vezes seguidas e a tela de erro aparece
- **THEN** o PC ainda alcança o console pela rede USB
