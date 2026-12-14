# Spec Delta

## ADDED Requirements

### Requirement: Carga da bateria registrada pelo contador do medidor
As métricas do console MUST registrar, a cada amostra, a carga que o medidor da bateria conta e a capacidade que ele aprendeu, em mAh, além da porcentagem. Num console cujo medidor não tem contador de carga, essas colunas MUST ficar vazias, sem mudar as outras colunas.

#### Scenario: Medidor com contador
- **WHEN** o console tem um medidor que expõe a carga contada e a capacidade aprendida
- **THEN** cada linha das métricas traz os dois valores em mAh, no fim da linha

#### Scenario: Medidor sem contador
- **WHEN** o medidor não expõe a carga contada
- **THEN** as duas colunas ficam vazias e as colunas anteriores continuam no mesmo lugar

### Requirement: Gasto de bateria por partida
Ao fim de cada partida, o console MUST registrar no `events.log` o gasto de bateria dela: a queda da carga contada em mAh, a energia somada das amostras em mWh e a corrente e a potência médias. O registro MUST NOT trazer nome de jogo nem caminho de ROM e MUST dizer quando o console esteve no carregador durante a partida.

#### Scenario: Partida na bateria
- **WHEN** uma partida termina com o console descarregando o tempo todo
- **THEN** o `events.log` ganha uma linha `energy` com o core, a duração, os mAh, os mWh e as médias

#### Scenario: Partida no carregador
- **WHEN** o console esteve no carregador em alguma amostra da partida
- **THEN** a linha `energy` termina com `charger`

### Requirement: Descarga acompanhada pelo PC
O projeto MUST ter um comando no PC que acompanha pelo cabo a bateria de um console a intervalos fixos e grava cada leitura num arquivo, inclusive as que o cartão perderia num corte de energia. Quando o console para de responder, o comando MUST continuar perguntando por um tempo e dizer, no resumo, a última leitura antes do corte e se o console voltou sozinho.

#### Scenario: Descarga até o corte
- **WHEN** o console descarrega até desligar com o comando rodando
- **THEN** o arquivo tem a curva até a última leitura, e o resumo traz a tensão do corte e a carga contada no caminho

#### Scenario: Console que religa sozinho
- **WHEN** o console volta a responder sozinho depois de parar
- **THEN** o resumo traz a hora em que ele voltou

### Requirement: Proteção de carga da bateria
O console MUST vir de fábrica com a proteção de carga ligada, em duas camadas: um teto de tensão de carga abaixo da tensão de carga completa, aplicado no carregador do console e válido também com o console desligado; e, com o console ligado, a pausa da carga no nível escolhido (80% de fábrica), que só volta abaixo de 5 pontos desse nível. Cada pausa e cada retomada MUST ser registrada no `events.log`.

#### Scenario: Console ligado no carregador
- **WHEN** o console ligado está no carregador e a carga chega ao nível escolhido
- **THEN** a carga para, o `events.log` registra a pausa, e ela só volta abaixo de 5 pontos do nível

#### Scenario: Console desligado no carregador
- **WHEN** o console está desligado no carregador com a proteção ligada
- **THEN** a carga para no teto de tensão, sem chegar à tensão de carga completa

### Requirement: Carga completa de recalibração
Com a proteção de carga ligada, o console MUST fazer de tempos em tempos uma carga completa, sem teto nem pausa, para o medidor se recalibrar, e MUST registrá-la no `events.log`.

#### Scenario: Carga completa de recalibração
- **WHEN** passou o intervalo da recalibração desde a última carga completa
- **THEN** a próxima carga vai até o fim, sem teto nem pausa, e o `events.log` registra a carga completa

### Requirement: Proteção de carga escolhida pelo usuário
O usuário MUST poder desligar a proteção de carga e escolher o nível na tela de Energia. Com ela desligada, a carga MUST ir até o fim como antes. Um valor inválido no arquivo de ajustes MUST ser ignorado com uma linha no log, valendo o padrão.

#### Scenario: Valor inválido no arquivo de ajustes
- **WHEN** o arquivo de ajustes traz um nível fora da faixa aceita
- **THEN** o console registra a recusa no log e usa o nível de fábrica

### Requirement: Desligamento por bateria crítica escolhido pelo usuário
O usuário MUST poder ligar e desligar, na tela de Energia, o desligamento automático por bateria crítica. Desligado, o console MUST continuar avisando da bateria fraca e MUST seguir até o corte do próprio carregador. A trava de emergência do boot continua valendo nos dois casos, porque protege o cartão de um boot sem energia para terminar.

#### Scenario: Desligamento automático desligado
- **WHEN** o usuário desliga o desligamento por bateria crítica e a bateria chega ao nível crítico
- **THEN** o console avisa da bateria fraca, não se desliga sozinho e registra no `events.log` que o nível crítico foi alcançado com o desligamento desligado

#### Scenario: Desligamento automático ligado
- **WHEN** o desligamento por bateria crítica está ligado e há duas leituras críticas seguidas
- **THEN** o console se desliga pelo caminho normal, como no requisito do desligamento limpo

#### Scenario: Proteção desligada pelo usuário
- **WHEN** o usuário desliga a proteção na tela de Energia
- **THEN** o teto volta à tensão de carga completa e a carga vai até o fim
