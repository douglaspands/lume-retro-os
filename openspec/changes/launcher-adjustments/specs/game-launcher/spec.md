# Spec Delta

## ADDED Requirements

### Requirement: Cores da tela com predefinições
O sistema SHALL oferecer, nas configurações de tela do launcher, as predefinições de cor Padrão, Vivo e
Suave e um ajuste Personalizado. A escolha SHALL valer igual para o launcher, os menus e os jogos, ficar
gravada no cartão e não reduzir a velocidade dos jogos. De fábrica SHALL valer a Padrão, que não altera
a imagem.

#### Scenario: Predefinição escolhida
- **WHEN** o usuário escolhe Vivo e abre um jogo
- **THEN** o launcher, o jogo e o menu do Fn aparecem com as mesmas cores mais fortes

#### Scenario: Volta ao padrão
- **WHEN** o usuário escolhe Padrão
- **THEN** a imagem é a mesma de um console em que a opção nunca foi usada

#### Scenario: Depois de reiniciar
- **WHEN** o console é reiniciado ou volta da suspensão
- **THEN** a predefinição escolhida continua valendo

### Requirement: Cores por console no tema
Um tema MUST poder declarar, por sistema, as cores do item do Dock (fundo e conteúdo, normal e em foco), herdadas como os outros tokens. O logo usado como máscara e a sigla MUST ser pintados nessas cores. Um sistema sem cores declaradas MUST usar as cores gerais do ícone. O tema Lume da imagem MUST trazer as cores oficiais dos logos dos consoles.

#### Scenario: Tema Lume com cores
- **WHEN** o launcher abre com o tema Lume e o Dock mostra SNES e Mega Drive
- **THEN** cada item aparece nas cores oficiais do seu console, com e sem foco

#### Scenario: Tema sem cores por console
- **WHEN** o usuário escolhe o tema Material escuro
- **THEN** todos os itens do Dock aparecem nas cores gerais do ícone, como antes

#### Scenario: Cor inválida
- **WHEN** um tema do cartão declara uma cor inválida para um sistema
- **THEN** o launcher usa a cor herdada para esse token e registra o erro no log

### Requirement: Logo colorido de um tema do cartão
Um tema do cartão MUST poder trazer um logo colorido por sistema, mostrado como imagem com as cores dele, no lugar da máscara pintada. Os temas da imagem MUST NOT trazer logos coloridos.

#### Scenario: Logo colorido no cartão
- **WHEN** o tema do cartão traz um logo colorido do SNES
- **THEN** o item do SNES no Dock mostra o logo com as cores do arquivo, com e sem foco

#### Scenario: Máscara e colorido no mesmo tema
- **WHEN** o tema do cartão traz o logo colorido do SNES e só a máscara do NES
- **THEN** o SNES aparece com o logo colorido e o NES com a máscara pintada na cor do tema

### Requirement: Relógio na tela
O launcher MUST poder mostrar a hora no mesmo lugar em todas as telas, como a bateria, na posição e no formato aprovados no protótipo. Uma opção das Configurações MUST ligar e desligar o relógio. Enquanto a hora do aparelho nunca tiver sido acertada (nenhuma fonte real desde a imagem), o relógio MUST NOT aparecer, para não mostrar uma hora errada.

#### Scenario: Mesmo lugar em todas as telas
- **WHEN** o relógio está ligado e o usuário passa do Dock para a grade, a busca e as Configurações
- **THEN** a hora aparece no mesmo lugar e no mesmo tamanho em todas elas

#### Scenario: Relógio desligado
- **WHEN** o usuário desliga "Mostrar relógio" nas Configurações
- **THEN** a hora some de todas as telas e a escolha sobrevive ao reboot

#### Scenario: Hora nunca acertada
- **WHEN** o aparelho nunca teve a hora acertada pelo cabo, pela rede ou à mão
- **THEN** o relógio não aparece, mesmo ligado

### Requirement: Acertar a hora nas Configurações
As Configurações MUST oferecer o acerto da data e da hora à mão, só com o controle. Confirmado, o acerto MUST valer para o sistema, para o relógio do aparelho e para a hora guardada no cartão, e MUST poder voltar a hora para trás (é uma fonte real, como o cabo e a rede).

#### Scenario: Acerto à mão
- **WHEN** o usuário ajusta a data e a hora com o direcional e confirma
- **THEN** o relógio da tela passa a mostrar a hora nova e ela continua certa depois de desligar e ligar

### Requirement: Telas de carregamento com barra de progresso
O sistema MUST mostrar uma tela própria do Lume, no tema ativo e com barra de progresso, em cada espera: a inicialização do sistema, o carregamento do jogo, a finalização do jogo, o encerramento ou reinício do sistema e as tarefas demoradas. A barra MUST seguir o tipo aprovado para cada tela (por etapas, por bytes ou indeterminada). A tela de inicialização MUST NOT deixar o boot mais lento: ela só usa as etapas que o boot já registra.

