## MODIFIED Requirements

### Requirement: Prioridade do jogo
Durante o jogo, os processos do jogo MUST ter prioridade de CPU e de disco acima dos serviços em segundo plano do sistema (índice de jogos, playlists, sincronização de saves, logs), sem passar à prioridade de tempo real, e o agrupamento automático do kernel MUST NOT anular essa prioridade. O daemon de entrada MUST ter prioridade acima do jogo, para o Fn+Start continuar encerrando um jogo travado.

O trabalho em segundo plano que pode esperar (índice de jogos e playlists) MUST parar enquanto um jogo está aberto e continuar depois dele, sem segurar trava nem deixar arquivo pela metade durante a espera. Ele MUST NOT esperar por um jogo que não existe mais, nem quando o supervisor morreu. Controle, som, energia, calor, bateria, sono, gravação de saves e a ligação entre consoles MUST NOT parar nem perder prioridade.

#### Scenario: Serviço de fundo com o jogo aberto
- **WHEN** o índice de jogos roda enquanto um jogo está aberto
- **THEN** os processos do jogo têm prioridade maior que o índice, e nenhum deles roda em tempo real

#### Scenario: Jogo travado
- **WHEN** um jogo trava ocupando a CPU inteira e o usuário aperta Fn+Start
- **THEN** o jogo é encerrado e o launcher volta

#### Scenario: Jogo aberto no meio do índice
- **WHEN** um jogo é aberto enquanto o índice monta a lista de um sistema
- **THEN** o índice larga esse sistema, solta a trava do cache, dorme até o jogo terminar e o refaz inteiro

#### Scenario: Jogos abertos e fechados em seguida
- **WHEN** o usuário abre e fecha vários jogos em seguida e o índice nunca tem tempo de terminar um sistema
- **THEN** depois de largar o mesmo sistema três vezes, o índice o termina na prioridade mais baixa, mesmo com um jogo aberto

#### Scenario: Jogo copiado durante a partida
- **WHEN** o cabo do PC sai ou um cartão entra com jogos novos enquanto um jogo está aberto
- **THEN** os jogos novos aparecem no launcher depois que o jogo termina

#### Scenario: Supervisor morto
- **WHEN** o `lume-run` morre com um jogo aberto
- **THEN** o trabalho que esperava continua na hora
