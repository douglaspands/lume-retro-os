# Spec Delta

## MODIFIED Requirements

### Requirement: Menu do jogo
A num jogo MUST abrir o menu do jogo com: Iniciar jogo, Save states, Configurações e Favoritos. Num jogo que tem modo de ligação, com o serviço USB rodando, o menu MUST mostrar também "Jogar com outro console", logo depois de Iniciar jogo. Configurações MUST abrir Emulador, Aspecto, Shader, Overclock e Desempenho do jogo; Aspecto e Shader MUST aparecer só quando o emulador efetivo é um core do RetroArch; Overclock e Desempenho MUST aparecer com qualquer emulador, com Padrão, Ligado e Desligado, o Overclock só quando o console publica pontos de overclock. B nas Configurações MUST voltar ao menu do jogo.

#### Scenario: Emulador standalone
- **WHEN** o emulador efetivo de um jogo não é um core do RetroArch
- **THEN** as Configurações do jogo não mostram Aspecto nem Shader, e mostram Overclock e Desempenho

#### Scenario: Core fora do menu principal
- **WHEN** o usuário abre o menu de um jogo sem modo de ligação
- **THEN** vê Iniciar jogo, Save states, Configurações e Favoritos, e o Emulador só aparece dentro de Configurações

#### Scenario: Overclock do jogo
- **WHEN** o usuário troca a linha Overclock nas Configurações de um jogo
- **THEN** a escolha vale a partir da próxima abertura daquele jogo, sem confirmação e sem reiniciar o console

#### Scenario: Outro console ligado
- **WHEN** há outro console ligado e o usuário abre o menu de um jogo com modo de ligação
- **THEN** vê "Jogar com outro console" logo depois de Iniciar jogo, com o nome do outro console

#### Scenario: Nenhum console ligado
- **WHEN** nenhum console está ligado e o usuário escolhe "Jogar com outro console"
- **THEN** o console procura no cabo, com a opção de cancelar, e diz quando não acha ninguém

#### Scenario: Jogo sem modo de ligação
- **WHEN** há outro console ligado e o usuário abre o menu de um jogo sem modo de ligação
- **THEN** o menu é o de sempre, sem "Jogar com outro console"

### Requirement: Configurações do aparelho
O item Configurações MUST oferecer Idioma, Tema, Tela (por enquanto, mostrar ou não o percentual da bateria; ligado de fábrica), Volume, Brilho, Sistema, Cartão, USB (ligar e desligar o acesso de um PC pelo cabo) e Games (com Atualizar listas, uma ação do painel que A executa), numa lista à esquerda, com o painel do item em foco à direita (pouco mais da metade da tela) mostrando o valor, o nível ou o que o item faz, e onde os valores são mudados. Desligar, Suspender e Reiniciar MUST ficar só no menu do sistema, e o menu completo do RetroArch MUST NOT ser oferecido nas Configurações (o acesso a ele volta pela opção de liberar, P-101). A lista MUST dar a volta: para baixo no último item vai ao primeiro, para cima no primeiro vai ao último. Wi-Fi e Bluetooth MUST aparecer só quando houver adaptador presente. As escolhas MUST sobreviver ao reboot.

#### Scenario: Lista que dá a volta
- **WHEN** o foco está em Games, o último item sem adaptador, e o usuário aperta para baixo
- **THEN** o foco vai para o primeiro item

#### Scenario: Sem dongle
- **WHEN** nenhum adaptador Wi-Fi está conectado
- **THEN** o item Wi-Fi não aparece

#### Scenario: Menu do RetroArch
- **WHEN** o usuário procura o menu completo do RetroArch nas Configurações
- **THEN** não há item RetroArch; o acesso volta só pela opção de liberar (P-101)

#### Scenario: Sem Desligar nem RetroArch
- **WHEN** o usuário percorre a lista das Configurações
- **THEN** não há item Desligar, Suspender nem RetroArch; desligar, suspender e reiniciar são pelo menu do sistema (toque no Fn)

#### Scenario: Painel do Cartão
- **WHEN** o usuário põe o foco no item Cartão e entra no painel
- **THEN** vê o espaço livre, a última otimização e a última verificação pelo número do boot, e as ações "Otimizar agora" e "Verificar no próximo boot", que A executa

#### Scenario: Painel do USB
- **WHEN** o usuário põe o foco no item USB
- **THEN** o painel mostra se o acesso está ligado, o endereço do console no cabo quando ligado, e que desligado o cabo serve só para jogar com outro console
