# lume-benchmark Specification

## Purpose

Define o placar do Lume medido contra o próprio Lume (decisão do usuário, 2026-12-12: sem
comparação com o sistema de fábrica): o conjunto de teste por classe, as métricas, o ruído e a
comparação antes e depois que decide se uma mudança entra (decisão do usuário, 2026-12-14: sem
linha de base separada; a referência é o lado "antes" de cada comparação).

## Requirements

### Requirement: Só o Lume é medido
O placar MUST medir só o Lume, em cada console (GA36 e R36S), um console por vez. Cada resultado
MUST registrar a versão da imagem do Lume e o console. Nenhum sistema de fábrica MUST ser medido,
nem lido, nem exigido para o placar.

#### Scenario: Resultado do R36S
- **WHEN** um placar do R36S é gerado
- **THEN** ele traz a versão da imagem do Lume e o console, e nenhum número do GA36 nem de sistema de fábrica

### Requirement: Conjunto de teste por classe
O conjunto de teste MUST ser organizado por classe de sistema (2D, 32X/Sega CD, PS1, arcade, N64,
PSP, ports 3D, shaders), com o mesmo trecho de cada jogo em toda medição. A seleção de jogos e
trechos MUST ficar fora do git; o repositório MUST guardar só o formato e o método.

#### Scenario: Mesmo trecho antes e depois
- **WHEN** um jogo da classe PS1 é medido antes e depois de uma mudança
- **THEN** as duas medições usam o mesmo trecho do jogo, com a mesma duração

#### Scenario: Seleção fora do git
- **WHEN** o repositório é inspecionado
- **THEN** não há nome de jogo, nome de arquivo de ROM nem caminho de ROM do conjunto de teste em nenhum arquivo versionado

### Requirement: Métricas de cada medição
Cada execução de um trecho MUST registrar o tempo de quadro (média e percentil 99), a carga de CPU
(por núcleo), a carga de GPU, a energia (potência média da bateria descarregando) e o clock de
CPU, GPU e DRAM em uso. Uma métrica que o console não fornece MUST aparecer como ausente, sem
impedir as outras.

#### Scenario: Execução completa
- **WHEN** um trecho termina no Lume
- **THEN** o registro traz o tempo de quadro médio e o percentil 99, a CPU por núcleo, a GPU, a potência média e os clocks de CPU, GPU e DRAM

#### Scenario: Métrica ausente
- **WHEN** o console não expõe a carga da GPU
- **THEN** a carga da GPU aparece como ausente e o tempo de quadro e a energia são registrados normalmente

### Requirement: Ruído medido entre execuções iguais
Cada trecho MUST ser executado mais de uma vez nas mesmas condições, e o placar MUST calcular,
por classe e por console, o ruído como a variação entre execuções iguais. Uma diferença dentro do
ruído MUST contar como empate.

#### Scenario: Diferença pequena
- **WHEN** uma mudança deixa uma classe 1% mais rápida e o ruído medido da classe é 2%
- **THEN** a classe conta como empate, não como ganho

### Requirement: Trecho de port nativo
O conjunto de teste MUST aceitar um port nativo, que não é do RetroArch, como jogo de uma classe.
O trecho é escolhido por uma chave da execução que o próprio port lê. Essa chave MUST existir só
enquanto o trecho roda e MUST sumir ao fim, inclusive numa falha e no reboot, de modo que o port
aberto pelo usuário fora do bench não muda.

#### Scenario: Port no modo de medição
- **WHEN** o bench mede o trecho de ports 3D
- **THEN** a chave do trecho existe enquanto o port roda, o registro traz o tempo de quadro pela troca de quadros da tela e a energia, e a chave já não existe depois do fecho

#### Scenario: Port aberto pelo usuário
- **WHEN** o usuário abre o mesmo port pelo launcher fora de uma medição
- **THEN** o port roda no modo normal, sem a chave

### Requirement: Medição longa sem supervisão
Uma medição de várias entradas MUST rodar com um único comando, sem ninguém no console. Quando a
bateria chega ao piso ou o console deixa de descarregar, a medição MUST parar limpa, com o jogo
fechado e os registros gravados. O mesmo comando, rodado de novo, MUST continuar dos registros já
gravados, sem repetir nenhum.

#### Scenario: Bateria no piso
- **WHEN** a bateria chega a 40% no meio da medição
- **THEN** nenhuma execução nova começa, o jogo aberto é fechado, o comando sai dizendo quantos registros faltam, e o console fica no launcher

#### Scenario: Retomada
- **WHEN** o comando roda de novo com a bateria entre 40% e o teto
- **THEN** ele começa pelo primeiro registro que falta, e o relatório final tem cada trecho com as suas três execuções

### Requirement: Comparação antes e depois
Uma mudança MUST ser comparada com o Lume sem ela, no mesmo console, no mesmo trecho e com tudo o
mais igual. Por classe, a média geométrica da razão antes/depois do tempo de quadro MUST ficar
acima de 1 além do ruído para contar como ganho; um jogo isolado MAY piorar se a classe ganha.

#### Scenario: Classe ganha com um jogo piorando
- **WHEN** na classe arcade do GA36 dois jogos ficam mais rápidos com a mudança e um mais lento, e a média geométrica das razões passa de 1 além do ruído
- **THEN** a classe arcade conta como ganho dessa mudança

#### Scenario: Classe perde
- **WHEN** a média geométrica da classe PSP no R36S fica abaixo de 1 além do ruído com a mudança
- **THEN** o relatório aponta a perda na classe PSP e a mudança não entra por esse resultado

### Requirement: Desempate no teto do painel
Quando um jogo roda no teto do painel antes e depois da mudança (dentro do ruído), a razão desse
jogo MUST vir da energia (potência de antes sobre a de depois); com a energia dentro do ruído, da
carga somada de CPU e GPU; com as duas dentro do ruído, a razão MUST ser 1.

#### Scenario: Os dois no teto
- **WHEN** um jogo 2D roda no teto do painel antes e depois e a mudança gasta menos energia além do ruído
- **THEN** o jogo conta a favor da mudança na média da classe

### Requirement: Medição com V-Sync
O Lume MUST ser medido com V-Sync. Uma medição sem V-Sync MUST NOT entrar no placar, e quadros
acima da taxa do painel MUST NOT contar.

#### Scenario: Lume sem V-Sync
- **WHEN** uma medição do Lume é feita com o V-Sync desligado
- **THEN** ela não entra no placar

### Requirement: Relatório agregado sem nomes
O relatório do placar MUST ser agregado por classe e por console (razão média, ruído, desempate
usado, gargalo), sem nome de jogo, nome ou caminho de ROM nem resultado por jogo.

#### Scenario: Relatório publicado
- **WHEN** o relatório de um placar é gerado no PC
- **THEN** cada console mostra uma linha por classe com a razão média, o ruído e o veredito, e nenhum jogo é identificado
