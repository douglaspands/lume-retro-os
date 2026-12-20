# system-performance Specification

## Purpose

Define a frente de CPU e sistema do placar do Lume: cores e emuladores
compilados para o processador, libc, threads e escalonamento, o uso de todos os núcleos, clocks,
configuração do kernel e carga de fundo, cada mudança aceita só com ganho medido no aparelho e com
a energia medida e registrada.

## Requirements

### Requirement: Portão de uma mudança de sistema
Uma mudança de CPU ou de sistema MUST entrar na imagem só se a medição A/B no aparelho, com a
régua do `lume-benchmark` (mesmos trechos, mesmo cálculo de ruído), mostrar ganho acima do ruído
em pelo menos uma classe afetada, sem piorar nenhuma classe além do ruído. A energia MUST ser
medida e registrada com o resultado, mas MUST NOT impedir a entrada; uma mudança aceita que
aumente a energia além do ruído MUST ser anotada na P-137. Ajustes só de configuração dos cores
seguem o `core-tuning`.

#### Scenario: Ganho com mais energia
- **WHEN** uma mudança deixa os arcades mais rápidos mas a potência média da bateria sobe além do ruído
- **THEN** a mudança entra, e a potência a mais fica registrada e anotada na P-137

#### Scenario: Mesmo desempenho com menos energia
- **WHEN** uma mudança mantém o tempo de quadro dentro do ruído e baixa a potência média além do ruído
- **THEN** a mudança entra, porque a eficiência conta como ganho

### Requirement: Cores e emuladores compilados para o processador
Cada core e emulador pesado (incluído o PPSSPP standalone) MUST ter um build `_lume` com as flags do
processador do console (`-mcpu=cortex-a7 -mfpu=neon-vfpv4` no GA36, `-mcpu=cortex-a35` no R36S),
medido contra o build do upstream; LTO e depois PGO MUST ser avaliados como variantes do mesmo
build. A variante só substitui a anterior pelo portão.

#### Scenario: Build com flags contra o upstream
- **WHEN** o `pcsx_rearmed_lume` com as flags do R36S é medido contra o `pcsx_rearmed` do upstream
- **THEN** o catálogo do R36S passa a usar o `_lume` só se o portão aprovar, e o resultado fica registrado

#### Scenario: PGO depois de LTO
- **WHEN** a variante com PGO de um core é medida
- **THEN** a comparação é contra a melhor variante já aceita (flags ou LTO), não contra o upstream

### Requirement: Recompilador dinâmico ativo
Cada core e emulador pesado MUST usar o recompilador dinâmico (dynarec ou JIT) onde ele existe para
a arquitetura do console. O projeto MUST conferir no aparelho que ele está ativo e registrar os
casos em que não está, com o motivo.

#### Scenario: Dynarec desligado por engano
- **WHEN** a conferência mostra que um core pesado roda no interpretador no GA36 embora tenha dynarec para ARMv7
- **THEN** o caso fica registrado e o build ou a opção de fábrica é corrigido e medido pelo portão

### Requirement: Alocador e rotinas de memória da libc
O `mimalloc` MUST ser comparado com o `malloc` da musl por A/B no aparelho (carregado por
`LD_PRELOAD` no jogo, sem mudar a imagem), e o `memcpy` da musl no ARM MUST ser medido nos cores
que o usam muito. Uma troca MUST entrar só pelo portão e só para os programas medidos.

#### Scenario: A/B do alocador
- **WHEN** o PPSSPP roda um trecho com e sem o `mimalloc` pré-carregado
- **THEN** o resultado entra no registro, e o `mimalloc` só passa a valer para o PPSSPP se o portão aprovar

### Requirement: Threads e escalonamento pelo controlador de energia
Afinidade da thread do emulador e dos IRQs, retirada dos serviços de fundo do núcleo do jogo,
`uclamp` e ajustes do `schedutil` MUST ser aplicados pelo `lume-powerctl` e pelos perfis de energia
(ver `power-profiles`), sem um segundo controlador, e MUST ser desfeitos ao fim do jogo.

