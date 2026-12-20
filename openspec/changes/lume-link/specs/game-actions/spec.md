# Spec Delta

## MODIFIED Requirements

### Requirement: Jogo pausado com o menu do Lume
Ao abrir o menu do Lume, o jogo MUST ser pausado pela ação `pause` do runner (no RetroArch, a pausa do próprio RetroArch, a mesma para qualquer core), sem som. Ao voltar ao jogo, ele MUST ser despausado só se foi o menu que o pausou. Sem `pause` declarada, o sistema MUST congelar o programa enquanto o menu estiver aberto. Numa partida com outro console, o menu MUST abrir sem pausar nem congelar o jogo.

#### Scenario: Jogo parado
- **WHEN** o menu do Lume fica aberto por 10 segundos
- **THEN** o jogo não avança nesse tempo e volta do mesmo ponto ao fechar o menu

#### Scenario: Jogo que já estava pausado
- **WHEN** o jogo estava pausado pelo RetroArch e o usuário abre e fecha o menu do Lume
- **THEN** o jogo continua pausado, como estava

#### Scenario: Runner sem pausa
- **WHEN** o usuário abre o menu do Lume num Port e volta ao jogo
- **THEN** o Port fica parado com o menu aberto e continua de onde estava ao voltar

#### Scenario: Menu numa partida ligada
- **WHEN** um jogador abre o menu do Lume por 30 segundos no meio de uma partida com outro console
- **THEN** o jogo continua correndo por baixo, os botões não chegam a ele, e a partida não cai

## ADDED Requirements

### Requirement: Ações fora da partida ligada
Numa partida com outro console, carregar save state, avanço rápido e Reiniciar MUST ficar sem efeito e fora do menu do Lume. A tela MUST dizer o motivo quando o usuário usa o atalho.

#### Scenario: Carregar estado na partida
- **WHEN** um jogador aperta Fn+L1 numa partida com outro console
- **THEN** o jogo continua de onde estava, e a tela diz que a ação não vale na partida

#### Scenario: Depois da partida
- **WHEN** o usuário abre o mesmo jogo sozinho
- **THEN** carregar save state, avanço rápido e Reiniciar voltam a funcionar
