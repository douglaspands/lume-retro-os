# Spec Delta

## ADDED Requirements

### Requirement: Opção USB-SSH
O usuário MUST poder ligar e desligar o acesso de um PC pelo cabo na opção USB-SSH das Configurações. A escolha MUST valer na hora e sobreviver ao reboot. Desligada, o cabo MUST servir só para a ligação com outro console: o console MUST NOT oferecer SSH, cópia de arquivos nem MTP pela porta. A opção MUST vir ligada de fábrica.

#### Scenario: Desligar com o PC no cabo
- **WHEN** o usuário desliga USB-SSH com um PC ligado e uma sessão SSH aberta
- **THEN** em até 5 segundos a sessão cai, o console some do gerenciador de arquivos do PC, e uma nova conexão SSH é recusada

#### Scenario: Jogo entre consoles com a opção desligada
- **WHEN** USB-SSH está desligada nos dois consoles e o usuário liga um ao outro
- **THEN** a ligação se forma e uma partida abre normalmente

#### Scenario: Ligar de novo
- **WHEN** o usuário liga USB-SSH com o cabo do PC já conectado
- **THEN** em até 10 segundos o SSH e o MTP voltam a funcionar, sem tirar o cabo

#### Scenario: Escolha guardada
- **WHEN** o usuário desliga USB-SSH e reinicia o console com o cabo do PC ligado
- **THEN** o SSH e o MTP continuam fora durante o boot e depois dele

#### Scenario: Religar sem a tela
- **WHEN** a tela do console não abre e o usuário muda a opção no arquivo de configuração do cartão, pelo PC
- **THEN** no próximo boot o acesso pelo cabo volta

## MODIFIED Requirements

### Requirement: Arquivos da ROMS pelo cabo
No papel device e com a opção USB-SSH ligada, o console MUST expor ao PC, por MTP, o conteúdo da `ROMS` (jogos, BIOS,
saves, `logs/` e `system/`), para leitura e escrita, sem senha e sem parar o frontend. A
`BOOT` MUST NOT ser exposta por essa função.

#### Scenario: Copiar um jogo com o RetroArch aberto
- **WHEN** o usuário copia um arquivo do PC para a pasta de um sistema em `ROMS/roms/` com o RetroArch no menu
- **THEN** o arquivo aparece no cartão com o mesmo conteúdo e o RetroArch continua rodando

#### Scenario: Ler os logs pelo PC
- **WHEN** o usuário abre o console no gerenciador de arquivos do PC
- **THEN** a pasta `logs/` da `ROMS` aparece com os logs do boot atual já gravados

#### Scenario: A BOOT não aparece
- **WHEN** o usuário lista o que o console expõe por MTP
- **THEN** só o conteúdo da `ROMS` aparece, sem a `BOOT` nem o `SYSTEM`

### Requirement: Acesso root sem senha, só pelo cabo
No papel device e com a opção USB-SSH ligada, o console MUST oferecer uma rede USB com um servidor SSH que aceita login de
root sem senha e sem chave, em todo cartão, sem configuração no PC nem no cartão. O servidor
SSH MUST NOT escutar em outra interface além da rede USB e MUST NOT permitir encaminhamento
de portas nem de agente.

#### Scenario: Root pelo cabo
- **WHEN** o PC, ligado à porta OTG, abre `ssh root@<endereço do console>` pela rede USB
- **THEN** o login é aceito sem pedir senha nem chave e o `events.log` registra `usb OK ssh: login accepted: … for 'root' from <endereço>`

#### Scenario: Login recusado
- **WHEN** uma conexão termina antes de autenticar (por exemplo, outro usuário que não o root)
- **THEN** o `events.log` registra `usb FAIL ssh: login refused: from <endereço>…`

#### Scenario: Nenhuma outra interface
- **WHEN** o console tem outra interface de rede ativa
- **THEN** o servidor SSH não aceita conexões por ela

### Requirement: Cópia de arquivos pela rede USB
No papel device e com a opção USB-SSH ligada, o servidor SSH da rede USB MUST aceitar cópia de arquivos por `scp`, por `sftp`
e por `rsync`, nos dois sentidos, com as mesmas regras de acesso do SSH. Nenhum serviço novo MUST
rodar no boot por causa disso: os programas de cópia só rodam quando uma sessão os chama.

#### Scenario: scp padrão do PC
- **WHEN** o PC roda `scp jogo.zip root@<endereço do console>:/storage/roms/nes/` sem opções extras
- **THEN** o arquivo chega ao cartão com o mesmo SHA256

#### Scenario: Gerenciador de arquivos do PC
- **WHEN** o usuário abre `sftp://root@<endereço do console>/storage` no gerenciador de arquivos do PC
- **THEN** a `ROMS` aparece para leitura e escrita

#### Scenario: Cópia interrompida
- **WHEN** uma cópia por `rsync` de um jogo de CD é cortada no meio e repetida
- **THEN** a segunda cópia continua de onde parou e termina com o mesmo SHA256 do PC

#### Scenario: Boot sem custo novo
- **WHEN** o console liga sem o cabo do PC
- **THEN** nenhum processo de `sftp` ou de `rsync` está rodando
