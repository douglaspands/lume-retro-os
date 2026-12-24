# Spec Delta

## Purpose

Define o Lume Tennis, o jogo de tênis para dois consoles ligados pelo `lume-link`, que serve tanto para jogar quanto como caso de teste repetível de uma partida multiplayer.

## ADDED Requirements

### Requirement: Partida de dois consoles
O jogo MUST ser disputado por exatamente dois consoles, um jogador em cada um, com o papel e o endereço recebidos do Lume pelo contrato das partidas de jogos LÖVE. O jogador do centro saca primeiro.

#### Scenario: Convite aceito
- **WHEN** o jogo abre nos dois consoles pelo convite do launcher
- **THEN** eles se conectam sem nenhuma escolha do usuário e a partida começa com o saque do centro

#### Scenario: Um console abre antes
- **WHEN** um dos consoles abre o jogo antes de o outro estar pronto
- **THEN** ele mostra que está esperando o outro console e a partida começa sozinha quando o outro chega

#### Scenario: Aberto sem partida
- **WHEN** o jogo é aberto direto pela lista, sem um convite
- **THEN** ele explica na tela que precisa de dois consoles e como convidar, e não procura ninguém

### Requirement: Câmera atrás do próprio jogador
Cada console MUST mostrar a quadra sempre de trás do seu próprio jogador, que fica na parte de baixo da tela, com o adversário ao fundo e de frente. A câmera MUST NOT trocar de lado durante a partida.

#### Scenario: A mesma bola nas duas telas
- **WHEN** a bola vai para a direita de quem está no centro
- **THEN** ela aparece indo para a direita na tela do centro e para a esquerda na tela do outro console

#### Scenario: Direcional
- **WHEN** qualquer um dos dois jogadores aperta para a direita
- **THEN** o jogador dele anda para a direita na própria tela

### Requirement: Golpes e mira
O jogador MUST ter três golpes: A forte, B com efeito e X lob. O direcional no momento do golpe MUST escolher o lado e a profundidade da bola. Um golpe apertado um pouco antes de a bola chegar MUST valer quando ela chegar, sem perder precisão.

#### Scenario: Golpe forte com mira
- **WHEN** o jogador segura para a esquerda e aperta A com a bola ao alcance
- **THEN** a bola sai rápida e baixa para a esquerda da tela dele

#### Scenario: Lob
- **WHEN** o jogador aperta X com a bola ao alcance
- **THEN** a bola sobe mais, demora mais a chegar e passa por cima de quem está perto da rede

#### Scenario: Fora do alcance
- **WHEN** o jogador aperta um golpe e a bola não entra no alcance a tempo
- **THEN** ele faz o movimento e a bola segue sem mudança

### Requirement: Onde a bola vai cair
O jogo MUST mostrar no chão a sombra da bola e a marca do lugar onde ela vai quicar, nas duas telas.

#### Scenario: Bola vindo
- **WHEN** o adversário acerta a bola
- **THEN** a marca do quique aparece logo depois do golpe e some quando a bola quica

### Requirement: Saque
Quem saca MUST lançar a bola com um golpe e acertá-la com o segundo. O saque MUST cair na área de saque em diagonal; dois saques errados seguidos dão o ponto ao adversário. Quem saca MUST mudar a cada game.

#### Scenario: Saque bom
- **WHEN** o sacador aperta um golpe, a bola sobe e ele aperta de novo perto do ponto mais alto
- **THEN** a bola cai na área de saque em diagonal do adversário

#### Scenario: Dupla falta
- **WHEN** o sacador erra dois saques seguidos
- **THEN** o ponto é do adversário

### Requirement: Pontuação
Um game MUST contar 15, 30, 40 e game, com o ponto seguinte ao 40 a 40 decidindo o game. Vence a partida quem ganhar 3 games. O placar MUST ficar na tela, com o próprio console sempre na primeira linha.

#### Scenario: Ponto decisivo
- **WHEN** o placar do game está 40 a 40 e um jogador ganha o ponto
- **THEN** esse jogador ganha o game

