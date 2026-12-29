# Spec Delta

## Purpose

Define como o cartão do slot 2 soma jogos à biblioteca do cartão do sistema, sem remover nem mudar nada dele, e como ele
entra e sai com segurança.

## ADDED Requirements

### Requirement: Biblioteca do cartão 2 somada à do cartão 1
Com um cartão exFAT ou FAT32 no slot 2, o launcher MUST mostrar numa lista só os jogos de `roms/<sistema>/` dos dois cartões, com as capas de cada um. Pôr o cartão 2 MUST NOT remover, mover nem alterar arquivos de jogos, saves ou states do cartão 1.

#### Scenario: Jogos dos dois cartões
- **WHEN** o cartão 1 tem 10 jogos de NES, o cartão 2 tem outros 5 e o console liga
- **THEN** a grade do NES mostra os 15, sem sufixo

#### Scenario: Sistema só no cartão 2
- **WHEN** só o cartão 2 tem jogos de Mega Drive
- **THEN** o Mega Drive aparece no Dock

### Requirement: Jogo repetido com o sufixo do cartão
Um jogo com o mesmo nome de arquivo e o mesmo sistema nos dois cartões MUST aparecer duas vezes, com SD1 e SD2 no nome mostrado, um ao lado do outro. O sufixo MUST NOT mudar o nome do arquivo e MUST continuar visível quando o nome é cortado. A comparação MUST ignorar maiúsculas. Se as subpastas forem diferentes, o jogo só é repetido quando o nome mostrado também é o mesmo.

#### Scenario: Mesmo jogo nos dois
- **WHEN** o "Jogo X" está nos dois cartões
- **THEN** a lista mostra "Jogo X (SD1)" e, em seguida, "Jogo X (SD2)"

#### Scenario: Mesmo arquivo em pastas diferentes
- **WHEN** cada cartão tem um `disc.cue`, em subpastas diferentes, e os nomes mostrados são diferentes
- **THEN** são dois jogos, sem sufixo

#### Scenario: Mesmo jogo em outra pasta
- **WHEN** o mesmo arquivo, com o mesmo nome mostrado, está em subpastas diferentes nos dois cartões
- **THEN** ele é repetido e recebe o sufixo

#### Scenario: Repetição acaba
- **WHEN** o cartão 2 é retirado
- **THEN** o jogo do cartão 1 volta a aparecer como "Jogo X"

### Requirement: O serviço do cartão parado não fecha o jogo
Se o serviço do cartão parar com um jogo do cartão 2 aberto, o jogo MUST continuar enquanto o cartão estiver no console e respondendo, e o log MUST ter um evento. Se o cartão não estiver mais lá, o jogo MUST ser encerrado como numa retirada.

#### Scenario: Serviço parado com o cartão no lugar
- **WHEN** o serviço do cartão para ou reinicia com um jogo do cartão 2 aberto
- **THEN** o jogo segue, e o log registra que o serviço parou

#### Scenario: Cartão retirado com o serviço parado
- **WHEN** o serviço está parado e o cartão 2 sai
- **THEN** o jogo é encerrado e nada é gravado no cartão 1

### Requirement: Port do cartão 2 não toca no cartão 1
Abrir um port do cartão 2 MUST NOT ler nem gravar a cópia dele no cartão 1. Enquanto os ports só funcionarem no cartão 1, o launcher MUST recusar a abertura antes de qualquer gravação e dizer para copiá-lo para o cartão 1.

#### Scenario: Mesmo port nos dois cartões
- **WHEN** o usuário abre o port do SD2, que também está no SD1
- **THEN** a tela diz que ports abrem do cartão 1, e nenhum arquivo muda em nenhum dos cartões

### Requirement: Progresso separado por cartão
Cada jogo MUST ler e gravar o save e os states no cartão em que está. Favorito, histórico e opções MUST ser separados para o SD1 e o SD2.

#### Scenario: Saves diferentes
- **WHEN** o SD1 está na fase 3, o SD2 na fase 8 e o usuário abre o SD2
- **THEN** o jogo abre na fase 8, grava no cartão 2 e o save do cartão 1 não muda

#### Scenario: Favorito de um só
- **WHEN** o usuário marca o SD2 como favorito
- **THEN** só o SD2 aparece em Favoritos

#### Scenario: Convite de partida para um jogo repetido
- **WHEN** outro console convida para o "Jogo X", que está nos dois cartões deste
- **THEN** o convite diz "Jogo X (SD1)" antes de ser aceito, e é o do SD1, com o save dele, que abre

### Requirement: Configurações do aparelho só no cartão 1
Idioma, tema, brilho, volume, redes, opções de cada sistema e logs MUST vir do cartão 1 e MUST NOT ser gravados no cartão 2. Os que já existam no cartão 2 MUST ser ignorados e preservados.

#### Scenario: Cartão do Lume no slot 2
- **WHEN** um cartão do Lume com outro idioma e outro tema é posto no slot 2
- **THEN** os jogos dele aparecem, o idioma e o tema continuam os do cartão 1, e os dele não mudam

