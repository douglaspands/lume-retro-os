# Spec Delta

## MODIFIED Requirements

### Requirement: Frequências de 1104 e 1200 MHz no GA36
O DTS do GA36 MUST expor os pontos de operação de `1104 MHz` e `1200 MHz` a `1,32 V` (dentro do
limite de `reg_dcdc3` e da faixa recomendada do A33), mantendo as zonas térmicas do mainline
intocadas; acima de `1200 MHz`, só o ponto do modo overclock. Esses pontos MUST ser usados sob
demanda pelo controlador de energia (`lume-powerctl`) e MUST permanecer na imagem apenas após
confirmação da tensão real do DCDC3, medição A/B contra o teto anterior e estabilidade sob carga
contínua.

#### Scenario: Jogo leve não sobe para 1200 MHz
- **WHEN** um jogo que já roda a 100% abaixo de `1008 MHz` roda no GA36 com os OPPs novos
- **THEN** o controlador de energia mantém o clock baixo sem subir a `1104` ou `1200 MHz`

#### Scenario: Jogo limitado por CPU usa 1104 ou 1200 MHz
- **WHEN** um jogo pesado atinge gargalo de CPU no GA36
- **THEN** o controlador de energia sobe o clock até `1104` ou `1200 MHz` a `1,32 V` confirmados no DCDC3, sem travamento em carga contínua

## ADDED Requirements

### Requirement: Ponto de 1344 MHz do GA36 no modo overclock
O DTS do GA36 MUST expor o ponto de `1344 MHz`, o teto da fábrica, só com a tensão da tabela DVFS de fábrica e só se ela couber no `reg_dcdc3`. Ele MUST valer só no modo overclock, e nenhum ponto acima de `1344 MHz` MUST existir.

#### Scenario: 1344 MHz só com o modo overclock
- **WHEN** um jogo limitado por CPU roda no GA36 com o modo overclock ligado
- **THEN** o controlador pode subir a `1344 MHz` na tensão da fábrica; com o modo desligado, o teto é `1200 MHz`

### Requirement: Configurações de fábrica como candidatas ao A/B
As configurações dos emuladores da fábrica de cada console, lidas das imagens de fábrica sem gravar nelas, MUST poder ser testadas no Lume pelo mesmo A/B das outras chaves. Elas incluem versões, opções e prioridade dos processos. Uma configuração gráfica MUST entrar só com a imagem conferida. A referência MUST ficar em `docs/referencia/`, sem nome de jogo.

#### Scenario: Opção de fábrica que ganha
- **WHEN** uma opção da fábrica mantém a velocidade cheia, a imagem certa e o som contínuo, e melhora uma métrica no A/B do Lume
- **THEN** ela entra na configuração de fábrica do sistema no Lume e fica registrada como aceita no relatório de afinação

#### Scenario: Opção que apaga a imagem
- **WHEN** uma opção da fábrica sobe o fps, mas o jogo fica com a imagem preta ou faltando partes
- **THEN** ela é recusada, e o relatório diz que foi recusada pela imagem

### Requirement: Ajuste por jogo de um emulador standalone
Um ajuste aceito só para alguns jogos MUST poder entrar pelo arquivo por jogo do próprio emulador, identificado pelo código do jogo e nunca pelo nome. O arquivo MUST ser criado só quando não existe, a partir da configuração atual do usuário, e MUST NOT mudar depois de criado.

#### Scenario: Arquivo por jogo do usuário
- **WHEN** o usuário já tem um arquivo por jogo para um código da lista de fábrica
- **THEN** o arquivo dele fica como está, e o ajuste de fábrica não é aplicado a esse jogo
