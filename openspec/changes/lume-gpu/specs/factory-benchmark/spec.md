# Spec Delta

## Purpose

Define o placar do Lume contra o sistema original de cada console (EmuELEC no GA36, ArkOS no
R36S): o conjunto de teste por classe, as métricas, a medição justa nos dois sistemas e o critério
de aceite por média de classe, que decide se uma mudança de driver, de CPU ou de sistema entra.

## ADDED Requirements

### Requirement: Sistemas comparados
O placar MUST comparar, em cada console, o Lume com o sistema de fábrica do próprio aparelho: o
EmuELEC (kernel 3.4, `libMali.so`) no GA36 e o ArkOS (kernel 4.4 da Rockchip, `libmali`) no R36S.
Cada resultado MUST registrar a versão da imagem do Lume e a identificação do sistema de fábrica
medido. GA36 e R36S MUST ser medidos um por vez.

#### Scenario: Resultado do R36S
- **WHEN** um placar do R36S é gerado
- **THEN** ele traz a versão da imagem do Lume, a identificação do ArkOS medido e nenhum número do GA36 misturado

### Requirement: Conjunto de teste por classe
O conjunto de teste MUST ser organizado por classe de sistema (2D, 32X/Sega CD, PS1, arcade, N64,
PSP, ports 3D, shaders), com os mesmos jogos e o mesmo trecho de cada jogo nos dois sistemas. A
seleção de jogos e trechos MUST ficar fora do git; o repositório MUST guardar só o formato e o
método.

#### Scenario: Mesmo trecho nos dois sistemas
- **WHEN** um jogo da classe PS1 é medido no ArkOS e no Lume
- **THEN** as duas medições usam o mesmo trecho do jogo, com a mesma duração

#### Scenario: Seleção fora do git
- **WHEN** o repositório é inspecionado
- **THEN** não há nome de jogo, nome de arquivo de ROM nem caminho de ROM do conjunto de teste em nenhum arquivo versionado

### Requirement: Métricas de cada medição
Cada execução de um trecho MUST registrar o tempo de quadro (média e percentil 99), a carga de CPU
(por núcleo), a carga de GPU, a energia (potência média da bateria descarregando) e o clock
máximo de CPU, GPU e DRAM em uso no sistema medido. Uma métrica que o sistema não fornece MUST
aparecer como ausente, sem impedir as outras.

#### Scenario: Execução completa
- **WHEN** um trecho termina no Lume
- **THEN** o registro traz o tempo de quadro médio e o percentil 99, a CPU por núcleo, a GPU, a potência média e os clocks máximos de CPU, GPU e DRAM

#### Scenario: GPU sem leitura no original
- **WHEN** o sistema de fábrica não expõe a carga da GPU
- **THEN** a carga da GPU aparece como ausente e o tempo de quadro e a energia são registrados normalmente

### Requirement: Ruído medido entre execuções iguais
Cada trecho MUST ser executado mais de uma vez em cada sistema nas mesmas condições, e o placar
MUST calcular, por classe e por console, o ruído como a variação entre execuções iguais. Uma
diferença dentro do ruído MUST contar como empate.

#### Scenario: Diferença pequena
- **WHEN** o Lume fica 1% mais rápido numa classe cujo ruído medido é 2%
- **THEN** a classe conta como empate, não como ganho

### Requirement: Critério de aceite por média de classe
Em cada console e para cada classe, a média geométrica, entre os jogos da classe, da razão entre o
tempo de quadro do original e o do Lume MUST ficar acima de 1 além do ruído da classe. Um jogo
isolado MAY perder se a classe ganha. O console só passa quando toda classe comparável passa.

#### Scenario: Classe ganha com um jogo perdendo
- **WHEN** na classe arcade do GA36 dois jogos são mais rápidos no Lume e um é mais lento, e a média geométrica das razões fica acima de 1 além do ruído
- **THEN** a classe arcade passa no GA36

#### Scenario: Classe perde
- **WHEN** a média geométrica da classe PSP no R36S fica abaixo de 1 ou dentro do ruído
- **THEN** o R36S não passa no placar e o relatório aponta a classe PSP

