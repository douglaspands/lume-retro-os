# Spec Delta

## Purpose

Define o primeiro estágio de boot próprio do Lume: o que ele carrega, de onde lê, como escolhe o kernel e o DTB sem reiniciar o kernel, como se atualiza e como protege o cartão, para que os consoles tenham um layout de boot comum e um aparelho novo entre como dados.

## ADDED Requirements

### Requirement: Primeiro estágio próprio no R36S
O R36S MUST iniciar por um primeiro estágio do Lume (`lume-boot`), no lugar do `uboot.img` e do `trust.img` de fábrica, que lê a `BOOT`, carrega o kernel, o DTB escolhido e o initramfs e entrega o controle ao kernel. O DDR e o BL31 MAY vir de blobs conferidos por SHA256.

#### Scenario: Boot pelo primeiro estágio do Lume
- **WHEN** o R36S é ligado com um cartão da imagem `console` que tem o `lume-boot` gravado
- **THEN** o log de boot registra que o primeiro estágio foi o `lume-boot`, com a versão dele, e o kernel sobe com o DTB que ele carregou

#### Scenario: Cartão sem o primeiro estágio novo
- **WHEN** o R36S é ligado com um cartão que ainda tem a cadeia de fábrica
- **THEN** o console inicia como antes desta change, pela cadeia de fábrica e pelo `boot.ini`

### Requirement: Um só kernel por boot
No R36S, o primeiro estágio MUST carregar o DTB já escolhido e iniciar o kernel uma única vez. O boot MUST NOT carregar um kernel para escolher o DTB e reiniciar outro, nem usar `kexec` para trocar de DTB.

#### Scenario: Clone com DTB diferente do padrão
- **WHEN** o R36S é ligado e a escolha automática resulta num DTB diferente do padrão
- **THEN** o kernel sobe uma só vez, com esse DTB, e o log de boot mostra um único início de kernel

#### Scenario: DTB padrão
- **WHEN** nenhuma regra bate e não há escolha gravada
- **THEN** o kernel sobe uma só vez com o DTB padrão, e o boot é igual ao de um console original

### Requirement: Configuração de boot em arquivo de dados
O kernel, o initramfs, a linha de comando e as opções de cada console MUST vir de um arquivo de configuração de boot na `BOOT`, em formato de dados, lido pelo primeiro estágio, sem lógica específica de um console escrita no arquivo. Um console novo MUST entrar acrescentando dados, sem mudar a estrutura do arquivo.

#### Scenario: Troca de uma opção pelo PC
- **WHEN** o usuário edita uma opção da linha de comando do kernel no arquivo de configuração e liga o console
- **THEN** o kernel recebe a linha nova, sem recompilar o bootloader

#### Scenario: Arquivo ausente ou inválido
- **WHEN** o arquivo de configuração falta ou não pode ser lido
- **THEN** o primeiro estágio mostra o erro na tela, registra o motivo e abre o menu de boot (ver `boot-menu`)

### Requirement: Layout da BOOT comum aos consoles
A `BOOT` MUST ter, nos dois consoles, a mesma estrutura de pastas para o que o primeiro estágio lê: os DTBs em `dtbs/`, a configuração de boot, o logo e uma pasta por console para o kernel e o sistema. Nada exigido só pela cadeia de fábrica MUST ficar na raiz, nos consoles que usam o `lume-boot`.

#### Scenario: Raiz da BOOT do R36S com o lume-boot
- **WHEN** a `BOOT` de uma imagem `console` com o `lume-boot` é listada
- **THEN** a raiz não tem `boot.ini` nem os DTBs `rg351*-kernel.dtb`, e o que o primeiro estágio lê está nas pastas do layout comum

### Requirement: Logo do BOOT nos dois consoles
O primeiro estágio MUST desenhar o `BOOT/logo.bmp` na tela no início do boot, de modo que trocar o arquivo pelo PC troque o logo do console que usa o `lume-boot`. Sem o arquivo, ou com um BMP inválido, MUST mostrar um logo embutido.

