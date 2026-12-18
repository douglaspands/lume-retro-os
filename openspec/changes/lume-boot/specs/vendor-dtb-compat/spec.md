# Spec Delta

## ADDED Requirements

### Requirement: Convertido entra como update da imagem
O DTB convertido por `lume dtb-import` MUST ser gravado na pasta única `dtbs/` do build, no formato final que o primeiro estágio lê, e MUST chegar ao console como parte de um build novo, pelo `lume push` ou pelo `lume flash --update`. O boot MUST NOT converter um DTB de fábrica ou do (d)ArkOS dentro do console.

#### Scenario: DTB de fábrica de um clone
- **WHEN** o usuário roda `lume dtb-import` com o DTB de fábrica de um clone, gera um build e o envia ao console
- **THEN** o DTB convertido está em `BOOT/dtbs/` do console e passa a ser candidato no boot seguinte

#### Scenario: DTB de fábrica copiado direto para a BOOT
- **WHEN** o usuário copia pelo PC um DTB do kernel da Rockchip, sem conversão, para `BOOT/dtbs/`
- **THEN** o boot o ignora como candidato e registra no log que ele não está no formato do Lume

## MODIFIED Requirements

### Requirement: Carga sob demanda no boot
Os DTBs convertidos MUST ir para a pasta única `BOOT/dtbs/<lume,id>.dtb` (ou numa subpasta dela) e MUST NOT ser analisados num boot normal que já os tenha no índice. O primeiro estágio MUST carregar um deles só quando o `force`, a lista, a escolha salva, o aprendido, a assinatura ou o estado o nomeiam, e a lista MUST mostrar todos pelo nome, com rolagem.

#### Scenario: Boot normal
- **WHEN** o R36S liga sem `force`, sem a tecla da lista e sem escolha salva de um convertido
- **THEN** nenhum DTB convertido é carregado, e o log não cita nenhum

#### Scenario: Escolha na lista
- **WHEN** o usuário abre a lista, rola até um DTB convertido e confirma
- **THEN** ele é carregado, sobe como `manual` e passa pela confirmação na tela

#### Scenario: Força pelo PC
- **WHEN** `BOOT/dtbs/force` tem o nome de um DTB convertido
- **THEN** ele é carregado de `dtbs/` e escolhido com o motivo `forced`

### Requirement: Registro da escolha de um convertido
O log de boot MUST registrar, em inglês, quando um DTB convertido é carregado da pasta `dtbs/` e por qual nome, e quantos convertidos a lista mostrou.

#### Scenario: Log de um boot com o force num convertido
- **WHEN** o `force` nomeia um DTB convertido
- **THEN** o log tem `vendor device tree <id> loaded on demand` e a linha do candidato com o caminho `dtbs/<id>.dtb`
