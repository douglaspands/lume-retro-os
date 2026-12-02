# Spec Delta

## ADDED Requirements

### Requirement: Marca de sistema experimental
Num console onde o catálogo marca um sistema como experimental, o launcher MUST mostrar essa marca
no item do sistema no Dock e no cabeçalho da lista de jogos dele, nos três idiomas, sem impedir a
abertura dos jogos. No console onde o sistema é oficial, a marca MUST NOT aparecer.

#### Scenario: N64 no GA36
- **WHEN** o usuário foca o Nintendo 64 no Dock do GA36 e abre a lista dele
- **THEN** o item e a lista mostram a marca de experimental, e os jogos abrem normalmente

#### Scenario: N64 no R36S
- **WHEN** o usuário foca o Nintendo 64 no Dock do R36S
- **THEN** nenhuma marca de experimental aparece
