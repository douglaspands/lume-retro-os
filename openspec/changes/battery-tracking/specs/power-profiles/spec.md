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
