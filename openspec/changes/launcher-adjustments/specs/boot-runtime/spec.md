# Spec Delta

## MODIFIED Requirements

### Requirement: Nunca formatar dados existentes
O boot MUST NOT formatar ou recriar uma partição 2 que já exista, mesmo com sistema de arquivos desconhecido ou com erros, e MUST NOT mudar o tamanho dela, salvo para aumentá-la a pedido do usuário (requisito "Expansão da partição de jogos a pedido").

#### Scenario: Partição 2 com outro sistema de arquivos
- **WHEN** a partição 2 existe mas não é exFAT
- **THEN** o boot não a modifica, mostra o erro na tela e no log e segue sem a partição de jogos

## ADDED Requirements

### Requirement: Expansão da partição de jogos a pedido
Com um pedido do usuário no cartão, o boot MUST aumentar a partição 2 e o exFAT dela no lugar, sem mover nem apagar dados, até o fim do cartão ou até onde as tabelas do exFAT permitem. O volume MUST ser verificado antes e depois. Se uma etapa falhar, os setores mudados e a tabela de partições MUST voltar como estavam. Sem pedido, o custo no boot MUST ser só o teste de um arquivo.

#### Scenario: Cartão com espaço depois da partição
- **WHEN** o usuário confirma "Expandir até o fim do cartão" e o console reinicia
- **THEN** a partição de jogos cresce, os jogos e saves continuam iguais, e o painel mostra quanto foi ganho

#### Scenario: Falha no meio
- **WHEN** uma etapa da expansão falha
- **THEN** a partição e o volume voltam byte a byte, a `ROMS` é montada e o painel diz que nada mudou

#### Scenario: Corte de energia
- **WHEN** a energia cai no meio da expansão
- **THEN** o boot seguinte verifica o volume e termina o pedido, sem perda de dados