### Requirement: Configurações dos jogos no cartão deles
As opções próprias de um jogo do cartão 2, as opções do core e o mapeamento dos botões usados por ele MUST ficar no cartão 2 e valer em qualquer console. Sem opções de um core no cartão 2, MUST valer uma cópia das do cartão 1.

#### Scenario: Mapeamento viaja com o cartão
- **WHEN** o usuário muda os botões de um jogo do cartão 2 no GA36 e leva o cartão ao R36S
- **THEN** o jogo abre no R36S com os botões mudados

#### Scenario: Cartão 1 não muda
- **WHEN** o usuário muda o shader e os botões de um jogo do cartão 2
- **THEN** o mesmo jogo no cartão 1 continua com o shader e os botões que tinha

#### Scenario: Primeira vez
- **WHEN** um jogo do cartão 2 abre num core cujas opções só existem no cartão 1
- **THEN** ele começa com as opções e os botões do cartão 1

### Requirement: Emulador sempre o do console
O cartão 2 MAY trazer a configuração de um emulador, mas o emulador e o core MUST vir do console. Um core ou runner que esteja no cartão 2 MUST NOT ser executado. Se a configuração pede um emulador que o console não tem, MUST valer o padrão do sistema naquele console, e a escolha MUST continuar guardada no cartão.

#### Scenario: Core que só um console tem
- **WHEN** um jogo do cartão 2 foi configurado no R36S para um emulador que o GA36 não tem, e o cartão vai para o GA36
- **THEN** o jogo abre no GA36 com o emulador padrão dele, e de volta ao R36S abre com o escolhido

#### Scenario: Arquivo de core no cartão
- **WHEN** o cartão 2 traz um arquivo de core junto das configurações
- **THEN** ele é ignorado e preservado

### Requirement: BIOS nos dois cartões
Um jogo de qualquer dos cartões MUST poder usar as BIOS de `bios/` do cartão 1 ou do cartão 2. O cartão 1 MUST valer primeiro, e o cartão 2 MUST ser usado quando falta no 1 o que o jogo pede. Nenhuma BIOS MUST ser copiada de um cartão para o outro.

#### Scenario: BIOS só no cartão 2
- **WHEN** o jogo precisa de uma BIOS que só está em `bios/` do cartão 2
- **THEN** o jogo abre com ela, esteja ele no cartão 1 ou no 2

#### Scenario: BIOS nos dois
- **WHEN** a BIOS está nos dois cartões
- **THEN** o jogo usa a do cartão 1

#### Scenario: BIOS em nenhum
- **WHEN** nenhum dos cartões tem a BIOS exigida
- **THEN** o launcher mostra o aviso de BIOS faltando, com o nome do arquivo

### Requirement: Cartão 2 nunca formatado sem pedido
O sistema MUST NOT formatar nem reparticionar o cartão 2 fora de "Formatar cartão 2" e "Instalar no cartão 2", as duas pedidas e confirmadas pelo usuário. Um cartão que não pode ser lido MUST ser deixado como está, com o motivo no painel Cartão. Um cartão cujo sistema de arquivos ou partição passa do tamanho real dele MUST ser recusado antes de qualquer gravação, mesmo que já tenha sido usado antes.

#### Scenario: Formato desconhecido
- **WHEN** o cartão 2 tem um formato que não é exFAT nem FAT32
- **THEN** nada é gravado nele, e o painel Cartão diz que o formato não é aceito e oferece "Formatar cartão 2"

### Requirement: Cartão do sistema nunca tratado como cartão 2
Antes de montar, formatar ou instalar, o sistema MUST identificar o cartão do sistema pelo que está montado e pelo identificador do cartão, não pelo nome do aparelho. Na dúvida, MUST recusar sem gravar nada.

#### Scenario: Nomes trocados
- **WHEN** o cartão do sistema aparece com o nome que costuma ser o do slot 2
- **THEN** ele não é montado como cartão 2, e "Formatar" e "Instalar" o recusam

#### Scenario: Cartão trocado durante a pergunta
- **WHEN** o usuário confirma a formatação de um cartão, mas outro está no slot
- **THEN** nada é gravado, e a tela pede para começar de novo

### Requirement: Sem custo no boot
O cartão 2 MUST ser procurado só depois da primeira tela do launcher, e a lista do cartão 1 MUST aparecer sem esperar por ele.

#### Scenario: Cartão 2 lento
- **WHEN** o console liga com um cartão 2 grande e nunca lido
- **THEN** a primeira tela aparece no mesmo tempo de um boot sem ele, e os jogos dele entram depois

#### Scenario: Cartão do Lume nos dois slots
- **WHEN** há um cartão do Lume em cada slot
- **THEN** o console inicia pelo cartão do slot 1

### Requirement: Pôr o cartão 2 com o console ligado
Um cartão posto no slot 2 com o console ligado MUST ser reconhecido sem reiniciar.

#### Scenario: Cartão posto no launcher
- **WHEN** o usuário põe o cartão 2 com o launcher na tela
- **THEN** os jogos dele aparecem sem reiniciar o console