### Requirement: Desempate no teto do painel
Quando os dois sistemas rodam um jogo no teto do painel (tempo de quadro igual ao período de
atualização do painel, dentro do ruído), a razão desse jogo MUST vir da energia (potência média do
original sobre a do Lume); com a energia dentro do ruído, da carga somada de CPU e GPU; com as duas
dentro do ruído, a razão MUST ser 1.

#### Scenario: Os dois a 60 quadros
- **WHEN** um jogo 2D roda no teto do painel nos dois sistemas e o Lume gasta menos energia além do ruído
- **THEN** o jogo conta a favor do Lume na média da classe

#### Scenario: Empate completo
- **WHEN** os dois sistemas ficam no teto do painel com energia e carga dentro do ruído
- **THEN** a razão do jogo entra como 1

### Requirement: Comparação justa
Os dois sistemas MUST ser medidos com a sua configuração de fábrica. Quadros apresentados sem
V-Sync MUST NOT contar acima da taxa do painel, e o Lume MUST ser medido com V-Sync. O brilho, a
temperatura de partida e a faixa de carga da bateria MUST ser os mesmos nos dois sistemas.

#### Scenario: Original sem V-Sync
- **WHEN** o sistema de fábrica apresenta mais quadros por segundo que a taxa do painel por não esperar o retrace
- **THEN** o placar limita o resultado dele à taxa do painel e anota que houve quadro rasgado

#### Scenario: Lume sem V-Sync
- **WHEN** uma medição do Lume é feita com o V-Sync desligado
- **THEN** ela não entra no placar

### Requirement: Clocks do original como fator explicado
O placar MUST registrar o clock máximo de CPU, GPU e DRAM que cada sistema usa. Se o original roda
um recurso num clock maior que o Lume, isso MUST aparecer no relatório como fator explicado. Um
resultado do Lume obtido com um clock acima do máximo do original MUST NOT contar para o critério
de aceite e MUST ser relatado à parte.

#### Scenario: GPU do original mais rápida
- **WHEN** o EmuELEC usa a GPU do GA36 a 408 MHz e o Lume a 384 MHz
- **THEN** o relatório da classe mostra a diferença de clock da GPU como fator explicado

#### Scenario: Ganho com clock acima do original
- **WHEN** uma classe só ganha com a CPU do Lume acima do clock máximo do original
- **THEN** esse ganho aparece à parte e o critério de aceite usa a medição com o clock dentro do máximo do original

### Requirement: Classe sem comparação
Uma classe que o sistema de fábrica não roda MUST ser marcada "sem comparação" no placar e MUST
NOT entrar no critério de aceite daquele console; o Lume continua medido nela.

#### Scenario: Classe que o original não abre
- **WHEN** o sistema de fábrica de um console não tem emulador para uma classe do conjunto
- **THEN** a classe aparece como "sem comparação", com os números do Lume, e o console é julgado pelas outras classes

### Requirement: Coleta só de leitura no sistema de fábrica
A coleta no sistema de fábrica MUST ser feita por SSH, só lendo o que o sistema expõe, sem
instalar pacotes e sem gravar arquivos no cartão de fábrica. Uma opção que precise ser ligada para
medir MUST ser ligada pelo menu do próprio sistema, registrada no resultado e desligada ao fim.

#### Scenario: Cartão de fábrica depois da coleta
- **WHEN** uma sessão de coleta no ArkOS termina
- **THEN** nenhum arquivo foi instalado ou gravado no cartão pela coleta, e as opções ligadas pelo menu estão registradas e de volta ao valor de antes

### Requirement: Relatório agregado sem nomes
O relatório do placar MUST ser agregado por classe e por console (razão média, ruído, desempate
usado, fatores explicados, classes sem comparação), sem nome de jogo, nome ou caminho de ROM nem
resultado por jogo.

#### Scenario: Relatório publicado
- **WHEN** o relatório de um placar é gerado no PC
- **THEN** cada console mostra uma linha por classe com a razão média, o ruído e o veredito, e nenhum jogo é identificado