#### Scenario: Afinidade durante o jogo
- **WHEN** um jogo abre com um perfil que fixa a thread do emulador num núcleo
- **THEN** a afinidade é aplicada pelo mesmo serviço que aplica o perfil e desfeita quando o jogo termina, com a troca registrada no `events.log`

#### Scenario: Sem controlador duplicado
- **WHEN** a frente de escalonamento está ativa num jogo
- **THEN** só o `lume-powerctl` muda clocks, afinidade e `uclamp` durante o jogo

### Requirement: Emulação em várias threads
Um core ou emulador que divida o trabalho em mais threads (arcade, PSP) MUST passar pelo portão e
MUST NOT mudar o resultado do jogo: a imagem e o som MUST ficar iguais ao build anterior no mesmo
replay de entrada.

#### Scenario: Arcade com som numa thread própria
- **WHEN** um core de arcade com uma thread de som nova roda o replay de teste
- **THEN** a imagem e o som batem com o build anterior, e o core só entra se o portão aprovar

### Requirement: Todos os núcleos em uso
O projeto MUST medir a carga por núcleo e por thread de cada core pesado e do PPSSPP nos trechos do
placar. Vídeo, áudio, IO e a GPU emulada MAY ir para outros núcleos, e os núcleos ociosos MAY
dormir fundo durante o jogo, pelo `lume-powerctl` e desfeito ao sair; cada passo MUST passar pelo
portão sem mudar o replay de entrada.

#### Scenario: Opção de thread que já existe
- **WHEN** o inventário mostra que um core pesado tem vídeo em thread desligado
- **THEN** a opção é ligada por sistema só se o portão aprovar, e o replay de entrada não muda

#### Scenario: Núcleos ociosos durante o jogo
- **WHEN** um jogo usa um só núcleo e o perfil dele põe os outros em sono profundo
- **THEN** o `lume-powerctl` aplica e desfaz isso ao sair do jogo, e o registro traz o tempo de quadro e a energia com e sem

### Requirement: Clocks dentro da tabela validada
Um ponto de clock novo de CPU ou DRAM MUST usar só tensões da tabela validada do SoC ou do firmware
de fábrica, MUST passar por 30 minutos de carga contínua sem travar e MUST ser usado sob demanda
pelo controlador de energia, nunca fixo. Um ponto acima da tabela mainline segue as regras do modo
overclock (ver `power-profiles`).

#### Scenario: Ponto novo instável
- **WHEN** um ponto de clock novo trava o console antes de 30 minutos de carga contínua
- **THEN** o ponto não entra na imagem

### Requirement: Configuração do kernel como patch numerado
Mudanças de kernel desta frente (modo de preempção, `HZ`, zram, mitigações) MUST entrar como patch
ou fragmento de configuração numerado sobre o kernel fixado e MUST NOT acrescentar nada ao caminho
do boot nem aumentar o tempo de boot além do ruído.

#### Scenario: Troca do modo de preempção
- **WHEN** um fragmento muda o modo de preempção do kernel do R36S
- **THEN** ele é um arquivo numerado, o tempo de boot medido não sobe além do ruído e a mudança só fica se o portão aprovar

### Requirement: Custo da carga de fundo
O projeto MUST medir, por console, quanto o `logd` e os demais serviços consomem de CPU e de energia
durante um jogo, e uma redução desse custo MUST seguir o portão sem perder as métricas que o placar
e os perfis de energia usam.

#### Scenario: Coletor mais barato
- **WHEN** o intervalo ou o método de coleta do `logd` muda para custar menos durante o jogo
- **THEN** as métricas do placar e do controlador de energia continuam disponíveis e o custo medido cai

### Requirement: Registro da frente de sistema
Cada mudança avaliada MUST ter registrado o console, a hipótese, as variantes medidas, o resultado
por classe com o ruído, a energia e a decisão (aceita ou recusada), sem nome de jogo, nome ou
caminho de ROM nem resultado por jogo.

#### Scenario: Mudança recusada
- **WHEN** o `mimalloc` é recusado no GA36
- **THEN** o registro traz o resultado por classe, o ruído e o motivo, sem identificar jogos
