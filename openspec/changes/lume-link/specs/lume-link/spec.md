# Spec Delta

## Purpose

Define como consoles com o Lume se ligam entre si e jogam juntos: a descoberta, os pares de consoles aceitos, o convite, a compatibilidade dos jogos, a proteção dos saves e o que acontece quando a ligação cai.

## ADDED Requirements

### Requirement: Descoberta do outro console
Com dois consoles Lume ligados pelo cabo, um no papel host e o outro no papel device, cada um MUST reconhecer o outro e mostrar o nome e o modelo dele em até 10 segundos, sem configuração.

#### Scenario: Cabo entre dois consoles
- **WHEN** o usuário liga dois consoles ligados e no launcher pelo arranjo de cabo documentado
- **THEN** em até 10 segundos os dois mostram o nome e o modelo do outro, e o `events.log` registra a ligação

#### Scenario: PC na ponta do cabo
- **WHEN** o cabo vai a um PC
- **THEN** nenhum console aparece como ligado, e o MTP e o SSH funcionam como antes

### Requirement: Pares de consoles
A ligação MUST funcionar entre R36S e GA36, provada em aparelho. O código MUST tratar também dois R36S e dois GA36, com testes no PC; a prova com dois aparelhos iguais está fora desta change (P-151 em `docs/PENDENCIAS.md`). Num par com um GA36 no papel host, uma fonte externa de 5 V MAY ser exigida, e a documentação MUST dizer quando.

#### Scenario: R36S com GA36
- **WHEN** o R36S está no papel host e o GA36 no papel device
- **THEN** a ligação se forma sem fonte externa

#### Scenario: Dois R36S, no PC
- **WHEN** um teste sem aparelho põe dois R36S no mesmo cabo
- **THEN** só o que sondou primeiro alimenta o cabo e é o centro, e o outro vira device e membro, sem escrever o papel host

#### Scenario: Dois GA36, no PC
- **WHEN** a documentação é lida para o par de dois GA36
- **THEN** ela diz que o GA36 no papel host precisa da energia externa que o hub alimentado dá, e a falta dela cai no requisito de falta de energia

### Requirement: Falta de energia no papel host
Quando um console que não fornece 5 V está no papel host e a ligação não se forma por falta de energia, a tela MUST dizer isso e orientar a inverter o cabo ou ligar a fonte.

#### Scenario: Adaptador no GA36 sem fonte
- **WHEN** o adaptador OTG está no GA36 sem fonte externa e a porta fica sem 5 V
- **THEN** o launcher mostra a orientação, e o `events.log` registra a causa

### Requirement: Sessão preparada para mais consoles
A sessão MUST identificar cada console por um número de membro e MUST NOT supor que há exatamente dois. O número máximo de consoles numa partida MUST vir do modo de ligação do jogo.

#### Scenario: Três membros na sessão
- **WHEN** um teste sem aparelho apresenta três membros ao console do centro
- **THEN** a sessão lista os três, e um convite para um modo de dois jogadores aceita só um deles

### Requirement: Versões diferentes do sistema
Consoles com versões incompatíveis do protocolo MUST NOT formar sessão, e os dois MUST mostrar qual deles precisa ser atualizado.

#### Scenario: Um console desatualizado
- **WHEN** um console com uma versão incompatível é ligado a outro
- **THEN** nenhuma partida é oferecida, e a tela diz qual console atualizar

### Requirement: Convite
Qualquer console da sessão MUST poder convidar. O outro MUST mostrar quem convida e o jogo, com as opções de aceitar e recusar, e nenhum jogo MUST abrir sem o aceite.

#### Scenario: Convite aceito
- **WHEN** um console convida e o outro escolhe um jogo compatível e aceita
- **THEN** o jogo abre nos dois em até 15 segundos, já ligados

#### Scenario: O mesmo jogo no outro console
- **WHEN** o convidado aceita e tem o jogo do convite, pelo nome da lista ou do arquivo, sem contar região, pontuação e acentos
- **THEN** a partida segue com esse jogo, sem perguntar qual

#### Scenario: Convite recusado
- **WHEN** o outro console recusa ou não responde em 5 minutos
- **THEN** quem convidou vê o motivo e volta ao menu do jogo

#### Scenario: Outro console com um jogo aberto
- **WHEN** o console convidado está num jogo, de qualquer emulador ou programa
- **THEN** o jogo dele pausa e a tela pergunta se ele aceita jogar com quem convidou

#### Scenario: Convite aceito com um jogo aberto
- **WHEN** o convidado aceita no meio de um jogo e tem o jogo do convite
- **THEN** o jogo dele fecha como pelo menu, e o jogo do convite abre já na partida, sem mais nenhum botão

#### Scenario: Convite recusado com um jogo aberto
- **WHEN** o convidado recusa no meio de um jogo
- **THEN** o jogo dele continua de onde estava, e quem convidou vê que o convite não foi aceito e continua de onde parou

#### Scenario: Convidar sem ligação formada
- **WHEN** o jogador escolhe jogar com outro console, no menu do jogo do launcher ou no jogo aberto, e nenhum console está na sessão
- **THEN** o sistema procura no cabo por até 25 segundos, e no launcher o convite sai sozinho quando o outro console responde