#### Scenario: Carregamento do jogo
- **WHEN** o usuário abre um jogo no launcher
- **THEN** a tela de carregamento aparece com a barra avançando pelas etapas até o primeiro quadro do jogo, sem tela preta entre elas

#### Scenario: Tarefa demorada
- **WHEN** uma tarefa demorada do sistema roda com a tela acesa (verificação do cartão, indexação)
- **THEN** a tela mostra o nome da tarefa e a barra de progresso até o fim

#### Scenario: Boot sem atraso
- **WHEN** o console liga com a tela de inicialização
- **THEN** o tempo de boot até o launcher não aumenta em relação ao boot sem ela

### Requirement: Wi-Fi nas Configurações
As Configurações MUST permitir ligar e desligar o Wi-Fi, procurar redes, conectar com senha pelo teclado da tela e esquecer redes salvas, só com o controle. A senha MUST NOT aparecer em argumento de processo nem em log.

#### Scenario: Conectar a uma rede nova
- **WHEN** o usuário escolhe uma rede com cadeado, digita a senha e confirma
- **THEN** o console conecta, a rede fica salva e reconecta sozinha depois do reboot

### Requirement: Bluetooth nas Configurações
As Configurações MUST permitir ligar e desligar o Bluetooth, procurar a pedido, parear, conectar, desconectar e esquecer aparelhos. Com um fone conectado, o som MUST ir para ele e voltar ao alto-falante quando ele desconecta, sem reiniciar o jogo.

#### Scenario: Fone Bluetooth
- **WHEN** o usuário pareia um fone pelo painel e abre um jogo
- **THEN** o som do jogo sai no fone, as teclas de volume mexem nele, e ao desligar o fone o som volta ao alto-falante

### Requirement: Modo avançado
As Configurações MUST oferecer um "Modo avançado", desligado de fábrica, que, ligado com confirmação, libera o menu completo do RetroArch durante o jogo; desligado, o menu do RetroArch MUST ficar preso ao Quick Menu.

#### Scenario: Liberar o RetroArch
- **WHEN** o usuário liga o Modo avançado e abre o menu do RetroArch num jogo
- **THEN** ele consegue sair do Quick Menu para a tela principal do RetroArch, e com o modo desligado não consegue

### Requirement: Splash de boot com saída para o console
O boot MUST mostrar o splash do Lume no lugar das mensagens do sistema, do primeiro ponto em que a imagem desenha na tela até o launcher. Apertar o R2 em qualquer momento do splash MUST fechar o splash e mostrar o console com as mensagens do boot desde o começo; o boot MUST continuar no console até o launcher. Quando uma etapa do boot falha ou o boot para no shell de emergência, o splash MUST dar lugar ao console com o erro, sem o R2. O splash MUST NOT deixar o boot mais lento e MUST NOT apagar nem encurtar o log do boot.

#### Scenario: Boot normal
- **WHEN** o console liga sem nenhum botão apertado
- **THEN** a tela não mostra texto do sistema e o splash fica até o Dock aparecer, sem piscar entre eles

#### Scenario: R2 no meio do boot
- **WHEN** o usuário aperta o R2 com o splash na tela
- **THEN** o splash some, o console mostra as mensagens do boot desde o começo e o boot continua no console até o launcher

#### Scenario: Falha no boot
- **WHEN** uma etapa do boot falha ou o boot para no shell de emergência
- **THEN** o console aparece sozinho, com o erro na tela, sem precisar do R2

#### Scenario: Boot sem atraso
- **WHEN** o console liga com o splash
- **THEN** o tempo de boot até o launcher não aumenta em relação ao boot sem ele, e o log do boot tem as mesmas linhas

### Requirement: Slots de save state e avisos na tela
O menu do jogo MUST oferecer slots de save state sem número máximo, numa lista rolável, cada um com a imagem, a data e a hora, e MUST permitir apagar um slot depois de uma confirmação. O menu do Lume durante o jogo MUST oferecer gravar o estado, carregar o estado e escolher o slot atual, além dos atalhos do Fn. Durante o jogo, gravar, carregar ou trocar de slot, pelo menu do Lume ou pelos atalhos do Fn, MUST mostrar um aviso curto do Lume com o slot e o resultado, também quando a ação falha (slot vazio, erro de gravação). O aviso MUST ser desenhado pelo sistema, não pelo RetroArch. Um runner sem save state MUST NOT mostrar esses avisos.

#### Scenario: Gravar pelo atalho
- **WHEN** o usuário aperta Fn+R1 num jogo do RetroArch
- **THEN** o estado é gravado no slot atual e aparece o aviso "Estado gravado" com o número do slot

