# Spec Delta

## MODIFIED Requirements

### Requirement: Portão de cada patch
Um patch `lume-gpu` MUST entrar só se passar, em ordem: (1) shader-db sobre o corpus; (2) conformidade,
dEQP no GLES e CTS no Vulkan, sem regressão contra o Mesa sem o patch; (3) medição no aparelho, com ganho
acima do ruído em um sistema e sem piora em nenhum outro medido; (4) a mesma imagem com e sem o patch;
(5) 30 minutos de jogo sem travar.

#### Scenario: Patch que passa
- **WHEN** um patch do compilador da Bifrost reduz as instruções no corpus, não muda o resultado da conformidade, melhora uma classe no R36S acima do ruído, mantém a imagem e passa os 30 minutos
- **THEN** o patch entra na série `lume-gpu`

#### Scenario: Patch fora do compilador
- **WHEN** um patch muda só a forma como o driver guarda ou envia memória
- **THEN** as estatísticas do shader-db ficam iguais, e o ganho exigido é o do aparelho

#### Scenario: Patch mais rápido que gasta mais energia
- **WHEN** um patch passa em todas as etapas e melhora uma classe acima do ruído, mas a potência média sobe além do ruído
- **THEN** o patch entra, e a potência a mais fica registrada e anotada na P-137

#### Scenario: Patch com regressão de conformidade
- **WHEN** um patch ganha no shader-db mas um teste do dEQP que passava sem ele passa a falhar
- **THEN** o patch não entra

#### Scenario: Patch sem ganho no aparelho
- **WHEN** um patch ganha no shader-db e na conformidade, mas a medição no aparelho fica dentro do ruído
- **THEN** o patch não entra e o resultado fica registrado

#### Scenario: Ganho num sistema e piora em outro
- **WHEN** um patch acelera um jogo pesado mas outro sistema medido perde velocidade além do ruído
- **THEN** o patch não entra

### Requirement: Registro de cada patch
Cada patch avaliado MUST ter registrado o console, a demanda de origem (o sistema e o custo medido que o
motivou), a hipótese, os números do shader-db quando se aplicam, o resultado da conformidade, o
resultado no aparelho e a decisão (aceito ou recusado), agregados por classe e sem nome de jogo.

#### Scenario: Patch recusado
- **WHEN** um patch é recusado no portão
- **THEN** o registro diz em qual etapa e por quê, e o patch não aparece na série aplicada

#### Scenario: Demanda sem patch
- **WHEN** uma demanda de um emulador é investigada e o custo não está no driver
- **THEN** o registro diz onde ele está, e a demanda volta para a change do emulador

## ADDED Requirements

### Requirement: Shader-db conforme o tipo do patch
Um patch que muda o compilador de shaders MUST ter ganho no shader-db, sem piora em nenhum shader além da
tolerância registrada. Um patch que não muda o compilador MUST deixar as estatísticas iguais.

#### Scenario: Patch só do compilador
- **WHEN** um patch do compilador piora um shader do corpus além da tolerância
- **THEN** o patch não entra

### Requirement: Medição do patch no aparelho
A medição MUST incluir um jogo pesado, um jogo 2D e um sistema leve, e a comparação com e sem o patch MUST
partir do mesmo ponto do jogo. A energia MUST ser registrada, mas MUST NOT impedir a entrada; o aumento além
do ruído de um patch aceito MUST ser anotado na P-137.

#### Scenario: Medição completa
- **WHEN** um patch é medido no aparelho
- **THEN** o registro traz os três tipos de jogo, com e sem o patch, a partir do mesmo save state, e a energia

### Requirement: Mapa medido de GPU contra CPU
O projeto MUST manter um mapa, por console, que compara a GPU e a CPU nas operações de imagem que os programas
do Lume usam, em mais de um tamanho. Cada linha MUST trazer o tempo e a CPU gasta de cada lado, com o envio dos
dados e a espera incluídos, e se o resultado é igual. A CPU MUST ser medida com NEON.

#### Scenario: Linha do mapa
- **WHEN** uma operação é lida no mapa
- **THEN** a linha traz as medidas dos dois lados naquele console, o tamanho e o build em que foi medida

#### Scenario: Driver trocado
- **WHEN** o Mesa, o kernel ou um patch do driver muda
- **THEN** o mapa é medido de novo, e uma operação `gpu` que deixou de ganhar impede a entrada até ser explicada

### Requirement: Classificação das operações
Uma operação MUST ser classificada como `gpu` só se a GPU for melhor no tempo e na CPU gasta, acima do ruído;
senão, como `cpu` ou `depende`, com o tamanho em que muda.

#### Scenario: Operação garantida
- **WHEN** uma operação é classificada como `gpu` num console
- **THEN** o mapa mostra as medidas dos dois lados naquele console, a partir de que tamanho vale, e o build em que foi medido

#### Scenario: Resultado diferente
- **WHEN** a GPU é mais rápida mas a imagem não sai igual à da CPU
- **THEN** a linha diz a diferença, e a operação não é oferecida como troca direta

### Requirement: Falha de envio à GPU registrada
Quando a GPU recusa ou não termina um trabalho, o sistema MUST registrar o fato no log, com o programa e o
console, e MUST continuar utilizável: o programa segue ou fecha, e o launcher volta.

#### Scenario: GPU travada num teste
- **WHEN** um trabalho que não termina é enviado de propósito num console de teste
- **THEN** o kernel recupera a GPU, o log registra a falha e o launcher volta a desenhar sem reiniciar o console

### Requirement: Memória guardada pelo driver com teto
A memória que o driver guarda para reuso e que o kernel não consegue retomar sozinho MUST ter um teto por
programa, registrado no patch, e MUST ser devolvida quando fica sem uso.

#### Scenario: Jogo pesado por muito tempo
- **WHEN** um jogo roda 30 minutos no R36S
- **THEN** a memória guardada que o kernel não pode retomar nunca passa do teto

#### Scenario: Programa parado
- **WHEN** um programa deixa de desenhar e, segundos depois, volta a desenhar pouco
- **THEN** o que ele tinha guardado sem uso é devolvido ao sistema

### Requirement: Patches do driver aprovados e só do Lume
Cada patch novo de driver MUST ser apresentado ao usuário, ou à sessão coordenadora em nome dele (autorização do usuário, 2026-12-29), com o motivo medido e o plano, e aprovado antes
de ser escrito. Um patch feito com IA MUST dizer isso no cabeçalho e MUST NOT ser enviado ao Mesa nem ao
kernel, cujas regras não o aceitam.

#### Scenario: Demanda nova
- **WHEN** a investigação mostra que um patch novo resolveria uma demanda
- **THEN** o usuário, ou a coordenadora em nome dele, recebe o motivo, o plano e o risco, e nenhum código do driver é escrito antes da resposta

#### Scenario: Cabeçalho do patch
- **WHEN** um patch da série feito com IA é aberto
- **THEN** o cabeçalho diz que ele é gerado e que não deve ser enviado ao upstream
