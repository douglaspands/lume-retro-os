# Spec Delta

## ADDED Requirements

### Requirement: Versão da base Alpine
A base Alpine dos três sistemas MUST ser uma versão estável (nunca o `edge`). A troca de versão MUST vir numa change própria, com a imagem nova provada nos dois consoles antes de a change ser concluída.

#### Scenario: Base estável fixada
- **WHEN** o build monta a imagem
- **THEN** os pacotes vêm do ramo estável fixado no build (`v3.25` depois desta change), e um pacote do `edge` ou de outro ramo faz o build falhar

#### Scenario: Troca provada
- **WHEN** a imagem sobre a versão nova do Alpine está no console
- **THEN** o boot, a tela, o som, os botões, a carga, o USB, o Wi-Fi, o Bluetooth e a suspensão são conferidos nos dois consoles, os sistemas de jogo abrem e rodam, e o resultado de cada console fica anotado na change