#### Scenario: Cartão posto durante um jogo
- **WHEN** o usuário põe o cartão 2 com um jogo do cartão 1 aberto
- **THEN** o jogo continua, e os jogos do cartão 2 aparecem na volta ao launcher

#### Scenario: Contato ruim
- **WHEN** o cartão entra devagar e o contato falha algumas vezes
- **THEN** ele é reconhecido uma vez só, depois de o contato firmar

### Requirement: Remover o cartão 2 com segurança
O painel Cartão MUST oferecer a remoção segura do cartão 2, que grava o pendente, libera o cartão e avisa que ele pode ser tirado.

#### Scenario: Remoção pelo painel
- **WHEN** o usuário escolhe remover o cartão 2 com segurança
- **THEN** a tela diz que ele pode ser tirado, e o cartão não é marcado como sujo

#### Scenario: Cartão ocupado
- **WHEN** o usuário pede a remoção e o cartão 2 não pode ser liberado
- **THEN** a tela diz que ele continua em uso, e nunca que já pode ser tirado

#### Scenario: Gravação perdida antes da remoção
- **WHEN** o usuário pede a remoção e uma gravação no cartão 2 se perdeu sem que ele tenha sido avisado
- **THEN** a tela não diz que o cartão pode ser tirado, e avisa que o último save pode não ter sido gravado

#### Scenario: Mudou de ideia
- **WHEN** o cartão foi liberado, não saiu do slot, e o usuário escolhe usá-lo de novo
- **THEN** os jogos dele voltam à lista

#### Scenario: O serviço recomeça depois de "pode tirar"
- **WHEN** a tela disse que o cartão pode ser tirado, ele continua no slot e o serviço do cartão recomeça
- **THEN** o cartão continua liberado e nada é montado nem gravado nele, até ele sair ou o usuário pedir para usá-lo

### Requirement: Cartão 2 tirado sem aviso
Se o cartão 2 sair sem a remoção segura, o sistema MUST continuar funcionando, tirar os jogos dele da lista e avisar. Um jogo dele em execução MUST ser encerrado, e o aviso MUST dizer o motivo e que vale o último save gravado no cartão. Os saves dele MUST NOT ser gravados no cartão 1 nem no sistema, e os que já tinham sido gravados antes da retirada MUST estar no cartão.

#### Scenario: Retirada no meio do jogo
- **WHEN** o usuário tira o cartão 2 com um jogo dele aberto
- **THEN** o jogo fecha, o launcher volta e diz que o cartão 2 foi retirado

#### Scenario: Volta do cartão
- **WHEN** o mesmo cartão é posto de novo
- **THEN** os jogos voltam com as capas, os favoritos, as opções, os saves e os states que tinham

### Requirement: Cartão 2 que falha no slot
Um cartão 2 que deixa de gravar ou de ler, sem sair do slot, MUST deixar de ser mostrado como em uso, sem espaço livre. Se isso acontece ao fechar um jogo dele, o aviso MUST dizer que o último save pode não ter sido gravado. Um jogo que termina mal com o cartão bom MUST NOT dar esse aviso. O exame do cartão MUST ter limite de tempo e MUST NOT atrasar o launcher nem a partida.

#### Scenario: Falha durante um jogo
- **WHEN** o cartão 2 para de responder com um jogo dele aberto e o jogo é fechado
- **THEN** o launcher volta, diz que o último save pode não ter sido gravado, e o painel mostra o erro

#### Scenario: Falha de um instante
- **WHEN** um exame falha e o seguinte passa
- **THEN** o cartão continua em uso, e o jogo aberto continua

#### Scenario: Gravação perdida num cartão que responde
- **WHEN** a gravação de um save ou state no cartão 2 dá erro e o exame seguinte passa
- **THEN** o jogo continua, e um aviso diz, uma vez, que o save pode não ter sido gravado; com o cartão cheio, o aviso diz isso

#### Scenario: Cartão cheio
- **WHEN** o cartão 2 não tem espaço e pode ser lido
- **THEN** ele continua em uso

### Requirement: Cartão 2 sujo é verificado
Um cartão 2 em exFAT marcado como não desmontado direito MUST ser verificado e reparado antes de receber gravações. Um cartão limpo MUST NOT passar pela verificação.

#### Scenario: Depois de uma retirada sem aviso
- **WHEN** um cartão exFAT tirado sem aviso é posto de novo
- **THEN** ele é verificado antes de os jogos aparecerem, e o resultado vai para o `events.log`

#### Scenario: Reparo que mexe num save
- **WHEN** o reparo muda ou remove um arquivo de `saves/` ou `states/`
- **THEN** a mudança fica registrada no log, e o aviso diz quantos arquivos sumiram ou mudaram e onde está a cópia deles, ou que não há cópia

#### Scenario: Cópia antes do reparo
- **WHEN** a verificação acha erros num cartão 2 e o cartão 1 tem espaço
- **THEN** os saves e states são copiados para uma pasta de recuperação no cartão 1 antes do reparo, fora das pastas dos jogos dele, e a cópia só é apagada se nenhum deles mudou