#### Scenario: Carregar um slot vazio
- **WHEN** o usuário carrega um slot sem estado gravado
- **THEN** aparece o aviso de falha com o slot, e o jogo continua de onde estava

#### Scenario: Vários slots no menu do jogo
- **WHEN** o usuário abre os save states de um jogo com vários estados gravados
- **THEN** cada slot aparece com a imagem, a data e a hora em que foi gravado

#### Scenario: Gravar pelo menu do Lume
- **WHEN** o usuário abre o menu do Lume num jogo do RetroArch, escolhe o Slot 3 e depois "Gravar estado"
- **THEN** o menu fecha, o estado do jogo é gravado no Slot 3 e aparece o aviso "Estado gravado" com o Slot 3

#### Scenario: Apagar um slot
- **WHEN** o usuário apaga um slot na lista de save states e confirma com "Sim"
- **THEN** o estado e a imagem do slot saem do cartão e o slot some da lista; com "Não", nada muda

### Requirement: Dica do Fn no meio da barra de baixo
Na tela principal do launcher (a lista de consoles), a dica do Fn MUST ficar no centro horizontal da barra de dicas de baixo, alinhada ao botão Fn do console, com as outras dicas dos lados, sem se sobrepor a elas em nenhum dos três idiomas.

#### Scenario: Dica do Fn centrada
- **WHEN** a lista de consoles está na tela, em qualquer idioma
- **THEN** a dica "Fn Menu" aparece centrada sob o meio da tela, com "◀▶ Navegar" à esquerda e "A Selecionar" à direita

### Requirement: Sobre nas Configurações
As Configurações do launcher MUST ter um item "Sobre" (en "About", es "Acerca de") que mostra a versão do sistema (versão, build e data), o console, o kernel e as bibliotecas principais com a versão: SDL3, `sdl2-compat`, Mesa, RetroArch e a base glibc dos jogos. Os dados MUST ser lidos ao abrir a tela, e MUST NOT haver leitura nem processo novo no boot.

#### Scenario: Abrir o Sobre
- **WHEN** o usuário abre o item Sobre nas Configurações
- **THEN** a tela mostra a versão e o build gravados no sistema, o console, o kernel e as versões das bibliotecas principais, iguais às do manifesto do build instalado

#### Scenario: Todos os pacotes
- **WHEN** o usuário entra em "Todos os pacotes"
- **THEN** uma lista rolável mostra cada pacote instalado com a versão, sem corte a 640x480 nos três idiomas

#### Scenario: Nada no boot
- **WHEN** o console inicia e o usuário não abre o Sobre
- **THEN** nenhum dado do Sobre é lido, e o tempo até o launcher não muda

### Requirement: Turbo no X e no Y
Nos sistemas cujo controle tem só dois botões na frente, segurar o Y MUST repetir o B e segurar o X MUST repetir o A, sem configuração. Nos outros sistemas, o X e o Y MUST continuar com a função deles.

#### Scenario: Botão de turbo segurado
- **WHEN** o usuário segura o Y num jogo de NES
- **THEN** o jogo recebe o B apertado e solto várias vezes por segundo, a partir do primeiro quadro, até o Y ser solto

#### Scenario: Sistema com mais botões
- **WHEN** o usuário aperta o X ou o Y num jogo de Super Nintendo
- **THEN** o jogo recebe o próprio X ou Y, sem repetição

### Requirement: Bordas nos portáteis emulados
Nos portáteis emulados, as faixas que o jogo não ocupa MUST mostrar uma borda com a aparência do aparelho. A imagem do jogo MUST NOT mudar de tamanho nem de lugar. Os desenhos MUST NOT ter marca de fabricante.

#### Scenario: Jogo de um portátil
- **WHEN** o usuário abre um jogo de Game Boy
- **THEN** as faixas dos lados mostram a borda, e o jogo ocupa a mesma área de antes

#### Scenario: Console de TV
- **WHEN** o usuário abre um jogo de Super Nintendo
- **THEN** nenhuma borda aparece

## MODIFIED Requirements

### Requirement: Ícones de console próprios
Os itens do Dock MUST ser desenhados pelo tema a partir do nome e da sigla do sistema, nas cores que o tema declara para o sistema. A imagem MUST NOT vir de um logotipo de fabricante trazido pela distro; as cores sozinhas não são logotipo. Um tema instalado pelo usuário no cartão MAY trazer imagens próprias para os ícones, em máscara ou coloridas.

#### Scenario: Imagem padrão
- **WHEN** o launcher abre com o tema padrão
- **THEN** cada console aparece como um tile com a sigla (por exemplo "SNES"), nas cores do console, e nenhum arquivo de logotipo de fabricante é lido
