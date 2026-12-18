# Spec Delta

## MODIFIED Requirements

### Requirement: Conteúdo da partição BOOT
A partição `BOOT` MUST conter o `VERSION` do build e um `SYSTEM` por sistema da imagem. Na VM, MUST conter também o kernel, o initramfs e a configuração de boot no formato extlinux (`extlinux/extlinux.conf`). Na imagem `console`, MUST conter só o que os consoles leem: uma pasta por console, `ga36/` com o `SYSTEM` e o kernel como arquivo, e `r36s/` com o `SYSTEM` e o kernel; uma pasta única de DTBs, `dtbs/` (ver `dtb-selection`), onde o arquivo opcional `dtbs/force` é lido se existir; a configuração de boot do `lume-boot` (ver `lume-boot`); e, na raiz, o `logo.bmp` dos dois consoles. Os arquivos que só a cadeia de fábrica do R36S exige (`boot.ini` e os DTBs `rg351mp-kernel.dtb` e `rg351p-kernel.dtb`) MUST ficar na raiz só enquanto a imagem ainda gravar essa cadeia, e MUST NOT existir quando a imagem grava o `lume-boot`. As imagens de boot dos dois painéis do GA36 (gravadas no setor 172032 com `dd`) MUST NOT ficar na `BOOT`: elas MUST ser arquivadas com o build, ao lado da imagem do cartão, com o SHA256 no `SHA256SUMS`. Os logs não ficam na `BOOT` (ver `boot-runtime`).

#### Scenario: Arquivos presentes na BOOT
- **WHEN** a partição `BOOT` de uma imagem gerada é listada
- **THEN** existe `VERSION`, sem pasta `logs/`; na `vm` também `SYSTEM`, o kernel, o `initramfs` e `extlinux/extlinux.conf`; na `console` também `logo.bmp`, a configuração de boot do `lume-boot`, `ga36/SYSTEM`, o kernel do GA36, `r36s/SYSTEM`, o kernel do R36S e `dtbs/` com os DTBs dos dois painéis do GA36 e o do R36S V5, sem `dtbs/force`, sem `dtbs/a33/`, `dtbs/rk3326/` e `vendor/`, e sem `ga36/android-boot/`

#### Scenario: Imagem com o lume-boot
- **WHEN** a imagem `console` é gerada com o `lume-boot` do R36S
- **THEN** a raiz da `BOOT` não tem `boot.ini`, `rg351mp-kernel.dtb` nem `rg351p-kernel.dtb`

#### Scenario: Imagens de boot dos painéis arquivadas
- **WHEN** a imagem `console` é gerada
- **THEN** a pasta do build em `out/images/console/<build>/` tem `ga36-android-boot-panel1.img` e `ga36-android-boot-panel2.img`, com o SHA256 de cada uma no `SHA256SUMS`

### Requirement: Bootloader na área reservada
Na imagem `console`, o build MUST montar a área de 128 MiB antes da `BOOT` a partir das áreas de fábrica do GA36 (`LUME_GA36_FACTORY`) e, no R36S, do `lume-boot` (idbloader, U-Boot e BL31 do Lume, conferidos por SHA256) ou, enquanto ele não existir, da cadeia de fábrica do R36S (`LUME_R36S_FACTORY`), lidas de cópias dos cartões originais e conferidas por SHA256, fora do git. No setor 172032 MUST ir a imagem de boot Android do painel 1 do GA36. Na área do GA36, o build MUST NOT alterar a FAT interna nem o env do U-Boot de fábrica. Na VM, MUST gravar um bootloader que leia o `extlinux.conf`. O U-Boot mainline do GA36 fica para depois (P-19).

#### Scenario: Bootloader do GA36
- **WHEN** a imagem `console` é gerada
- **THEN** a área de 8 KiB até a `BOOT` é igual à área de fábrica do GA36, exceto o boot0 encolhido (setores 16 a 63), a cadeia do R36S nos setores que ela ocupa e a imagem de boot no setor 172032; e a tabela MBR do setor 0 é a nossa

#### Scenario: Primeiro estágio do R36S
- **WHEN** a imagem `console` é gerada com o `lume-boot`
- **THEN** os setores da cadeia do R36S têm o `idbloader` no setor 64 e o U-Boot do Lume nos setores que o BROM e o `idbloader` leem, e o build confere que nenhum deles sobrescreve dados do GA36

#### Scenario: Bootloader da VM
- **WHEN** a imagem `vm` sobe no QEMU com firmware BIOS
- **THEN** o bootloader lê `extlinux/extlinux.conf` da `BOOT` e carrega o kernel e o initramfs indicados nele

### Requirement: Logo de boot único
Os dois consoles MUST mostrar no boot o mesmo logo, o `BOOT/logo.bmp`, que é o logo de fábrica do R36S, conferido por SHA256. No R36S com o `lume-boot`, o primeiro estágio MUST desenhar o `BOOT/logo.bmp`, então trocar o arquivo pelo PC troca o logo. No GA36, o `bootlogo.bmp` da FAT interna da área de fábrica MUST ser o mesmo arquivo (o firmware de fábrica dos dois traz a mesma imagem), e o build MUST conferir isso; o U-Boot de fábrica do GA36 não desenha um BMP da `BOOT`, então trocar o `BOOT/logo.bmp` pelo PC troca só o logo do R36S.

#### Scenario: Mesmo logo nos dois
- **WHEN** um cartão recém-gravado com a imagem `console` é ligado no GA36 e no R36S
- **THEN** os dois mostram o logo de fábrica do R36S, e o `bootlogo.bmp` da FAT interna do GA36 é idêntico ao `BOOT/logo.bmp`

#### Scenario: Logo trocado pelo PC
- **WHEN** o usuário troca o `BOOT/logo.bmp` por outro BMP de 640x480 e 24 bits e liga os dois consoles
- **THEN** o R36S mostra o logo novo e o GA36 continua com o logo da FAT interna
