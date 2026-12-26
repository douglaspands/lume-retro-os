# Spec Delta

## ADDED Requirements

### Requirement: Sistema Neo Geo Pocket no RetroArch
A distro MUST ter dois sistemas, nos dois consoles, cada um com cor própria nos temas coloridos: Neo Geo Pocket, com a pasta `roms/ngp/` e as extensões `.ngp`, `.zip` e `.7z`, e Neo Geo Pocket Color, com a pasta `roms/ngpc/` e as extensões `.ngc`, `.ngpc`, `.npc`, `.zip` e `.7z`. Nenhum arquivo de BIOS MUST ser exigido. A imagem MUST ter um só build do core. As pastas MUST ser criadas no boot, e um sistema MUST NOT aparecer no launcher sem nenhum jogo.

#### Scenario: Jogo zipado
- **WHEN** o usuário põe um `.zip` com um jogo em `roms/ngp/` ou em `roms/ngpc/`
- **THEN** o jogo aparece no launcher no sistema daquela pasta e abre com imagem, som e controle, sem configuração

#### Scenario: Cartão antigo ganha a pasta
- **WHEN** um cartão gravado antes desta versão inicia com a versão nova
- **THEN** `roms/ngp/` e `roms/ngpc/` passam a existir, um sistema sem jogos não aparece no launcher e nada das outras pastas muda

### Requirement: Controle do Neo Geo Pocket pronto para jogar
O direcional e o analógico esquerdo MUST mover nas oito direções, e os botões A, B e Option do aparelho MUST ter um botão no console, sem configuração.

#### Scenario: Botões do aparelho
- **WHEN** o usuário aperta o botão de baixo, o da direita e o Start do console
- **THEN** o jogo recebe A, B e Option, nessa ordem

### Requirement: Desempenho e saves do Neo Geo Pocket
Os jogos MUST rodar em velocidade cheia nos dois consoles, sem falha de som, sem frequência mínima fixa do processador. O save do cartucho e os save states MUST funcionar como nos outros sistemas: pelos atalhos, pelo menu do Fn e pelo launcher.

#### Scenario: Velocidade cheia
- **WHEN** um jogo de Neo Geo Pocket Color roda por 5 minutos no GA36 ou no R36S
- **THEN** a velocidade fica em pelo menos 95% da nominal e o som não falha

#### Scenario: Save do cartucho
- **WHEN** o usuário grava dentro do jogo, fecha pelo menu do sistema e abre de novo
- **THEN** o progresso está lá

#### Scenario: Console desligado de repente
- **WHEN** o jogo grava no cartucho e o console perde a energia um minuto depois
- **THEN** o save gravado está no cartão ao abrir o jogo de novo

### Requirement: Tela lenta do Neo Geo Pocket e do WonderSwan
Nos jogos de Neo Geo Pocket, Neo Geo Pocket Color e WonderSwan, cada imagem MUST ser misturada com o quadro anterior, de fábrica, inclusive com o quadro que a tela do console não mostra. O usuário MUST poder desligar pelas opções do core.

#### Scenario: Sprite desenhado quadro sim, quadro não
- **WHEN** um jogo desenha um sprite quadro sim, quadro não
- **THEN** o sprite aparece meio transparente, sem piscar

#### Scenario: Opção desligada
- **WHEN** o usuário desliga a opção
- **THEN** a imagem é a do jogo, sem mistura

### Requirement: Cabo link do Neo Geo Pocket e do WonderSwan
Os jogos de Neo Geo Pocket e de WonderSwan com um modo de ligação provado MUST trocar dados entre dois consoles pelo `lume-link`, com cada jogador no próprio jogo, na própria tela e no próprio save. Sem ligação, o jogo MUST rodar como se o cabo não estivesse no aparelho, sem custo de velocidade. A queda da ligação MUST NOT travar o jogo.

#### Scenario: Partida com convite
- **WHEN** um jogador convida o outro num jogo com modo de ligação provado e os dois entram no modo para dois jogadores
- **THEN** os jogos se reconhecem como ligados e a partida acontece, cada um na sua tela

#### Scenario: Cabo tirado no meio
- **WHEN** a ligação cai durante a partida
- **THEN** o jogo continua respondendo e age como num cabo desconectado, e o save não muda por causa da queda

### Requirement: Dois jogadores no MSX e no ColecoVision entre consoles
Um jogo de MSX ou de ColecoVision para dois controles MUST poder ser jogado entre dois consoles pelo `lume-link`: os dois mostram o mesmo jogo, quem convida é o jogador 1 e o convidado é o jogador 2. Os dois consoles MUST usar a mesma BIOS e as mesmas opções de emulação; se não usarem, a partida MUST NOT abrir e a tela MUST dizer que os consoles não se ligam. O modo MUST ser oferecido só se a velocidade ficar em pelo menos 95% da nominal nos dois.

#### Scenario: Dois jogadores
- **WHEN** dois consoles entram numa partida de um jogo de dois controles
- **THEN** cada controle comanda o seu jogador, e as duas telas mostram o mesmo jogo por 10 minutos sem se afastar

#### Scenario: BIOS diferentes
- **WHEN** um console usa a BIOS original e o outro a livre
- **THEN** a partida não abre, e a tela diz que os consoles não se ligam

### Requirement: Modo de partida só depois de provado
Um modo de partida destes sistemas MUST aparecer como disponível só depois da prova entre o GA36 e o R36S. Um modo sem prova, ou abaixo da velocidade pedida, MUST ficar desligado no catálogo, e o jogo sozinho MUST continuar igual.

#### Scenario: Modo reprovado
- **WHEN** a prova de um sistema não chega à velocidade pedida
- **THEN** o convite não é oferecido nesse sistema, e os jogos dele abrem normalmente para um jogador
