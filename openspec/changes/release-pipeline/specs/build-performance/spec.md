# Spec Delta

## REMOVED Requirements

### Requirement: Proteção de calor do PC
**Reason**: decisão do usuário (2026-12-25): o build não deve mais ser travado pela temperatura. A exigência do sensor também impedia o build nas máquinas do GitHub, que não o expõem.
**Migration**: nada a fazer. As variáveis `LUME_TEMP_MAX` e `LUME_TEMP_GUARD` deixam de ter efeito, e o build avisa uma vez se alguma estiver definida. Quem quiser aliviar o PC reduz as tarefas com `--jobs`.

## ADDED Requirements

### Requirement: Temperatura só como informação
O build MUST NOT pausar, abortar nem deixar de começar por causa da temperatura ou da falta de um
sensor. Quando o sensor existe, o resumo MUST trazer a temperatura máxima do processador.

#### Scenario: PC quente
- **WHEN** a CPU passa de qualquer temperatura durante um build
- **THEN** o build segue até o fim, e o resumo mostra a temperatura máxima

#### Scenario: Máquina sem sensor
- **WHEN** o build roda numa máquina que não expõe o sensor do processador
- **THEN** o build roda normalmente, e o resumo diz que a temperatura não foi medida

## MODIFIED Requirements

### Requirement: Arquiteturas em paralelo
O build completo MUST processar as duas arquiteturas ao mesmo tempo, dividindo entre elas o limite
de tarefas.

#### Scenario: Build completo
- **WHEN** `lume build console` roda com `--jobs 8`
- **THEN** as esteiras do armv7 e do aarch64 rodam juntas, com 4 tarefas cada, e a saída de cada uma tem o prefixo da arquitetura
