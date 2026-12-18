# Spec Delta

## ADDED Requirements

### Requirement: Escolha do DTB no primeiro estágio do R36S
No R36S com o `lume-boot`, a escolha do DTB (regras, escolha forçada, lista, escolha salva, aprendido, confirmação e volta ao último que funcionou) MUST acontecer no primeiro estágio, antes do kernel, com a mesma precedência desta spec. O initramfs MUST NOT escolher nem trocar o DTB nesse console.

#### Scenario: Escolha antes do kernel
- **WHEN** o R36S com o `lume-boot` é ligado
- **THEN** o primeiro estágio decide o DTB e o log do kernel já mostra esse DTB, sem `lume-bootsel` e sem troca de kernel

### Requirement: Índice de DTBs
O primeiro estágio MUST manter um índice dos DTBs da pasta (nome, tamanho, SoC, prioridade e regras) e MUST ler e analisar apenas o DTB que ainda não está no índice, uma vez. Um boot sem DTB novo MUST NOT abrir os DTBs que não são candidatos à escolha. O índice MUST poder ser apagado pelo PC e reconstruído no boot seguinte.

#### Scenario: Boot sem DTB novo
- **WHEN** a pasta de DTBs é igual à do boot anterior
- **THEN** nenhum DTB é analisado de novo, e o log registra que o índice foi usado

#### Scenario: DTB novo copiado pelo PC
- **WHEN** um DTB novo é copiado para `BOOT/dtbs/` e o console é ligado
- **THEN** só ele é lido e analisado, entra no índice e passa a ser candidato naquele boot

#### Scenario: Índice apagado
- **WHEN** o usuário apaga o índice pelo PC
- **THEN** o boot seguinte o reconstrói lendo a pasta e registra quantos DTBs foram analisados

### Requirement: Reconhecimento de um DTB sem regra
Um DTB nativo sem regras de reconhecimento MUST ser avaliado pelo que ele declara (o `compatible` do painel, os endereços de I2C dos dispositivos, as faixas dos botões de ADC), conferido com o hardware, com uma tabela de assinaturas em arquivo de dados na `BOOT` e com o aprendido do aparelho. Sem nenhuma correspondência, MUST valer o DTB padrão.

#### Scenario: DTB que declara o painel do aparelho
- **WHEN** um DTB sem regras declara o painel cujo ID bate com o do aparelho e os outros candidatos não batem
- **THEN** esse DTB é escolhido e o log registra que veio da assinatura

#### Scenario: Nenhuma correspondência
- **WHEN** nenhum candidato bate com o hardware lido
- **THEN** o boot usa o DTB padrão do SoC

### Requirement: Aprendizado por aparelho no índice
Depois de um DTB ser confirmado num aparelho, o primeiro estágio MUST guardar a associação entre o ID do painel (ou outra assinatura lida) e esse DTB, de modo que o mesmo hardware escolha o mesmo DTB nos boots seguintes sem pedir a confirmação outra vez.

#### Scenario: Segundo boot do mesmo clone
- **WHEN** um clone confirmou um DTB e é ligado de novo
- **THEN** o primeiro estágio escolhe o mesmo DTB pela assinatura aprendida, sem a pergunta na tela

## MODIFIED Requirements

### Requirement: Pasta de DTBs por SoC
A `BOOT` MUST ter uma pasta única de DTBs, `dtbs/`, com os DTBs de todos os consoles, soltos ou em subpastas de qualquer nível. Cada DTB nativo MUST declarar, num nó do Lume, o seu nome, a sua prioridade e as regras de reconhecimento (ou ser reconhecido pelo que declara, ver "Reconhecimento de um DTB sem regra"), e exatamente um DTB por SoC MUST ser o padrão. Um DTB do kernel da Rockchip (do (d)ArkOS, do arkos4clone ou o de fábrica) entra pela conversão (ver `vendor-dtb-compat`). Um DTB cujo `compatible` de SoC difere do console em execução MUST NOT ser candidato.

#### Scenario: DTB novo na pasta
- **WHEN** um DTB nativo é copiado pelo PC para `BOOT/dtbs/`, em qualquer subpasta
- **THEN** o próximo boot de um console do mesmo SoC o lista entre os candidatos, sem recompilar a imagem

#### Scenario: DTB de outro SoC
- **WHEN** a pasta `dtbs/` contém um DTB cujo `compatible` é de outro SoC do que o do console em execução
- **THEN** o boot não o oferece nem o escolhe e registra no log que ele foi ignorado

#### Scenario: Pasta com DTBs dos dois consoles
- **WHEN** o mesmo cartão com DTBs do A33 e do RK3326 na mesma pasta é ligado no GA36 e no R36S
- **THEN** cada console considera só os DTBs do seu SoC

### Requirement: No máximo uma troca e uma volta por boot
No GA36, que continua na cadeia de fábrica, o boot MUST trocar o DTB gravando a imagem de boot e reiniciando uma única vez, e o kernel reiniciado MUST seguir sem escolher outra vez; a única troca adicional no mesmo boot é a volta ao DTB anterior quando o novo não é confirmado na tela, e o kernel dessa volta MUST seguir sem perguntar nem trocar. No R36S com o `lume-boot` não MUST haver troca: o DTB é escolhido antes do kernel, e a volta ao DTB anterior, quando o novo não é confirmado, MUST ser feita pelo primeiro estágio no boot seguinte.

#### Scenario: Troca sem laço
- **WHEN** o DTB escolhido no GA36 difere do que o bootloader carregou
- **THEN** o console reinicia uma vez com o DTB escolhido, o segundo início registra que o DTB veio da troca e o boot segue até o frontend sem nova troca

#### Scenario: Volta sem laço
- **WHEN** o DTB novo não é confirmado no GA36 e o console volta ao anterior
- **THEN** o início seguinte registra que veio da volta (`reverted`) e segue até o frontend sem perguntar nem trocar

#### Scenario: R36S sem troca
- **WHEN** o R36S com o `lume-boot` é ligado com um DTB diferente do padrão
- **THEN** o log mostra um só início de kernel, sem `kexec`

#### Scenario: Volta no R36S
- **WHEN** o DTB novo do R36S com o `lume-boot` não é confirmado na tela e o console é reiniciado
- **THEN** o primeiro estágio do boot seguinte usa o último DTB confirmado e registra o DTB descartado e o motivo
