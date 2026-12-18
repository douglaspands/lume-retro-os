# Spec Delta

## ADDED Requirements

### Requirement: Initramfs não escolhe o DTB no R36S com o lume-boot
Quando o primeiro estágio já escolheu o DTB, o initramfs MUST aceitar o DTB em uso sem escolher nem trocar de kernel. Ele MUST continuar responsável só pelo que depende do Linux: o pedido de confirmação na tela do DTB novo, a gravação do resultado e o relatório de hardware com o DTB em uso.

#### Scenario: DTB escolhido pelo bootloader
- **WHEN** o initramfs inicia num R36S com o `lume-boot`
- **THEN** ele registra que o DTB veio do primeiro estágio, não executa o `lume-bootsel` e não chama o `kexec`

#### Scenario: DTB novo ainda sem confirmação
- **WHEN** o DTB em uso foi escolhido e ainda não está confirmado no aparelho
- **THEN** o initramfs mostra o pedido de confirmação de 15 s e grava o resultado para o primeiro estágio ler no boot seguinte

### Requirement: Registro do primeiro estágio no log de boot
O log de boot de cada console MUST incluir as linhas que o primeiro estágio registrou (versão, leituras, DTB escolhido e motivo, tempo até a entrega do kernel), antes das mensagens do kernel, quando o console usa o `lume-boot`.

#### Scenario: Log de um boot com o lume-boot
- **WHEN** o log de boot do R36S é lido depois de um boot com o `lume-boot`
- **THEN** as linhas do primeiro estágio aparecem antes das do kernel, em inglês, com o nome do console

### Requirement: Tempo de boot não piora com a escolha do DTB
O boot do R36S com o `lume-boot` MUST NOT gastar mais tempo até o frontend, com um DTB diferente do padrão, do que gasta com o DTB padrão além da leitura do hardware e do índice, e MUST registrar o tempo do primeiro estágio no log.

#### Scenario: Clone com DTB convertido
- **WHEN** o R36S inicia com um DTB diferente do padrão
- **THEN** o `boot OK completed: frontend in Ns from kernel` não tem o custo de um segundo kernel
