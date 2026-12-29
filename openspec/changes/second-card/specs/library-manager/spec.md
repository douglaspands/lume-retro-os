# Spec Delta

## Purpose

Define o app do Lume que copia, move e remove jogos, saves e states entre os cartões, sem que uma operação perca ou
substitua dados sem o usuário pedir.

## ADDED Requirements

### Requirement: App de arquivos no launcher
O launcher MUST ter um app, usado só com o gamepad, que lista jogos, saves e states por sistema, com o cartão e o tamanho de cada um e o espaço livre dos cartões. Os textos MUST seguir o idioma do launcher.

#### Scenario: Ver o que ocupa espaço
- **WHEN** o usuário abre o app com os dois cartões no console
- **THEN** vê o espaço livre de cada cartão e pode abrir os jogos, saves e states de cada um

#### Scenario: Só o cartão 1
- **WHEN** não há cartão no slot 2
- **THEN** o app continua disponível, e o único destino é o cartão 1

### Requirement: Copiar um jogo leva tudo
Copiar um jogo MUST levar todos os arquivos dele, a capa, o save, os states e as opções e o mapeamento próprios dele, do SD1 ou do SD2 para qualquer um dos dois. Depois da cópia, os dois jogos MUST ter progresso separado.

#### Scenario: Do SD1 para o SD2
- **WHEN** o usuário copia um jogo com save e 2 states para o cartão 2, que não o tem
- **THEN** o SD2 abre com o mesmo save e os mesmos 2 states, e o SD1 não muda

#### Scenario: Jogo de vários arquivos
- **WHEN** o usuário copia um jogo de CD formado por um `cue` e vários `bin`
- **THEN** todos os arquivos vão para o destino e o jogo abre nele

### Requirement: Cópia numerada quando o destino já tem o jogo
Se o destino já tem o jogo, a cópia MUST entrar com o próximo número livre no nome ("Jogo X 2") e com o save e os states da origem. Ela MUST NOT substituir nem usar o nome de outro jogo, save ou state.

#### Scenario: Segunda cópia no mesmo cartão
- **WHEN** o "Jogo X" está no cartão 2 e o usuário o copia para o cartão 2
- **THEN** aparece "Jogo X 2 (SD2)" com save e states próprios, e o original não muda

#### Scenario: Número já usado por outro jogo
- **WHEN** a cópia usaria o nome de um arquivo que já existe
- **THEN** o app usa o número seguinte que estiver livre

### Requirement: Recusa explicada da cópia numerada
Num sistema em que a cópia no mesmo cartão não abriria ou dividiria o save com o original, o app MUST recusá-la antes de gravar e dizer o motivo. A cópia para um cartão que não tem o jogo MUST continuar disponível.

#### Scenario: Arcade no mesmo cartão
- **WHEN** o usuário tenta uma segunda cópia de um jogo de arcade no mesmo cartão, e o sistema não a permite
- **THEN** o app explica o motivo e nada é gravado

### Requirement: Save que não pode ser separado
Quando o save de um jogo não pode ser levado sem apagar o de outro, o app MUST avisar antes de copiar ou mover e MUST NOT tocar no save do destino. Ao mover, o save da origem MUST ser mantido.

#### Scenario: Arquivo de saves comum a todos os jogos
- **WHEN** o emulador guarda os saves de todos os jogos num arquivo só e o destino já tem o dele
- **THEN** o app avisa que o save não vai junto, e o usuário decide se continua

### Requirement: Mover só depois de conferir
Mover MUST copiar, conferir o conteúdo lido de volta do cartão e só então apagar a origem. Se a cópia ou a conferência falhar, a origem MUST continuar inteira.

#### Scenario: Conferência falha
- **WHEN** o arquivo lido do destino difere da origem
- **THEN** o app mostra o erro, apaga a cópia e mantém a origem

### Requirement: Remover com confirmação
Remover um jogo MUST perguntar se sai só o jogo ou o jogo com o save e os states, com o foco em Cancelar. "Só o jogo" MUST manter o save e os states no cartão.

#### Scenario: Só o jogo
- **WHEN** o usuário remove só o jogo e depois o copia de volta
- **THEN** ele abre com o save que tinha

#### Scenario: Engano
- **WHEN** a pergunta aparece e o usuário aperta A sem mover o foco
- **THEN** nada é removido

### Requirement: Save sozinho
O app MUST copiar, mover e remover o save de um jogo sem o jogo. Se o destino já tem um save, MUST perguntar antes de substituir e MUST guardar uma cópia do antigo.

#### Scenario: Destino com save
- **WHEN** o usuário copia o save do SD1 para o SD2, que já tem um, e confirma
- **THEN** o SD2 abre com o save copiado, e o antigo pode ser recuperado

### Requirement: State sozinho
O app MUST copiar, mover e remover um state sem o jogo, com a foto e o registro do core dele. Um state copiado MUST ir para um slot livre do destino, sem substituir outro.

#### Scenario: Slot ocupado
- **WHEN** o usuário copia o slot 1 do SD1 para o SD2, que já tem o slot 1
- **THEN** o state entra no primeiro slot livre do SD2, com a foto, e o slot 1 dele não muda

### Requirement: Espaço conferido antes
O app MUST conferir, antes de gravar, se tudo cabe no destino e se o formato do cartão aceita o tamanho de cada arquivo.

#### Scenario: Sem espaço
- **WHEN** o jogo não cabe no destino
- **THEN** o app diz quanto falta e nada é gravado

#### Scenario: Arquivo grande em FAT32
- **WHEN** um arquivo de mais de 4 GB iria para um cartão FAT32
- **THEN** o app diz que o formato do cartão não aceita o arquivo, e nada é gravado

### Requirement: Operação interrompida não perde dados
Uma operação cancelada, com o cartão retirado ou cortada pela falta de energia MUST deixar inteiros a origem ou a cópia conferida. Uma cópia incompleta MUST NOT aparecer na lista, e o espaço dela MUST ser devolvido.

#### Scenario: Corte de energia ao mover
- **WHEN** a energia cai durante a cópia de um jogo que está sendo movido
- **THEN** no boot seguinte o jogo está inteiro na origem e nenhum resto ocupa o destino

#### Scenario: Cancelar
- **WHEN** o usuário aperta B durante uma cópia e confirma
- **THEN** a cópia para, a parte gravada é apagada e a origem não muda

### Requirement: Progresso visível e console acordado
Durante uma operação, o app MUST mostrar o progresso, e o console MUST NOT suspender.

#### Scenario: Botão de energia durante a cópia
- **WHEN** o usuário toca o botão de energia durante uma cópia
- **THEN** o console não suspende e a cópia continua
