# Spec Delta

## MODIFIED Requirements

### Requirement: Saves e estados fora da configuração do frontend
Saves internos dos jogos MUST ficar em `saves/` e save states em `states/` do cartão em que o jogo está (a partição `ROMS` do cartão 1, ou o cartão 2), em pastas por sistema. Isso garante que trocar ou restaurar o frontend não apague jogo salvo.

#### Scenario: Restaurar fábrica preserva saves
- **WHEN** o usuário apaga `system/` para restaurar a fábrica
- **THEN** os arquivos de `saves/` e `states/` continuam lá e são carregados ao abrir os jogos

#### Scenario: Jogo do cartão 2
- **WHEN** o usuário grava um jogo que está no cartão 2
- **THEN** o save fica em `saves/` do cartão 2

## ADDED Requirements

### Requirement: Versão anterior da lista de jogos
Antes de trocar um `gamelist.xml` válido, a atualização MUST guardar o atual como versão anterior. Um `gamelist.xml` ilegível MUST ser posto de lado, sem ser apagado, e a versão anterior MUST voltar no lugar dele, com um evento no `events.log`. Vale para os dois cartões.

#### Scenario: Lista corrompida
- **WHEN** um `gamelist.xml` tem lixo no lugar do XML e existe a versão anterior
- **THEN** os jogos aparecem com os nomes, as capas e os favoritos da versão anterior, e o arquivo ruim fica guardado

#### Scenario: Sem versão anterior
- **WHEN** um `gamelist.xml` está corrompido e não há versão anterior
- **THEN** os jogos aparecem pelo nome do arquivo e o arquivo ruim não é apagado
