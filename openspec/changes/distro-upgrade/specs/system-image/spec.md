# Spec Delta

## ADDED Requirements

### Requirement: Versão da base Alpine
A base Alpine dos três sistemas MUST ser uma versão estável (nunca o `edge`). A troca de versão MUST vir numa change própria, com build de experimento fora do `latest`, A/B medido nos dois consoles e volta pelo `lume push` até a decisão.

#### Scenario: Base estável fixada
- **WHEN** o build monta a imagem
- **THEN** os pacotes vêm do ramo estável fixado no build (`v3.25` depois desta change), e um pacote do `edge` ou de outro ramo faz o build falhar

#### Scenario: Troca de versão com volta
- **WHEN** a imagem sobre a versão nova do Alpine é enviada como build de experimento
- **THEN** o `latest` continua apontando para a imagem da versão anterior, e um `lume push` comum devolve essa imagem ao console

#### Scenario: Decisão registrada
- **WHEN** o A/B da versão nova termina
- **THEN** cada console tem no `docs/tuning/<console>.md` a tabela da base de antes contra a nova, e a base que fica é a nova no empate ou no ganho, a de antes na perda