#### Scenario: Fim da partida
- **WHEN** um jogador ganha o terceiro game
- **THEN** as duas telas mostram o mesmo vencedor e o mesmo placar e oferecem jogar de novo

#### Scenario: Jogar de novo
- **WHEN** os dois jogadores apertam A na tela final
- **THEN** uma partida nova começa na mesma ligação, sem fechar o jogo, com o saque de quem perdeu

#### Scenario: Só um quer jogar de novo
- **WHEN** só um dos jogadores apertou A na tela final
- **THEN** ele vê que está esperando o outro jogador

### Requirement: Estado igual nos dois consoles
Os dois consoles MUST calcular a mesma partida e conferir o estado um do outro pelo menos uma vez por segundo de jogo. Uma diferença MUST ser contada, registrada no log e mostrada na tela, mesmo com a linha de medidas escondida.

#### Scenario: GA36 contra R36S
- **WHEN** um GA36 e um R36S, de arquiteturas diferentes, jogam uma partida inteira
- **THEN** nenhuma conferência dá diferença e o placar final é o mesmo

#### Scenario: Versões diferentes do jogo
- **WHEN** os dois consoles têm versões do jogo que não combinam
- **THEN** a partida não começa e as duas telas dizem que o jogo precisa ser igual nos dois

### Requirement: Perda da ligação
Quando a ligação atrasa, o jogo MUST parar nos dois consoles e continuar do mesmo ponto. Quando ela cai ou fica sem resposta, o jogo MUST avisar na tela em até 5 segundos, MUST NOT travar nem fechar sozinho e MUST NOT voltar àquela partida.

#### Scenario: Atraso curto
- **WHEN** a ligação para por 1 segundo e volta
- **THEN** a partida continua do mesmo ponto, com o mesmo estado nos dois

#### Scenario: Cabo tirado
- **WHEN** o cabo é tirado no meio de um ponto
- **THEN** em até 5 segundos cada console mostra que o outro saiu e como voltar para a lista de jogos

### Requirement: Medidas da ligação na tela
Select MUST mostrar e esconder uma linha com o tempo de ida e volta, o tempo parado esperando o outro console, as conferências feitas e as diferenças. Ela começa escondida.

#### Scenario: Ligar a linha
- **WHEN** o jogador aperta Select durante a partida
- **THEN** a linha aparece só no console dele e a partida não para

### Requirement: Teste sem ninguém nos consoles
O jogo MUST ter um modo automático, ligado só pelo teste, em que cada console joga pelo mesmo caminho dos botões. Ele MUST gravar a cada segundo o resultado e as medidas da partida para o teste ler.

#### Scenario: Partida automática
- **WHEN** o teste abre o jogo nos dois consoles com o modo automático
- **THEN** uma partida é jogada com pontos dos dois lados e cada console grava as mesmas conferências e o mesmo placar

#### Scenario: Ligação com defeito
- **WHEN** o teste repete a partida automática com atraso ou perda na ligação
- **THEN** ela passa pelo mesmo estado, no mesmo quadro de jogo, que a partida com a ligação boa, e o resultado diz quanto ela parou

#### Scenario: Ligação cortada
- **WHEN** o teste corta a ligação no meio da partida
- **THEN** os dois consoles gravam que a ligação caiu e o jogo continua aberto com o aviso

### Requirement: Desempenho nos dois consoles
O jogo MUST calcular 60 quadros de jogo por segundo e desenhar no ritmo do painel nos dois consoles, com a ligação boa.

#### Scenario: Partida automática de 60 segundos
- **WHEN** o teste mede 60 segundos de partida pelo PC, sem defeito na ligação
- **THEN** cada console calcula pelo menos 59,4 quadros por segundo e desenha pelo menos 98% dos quadros do painel dele

### Requirement: Textos no idioma do sistema
Os textos do jogo MUST seguir o idioma do sistema em português, inglês e espanhol, com inglês para os outros.

#### Scenario: Sistema em português
- **WHEN** o idioma do console é português
- **THEN** o placar, os avisos e as dicas aparecem em português
