# Spec Delta

## ADDED Requirements

### Requirement: Otimização no código do emulador só com ganho medido
Um patch de desempenho no código de um emulador MUST entrar na imagem só quando a medição A/B no console mostrar um ganho acima do ruído em velocidade, quadros mostrados ou clock médio, sem piorar as outras métricas. O relatório de afinação MUST registrar também os patches recusados, sem nome de jogo.

#### Scenario: Patch que ganha
- **WHEN** um jogo de referência roda sem o patch, com o patch e sem o patch de novo, e a diferença passa da variação entre as duas medidas sem ele
- **THEN** o patch entra no aport, numerado, e o relatório recebe o ganho por console

#### Scenario: Patch sem ganho
- **WHEN** a diferença fica dentro da variação entre as duas medidas sem o patch
- **THEN** o patch fica fora da imagem e o relatório diz que ele foi recusado

### Requirement: Otimizações sobrevivem à atualização do emulador
Cada otimização MUST ficar num patch numerado sobre o código intacto e fixado do upstream, aplicável e removível sem os outros patches de desempenho. O patch MUST dizer o que faz, o ganho medido, a origem e como conferi-lo depois de uma versão nova.

#### Scenario: Versão nova do emulador
- **WHEN** a versão fixada do emulador sobe e um patch de desempenho não se aplica mais, ou o upstream já o traz
- **THEN** o build para dizendo qual patch falhou, e ele pode sair sozinho sem impedir os outros de se aplicarem

### Requirement: O jogo continua igual depois da otimização
Um patch de desempenho MUST manter a imagem, o som e o andamento do jogo. Uma diferença que o patch não consiga evitar MUST ser mostrada ao usuário antes de o patch entrar.

#### Scenario: Comparação com o emulador sem o patch
- **WHEN** o mesmo jogo roda com as mesmas entradas nos dois builds
- **THEN** os quadros comparados são iguais, e o som também

#### Scenario: Save state e partida entre os consoles
- **WHEN** um save state gravado antes do patch é aberto, ou uma partida é jogada entre o GA36 e o R36S num sistema que tem partidas
- **THEN** o save state abre e a partida segue sem perder a sincronia
