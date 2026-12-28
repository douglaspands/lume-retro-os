# Spec Delta

## ADDED Requirements

### Requirement: Runner do emulador standalone do Saturn
Quando o emulador de Saturn de um console for um programa separado, a distro MUST trazer um runner para ele, com o usuário `game`, tela cheia e o controle do console. Fn+Start, save state por slot, menu do Fn, volume e brilho MUST funcionar como nos outros jogos.

#### Scenario: Jogo de Saturn aberto pelo launcher
- **WHEN** o usuário abre um jogo de Saturn num console com o emulador standalone
- **THEN** ele abre em tela cheia com o controle pronto, e ao sair com Fn+Start o launcher reaparece no mesmo jogo

#### Scenario: Save state pelo atalho
- **WHEN** o usuário aperta Fn+R1 e depois Fn+L1 num jogo de Saturn
- **THEN** o estado é gravado no slot escolhido e volta exatamente àquele ponto

### Requirement: Saída do Saturn sem perder o save
Ao encerrar um jogo de Saturn, o emulador MUST gravar a memória de saves antes de fechar, dentro do prazo do runner. O fim forçado MUST NOT corromper um save já gravado.

#### Scenario: Saída logo depois de gravar
- **WHEN** o jogo grava e o usuário aperta Fn+Start em seguida
- **THEN** o save está completo ao abrir o jogo de novo

#### Scenario: Emulador travado
- **WHEN** o emulador não responde ao pedido de saída no prazo
- **THEN** o sistema força o fim, o launcher volta e o último save gravado continua legível
