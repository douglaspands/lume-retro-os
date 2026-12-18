# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Bootloader de fábrica do R36S`
- TO: `### Requirement: Bootloader do R36S`

## MODIFIED Requirements

### Requirement: Bootloader do R36S
O R36S MUST iniciar pelo primeiro estágio do Lume (`lume-boot`, ver a spec `lume-boot`), que lê a `BOOT` e carrega o kernel e o DTB escolhido. Enquanto um cartão ainda tiver a cadeia de boot do próprio aparelho (`idbloader`, `uboot.img` e `trust.img` do cartão original), o R36S MUST iniciar por ela como antes, lendo o `boot.ini`, e os DTBs do RG351 de fábrica na raiz da `BOOT` MUST servir só ao U-Boot de fábrica. Nenhum kernel ou initramfs do cartão de fábrica MUST ser usado; o kernel sobe com o DTB do Lume.

#### Scenario: Kernel do Lume no R36S
- **WHEN** o R36S é ligado com um cartão da imagem `console`
- **THEN** o kernel que sobe é o do build (a versão aparece no log de boot com o sufixo do projeto) e o DTB é o escolhido da pasta `dtbs/` (o `rk3326-r36s-v5` compilado pelo build quando nenhuma regra bate)

#### Scenario: Cartão com a cadeia de fábrica
- **WHEN** o R36S é ligado com um cartão que ainda não recebeu o `lume-boot`
- **THEN** ele inicia pela cadeia de fábrica e pelo `boot.ini`, e o DTB é o do Lume

### Requirement: Serial de debug
O console MUST mandar as mensagens do bootloader e do kernel para sua serial de debug, numa única velocidade do início ao fim: 115200 baud no GA36 e 1500000 baud no R36S, a velocidade do bootloader de fábrica do R36S, que o `lume-boot` mantém. O projeto MUST documentar a ligação do adaptador USB-serial de 3,3 V de cada console.

#### Scenario: Console serial
- **WHEN** um adaptador serial na velocidade do console é ligado à serial de debug e o console é ligado
- **THEN** as mensagens do bootloader e do kernel aparecem no adaptador sem trocar de velocidade

#### Scenario: Documentação da ligação
- **WHEN** o usuário consulta `docs/BRINGUP-R36S.md`
- **THEN** ele encontra os pinos da serial, a tensão (3,3 V) e a velocidade de 1500000 baud
