# Spec Delta

## ADDED Requirements

### Requirement: Sistema Saturn
A distro MUST ter o sistema Sega Saturn, com a pasta `roms/saturn/`, as extensões `.chd`, `.cue`, `.ccd`, `.mds` e `.m3u` e cor própria nos temas coloridos. A pasta MUST ser criada no boot, e o sistema MUST NOT aparecer no launcher sem nenhum jogo. Cada console MUST ter um só emulador de Saturn.

#### Scenario: Jogo de um disco
- **WHEN** o usuário põe um jogo `.chd` em `roms/saturn/` de um console aprovado na prova do Saturn
- **THEN** o jogo aparece no launcher e abre com imagem, som e controle, sem configuração

#### Scenario: Cartão antigo ganha a pasta
- **WHEN** um cartão gravado antes desta versão inicia com a versão nova
- **THEN** `roms/saturn/` passa a existir e nada das outras pastas muda

### Requirement: Saturn oferecido só no console aprovado
O sistema Saturn MUST ser oferecido num console só depois que os jogos-alvo forem medidos nele e o usuário aprovar o resultado. A reprovação num console MUST NOT impedir o sistema no outro.

#### Scenario: Só um console aprovado
- **WHEN** a prova passa no R36S e é reprovada no GA36
- **THEN** o R36S oferece o Saturn, e no GA36 o sistema não aparece no launcher

### Requirement: Jogos de Saturn com vários discos
Um jogo de vários discos MUST aparecer uma vez só na lista, por um arquivo `.m3u`, e o jogador MUST poder trocar de disco sem fechar o jogo.

#### Scenario: Troca de disco
- **WHEN** o jogo pede o segundo disco e o jogador escolhe o próximo disco no menu
- **THEN** o jogo continua a partir do mesmo ponto, com o mesmo save

### Requirement: BIOS do Saturn escolhida pelo jogo
O console MUST escolher sozinho, para cada jogo, entre a BIOS original do cartão e a livre do emulador. A BIOS original MUST ser opcional e MUST NOT vir na imagem.

#### Scenario: Jogo que não abre com a original
- **WHEN** o cartão tem a BIOS original e o usuário abre um jogo que só funciona sem ela
- **THEN** o jogo abre com a BIOS livre, sem o usuário mudar nada

#### Scenario: Jogo que precisa da original, ausente
- **WHEN** o usuário abre um jogo que precisa da BIOS original e ela não está no cartão
- **THEN** a tela diz, no idioma do sistema, qual arquivo falta e em que pasta, e o launcher volta

#### Scenario: Jogo sem informação
- **WHEN** o usuário abre um jogo que não está na lista de BIOS do sistema
- **THEN** o jogo abre com a BIOS livre

### Requirement: Controle do Saturn pronto para jogar
Os seis botões, L, R, Start e o direcional do Saturn MUST ter um botão no console, sem configuração. O analógico esquerdo MUST funcionar como o controle 3D nos jogos que o aceitam e como direcional nos outros.

#### Scenario: Botões do Saturn
- **WHEN** o usuário aperta os botões da esquerda, de baixo e da direita, e depois L1, o de cima e R1
- **THEN** o jogo recebe A, B e C, e depois X, Y e Z, nessa ordem

#### Scenario: Jogo sem suporte ao controle 3D
- **WHEN** o usuário move o analógico esquerdo num jogo que só conhece o controle comum
- **THEN** o jogo responde como se fosse o direcional

### Requirement: Desempenho dos jogos-alvo do Saturn
Num console aprovado, cada jogo listado como aprovado em `docs/CATALOG.md` MUST rodar em pelo menos 95% da velocidade nominal, sem falha de som. O GA36 MUST poder deixar de mostrar quadros para manter essa velocidade. Os jogos medidos abaixo da meta MUST NOT constar como aprovados.

#### Scenario: Jogo aprovado
- **WHEN** um jogo aprovado roda por 5 minutos no console
- **THEN** a velocidade fica em pelo menos 95% da nominal e o som não falha

#### Scenario: GA36 atrasado no desenho
- **WHEN** o desenho não acompanha o jogo no GA36
- **THEN** alguns quadros deixam de aparecer, e o jogo e o som seguem na velocidade certa

### Requirement: Saves do Saturn
A memória de saves do Saturn e os save states MUST ficar em `ROMS` e MUST funcionar como nos outros sistemas: pelos atalhos, pelo menu do Fn e pelo launcher.

#### Scenario: Save do jogo
- **WHEN** o usuário grava dentro do jogo, fecha com Fn+Start e abre de novo
- **THEN** o progresso está lá

#### Scenario: Console desligado de repente
- **WHEN** o jogo grava na memória de saves e o console perde a energia um minuto depois
- **THEN** o save gravado está no cartão ao abrir o jogo de novo

### Requirement: Transparência por pontos do Saturn
Um objeto que o jogo desenha com pontos alternados para parecer transparente MUST aparecer meio transparente, de fábrica, sem mudar o resto da imagem. O usuário MUST poder desligar.

#### Scenario: Sombra feita de pontos
- **WHEN** um jogo desenha uma sombra com pontos alternados
- **THEN** a sombra aparece como um véu contínuo, com o fundo visível através dela

#### Scenario: Opção desligada
- **WHEN** o usuário desliga a opção
- **THEN** a imagem é a do emulador, com os pontos
