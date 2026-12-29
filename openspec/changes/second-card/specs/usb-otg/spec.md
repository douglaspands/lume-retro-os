# Spec Delta

## MODIFIED Requirements

### Requirement: Arquivos da ROMS pelo cabo
No papel device, o console MUST expor ao PC, por MTP, o conteúdo da `ROMS` (jogos, BIOS,
saves, `logs/` e `system/`) e, quando houver, o do cartão 2, como um segundo armazenamento, para leitura e escrita, sem senha e sem parar o frontend. A
`BOOT` MUST NOT ser exposta por essa função.

#### Scenario: Copiar um jogo com o RetroArch aberto
- **WHEN** o usuário copia um arquivo do PC para a pasta de um sistema em `ROMS/roms/` com o RetroArch no menu
- **THEN** o arquivo aparece no cartão com o mesmo conteúdo e o RetroArch continua rodando

#### Scenario: Ler os logs pelo PC
- **WHEN** o usuário abre o console no gerenciador de arquivos do PC
- **THEN** a pasta `logs/` da `ROMS` aparece com os logs do boot atual já gravados

#### Scenario: A BOOT não aparece
- **WHEN** o usuário lista o que o console expõe por MTP
- **THEN** só o conteúdo da `ROMS` e o do cartão 2 aparecem, sem a `BOOT` nem o `SYSTEM`

#### Scenario: Cartão 2 no PC
- **WHEN** o cabo é ligado com o cartão 2 em uso
- **THEN** o PC mostra os dois cartões, e um jogo copiado para o cartão 2 entra na lista depois de atualizada