#### Scenario: Logo trocado pelo PC
- **WHEN** o usuário troca o `BOOT/logo.bmp` por outro BMP de 640x480 e 24 bits e liga o R36S
- **THEN** o R36S mostra o logo novo

#### Scenario: Logo inválido
- **WHEN** o `logo.bmp` não é um BMP legível
- **THEN** o primeiro estágio mostra o logo embutido e registra o motivo no log

### Requirement: Log do primeiro estágio no log de boot
O primeiro estágio MUST registrar, em inglês, as leituras de hardware feitas, o DTB escolhido e o motivo, o tempo gasto até entregar o kernel e qualquer erro, e MUST entregar esse registro ao log de boot em `ROMS/logs/` mesmo que o boot pare depois. O nome do console MUST constar.

#### Scenario: Boot que para depois do bootloader
- **WHEN** o kernel não chega ao frontend depois do primeiro estágio
- **THEN** o registro do primeiro estágio está no log de boot na próxima vez que a `ROMS` monta

### Requirement: Serial do primeiro estágio
O primeiro estágio MUST mandar as suas mensagens para a serial de debug do console na mesma velocidade do kernel (1500000 baud no R36S), do início ao fim.

#### Scenario: Adaptador serial ligado
- **WHEN** um adaptador serial é ligado ao R36S e o console é ligado
- **THEN** as mensagens do primeiro estágio e do kernel aparecem sem trocar de velocidade

### Requirement: Escolha sem sondar pinos às cegas
O primeiro estágio MUST usar só leituras de hardware que se sabe seguras (canal de ADC, nível de GPIO, endereço de I2C, ID devolvido pelo painel) e MUST NOT escrever em registradores ou dispositivos para identificar a placa.

#### Scenario: Leitura que não responde
- **WHEN** um endereço de I2C não responde
- **THEN** a leitura conta como ausente e o boot segue, sem escrever no barramento

### Requirement: GA36 na cadeia de fábrica com o layout novo
Enquanto o primeiro estágio próprio do GA36 não existir (P-19), o GA36 MUST continuar iniciando pelo boot0 e pelo U-Boot de fábrica, com a mesma pasta única de DTBs e o mesmo formato de configuração dos outros consoles no que a cadeia de fábrica permite. O build MUST NOT alterar o env nem a FAT interna do U-Boot de fábrica do GA36.

#### Scenario: GA36 depois da change
- **WHEN** o GA36 é ligado com um cartão da imagem `console` nova
- **THEN** ele inicia pelo caminho de fábrica e escolhe o DTB pelo `lume-bootsel`, lendo `BOOT/dtbs/`

### Requirement: Atualização do bootloader à parte
Gravar o primeiro estágio nos setores crus da área de boot MUST ser uma etapa explícita, separada da atualização de slots e de DTBs. Ela MUST guardar uma cópia da cadeia anterior, conferir a gravação por leitura de volta e informar como recuperar o cartão quando o console não iniciar.

#### Scenario: Atualização de DTBs não toca o bootloader
- **WHEN** `lume push` ou `lume flash --update` atualiza slots e DTBs
- **THEN** os setores do primeiro estágio não são gravados

#### Scenario: Gravação explícita do bootloader
- **WHEN** o usuário pede a gravação do primeiro estágio
- **THEN** a cadeia anterior é copiada para um arquivo, a nova é gravada e conferida por leitura de volta, e a ferramenta mostra o comando que regrava a cadeia anterior

### Requirement: Aparelho novo entra como dados
Um console ou revisão de placa novos MUST entrar acrescentando dados (DTBs, regras, assinaturas, uma região na área de boot), com o mínimo de código específico do SoC. A documentação MUST dizer o que um aparelho novo exige.

#### Scenario: Revisão nova de placa do mesmo SoC
- **WHEN** um DTB nativo de uma revisão nova do R36S é copiado para `BOOT/dtbs/`
- **THEN** o primeiro estágio o reconhece e o considera na escolha sem mudar o bootloader (ver `dtb-selection`)
