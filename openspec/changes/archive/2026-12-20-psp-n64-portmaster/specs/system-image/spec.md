# Spec Delta

## ADDED Requirements

### Requirement: Slot da base glibc fora do sistema
Na `console`, o slot da base glibc de cada console (ver `glibc-ports`) MUST ficar em `<console>/slot/`, listado no `SLOTS`, sem ser montado no boot. Ele MUST ficar fora da soma de 448 MiB dos slots do sistema, com teto próprio de 128 MiB, e MUST contar na regra dos 64 MiB livres da `BOOT`.

#### Scenario: Slot da base no boot
- **WHEN** um console inicia com o slot da base glibc listado no `SLOTS`
- **THEN** a raiz do sistema não muda e nenhuma montagem do slot existe

#### Scenario: Slot da base grande demais
- **WHEN** o build gera um slot da base glibc maior que 128 MiB
- **THEN** o build falha com o tamanho e o teto na mensagem