#### Scenario: Convite aceito sem jogo compatível
- **WHEN** o convidado aceita e não tem nenhum jogo que se ligue ao do convite
- **THEN** a tela dele diz isso, e quem convidou vê que o convite não foi aceito

### Requirement: Compatibilidade conferida antes de abrir
Antes de abrir a partida, o sistema MUST conferir que os consoles têm a mesma versão do core e um modo de ligação em comum para os jogos escolhidos. Jogos diferentes MUST ser aceitos quando o modo de ligação os permite.

#### Scenario: Versões diferentes da mesma família
- **WHEN** cada console escolhe uma versão diferente de uma família de jogos que troca dados entre si
- **THEN** a partida abre, com o mesmo modo de ligação nos dois

#### Scenario: Sem modo em comum
- **WHEN** os jogos escolhidos não têm modo de ligação em comum
- **THEN** a partida não abre, e a tela diz que esses jogos não se ligam

### Requirement: Cabo link do GBA, GB e GBC
Os jogos de GBA, GB e GBC com um modo de ligação provado MUST trocar dados e jogar a dois pela ligação, com cada jogador na própria tela e no próprio save.

#### Scenario: Troca no GBA
- **WHEN** dois jogadores concluem uma troca num jogo de GBA com modo provado e gravam
- **THEN** cada save tem o resultado da troca depois de reabrir o jogo sozinho

#### Scenario: Partida no GB ou GBC
- **WHEN** dois jogadores abrem uma partida num jogo de GB ou GBC com modo provado
- **THEN** os jogos se reconhecem como ligados pelo cabo, e uma troca é concluída

#### Scenario: Velocidade durante a partida
- **WHEN** uma partida de GBA dura 10 minutos entre o R36S e o GA36
- **THEN** os dois ficam em pelo menos 98% da velocidade normal, sem desconectar

### Requirement: Cópia dos saves antes da partida
Cada console MUST copiar o save do jogo antes de abrir a partida e manter as 5 últimas cópias de cada jogo. Sem a cópia confirmada, a partida MUST NOT abrir. O usuário MUST poder restaurar uma cópia pelo launcher.

#### Scenario: Cartão cheio
- **WHEN** não há espaço para a cópia do save
- **THEN** a partida não abre, e a tela diz o motivo

#### Scenario: Restaurar depois de uma troca cortada
- **WHEN** o usuário escolhe restaurar a cópia feita antes da partida
- **THEN** o jogo abre com o save de antes da partida

### Requirement: Queda da ligação
Se o cabo sair ou o outro console terminar, o jogo MUST continuar aberto, e a tela MUST avisar em até 5 segundos. O sistema MUST NOT alterar o save por causa da queda.

#### Scenario: Cabo retirado
- **WHEN** o cabo é retirado no meio da partida
- **THEN** os dois mostram o aviso em até 5 segundos, e cada jogo continua aberto no próprio console

#### Scenario: Um jogador encerra
- **WHEN** um jogador encerra o jogo pelo Fn+Start
- **THEN** o save dele é gravado como em qualquer jogo, e o outro recebe o aviso

### Requirement: Console acordado durante a partida
Durante a partida, o console MUST NOT suspender por falta de uso. Se o usuário suspender, a partida MUST terminar antes, com aviso ao outro console.

#### Scenario: Jogador esperando a vez
- **WHEN** um jogador fica sem apertar botões por mais tempo que a suspensão automática
- **THEN** o console dele continua ligado e na partida

### Requirement: Opções do usuário preservadas
As opções usadas numa partida MUST valer só para ela. A configuração do emulador e a do jogo MUST ficar iguais depois da partida.

#### Scenario: Jogo sozinho depois da partida
- **WHEN** o usuário abre o mesmo jogo sozinho depois de uma partida
- **THEN** o jogo usa o emulador e as opções de antes, sem esperar outro console

### Requirement: Rede só durante o uso
As portas da sessão e da partida MUST escutar só no endereço da ligação e só enquanto ela existe. Nenhuma MUST aparecer em outra interface de rede, e nenhum pacote MUST ser encaminhado entre interfaces.

#### Scenario: Wi-Fi ligado ao mesmo tempo
- **WHEN** o console tem o Wi-Fi conectado durante uma partida pelo cabo
- **THEN** nenhuma porta da sessão nem da partida aceita conexão pelo Wi-Fi

#### Scenario: Depois da partida
- **WHEN** a partida termina e o cabo é retirado
- **THEN** nenhuma porta da ligação continua aberta

### Requirement: Sem custo sem outro console
Sem outro console ligado, nenhum processo da ligação MUST ficar rodando, e o tempo de boot MUST NOT aumentar. A procura por outro console depois de ligar um cabo MUST durar no máximo 60 segundos.

#### Scenario: Boot sem cabo
- **WHEN** o console liga sem nada na porta OTG
- **THEN** nenhum processo do `lume-link` está rodando

#### Scenario: Cabo no PC
- **WHEN** o cabo está num PC há mais de 60 segundos
- **THEN** nenhum processo do `lume-link` está rodando
