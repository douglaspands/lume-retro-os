# Spec Delta

## ADDED Requirements

### Requirement: Trecho de port nativo
O conjunto de teste MUST aceitar um port nativo, que não é do RetroArch, como jogo de uma classe.
O trecho é escolhido por uma chave da execução que o próprio port lê. Essa chave MUST existir só
enquanto o trecho roda e MUST sumir ao fim, inclusive numa falha e no reboot, de modo que o port
aberto pelo usuário fora do bench não muda.

#### Scenario: Port no modo de medição
- **WHEN** o bench mede o trecho de ports 3D
- **THEN** a chave do trecho existe enquanto o port roda, o registro traz o tempo de quadro pela troca de quadros da tela e a energia, e a chave já não existe depois do fecho

#### Scenario: Port aberto pelo usuário
- **WHEN** o usuário abre o mesmo port pelo launcher fora de uma medição
- **THEN** o port roda no modo normal, sem a chave

### Requirement: Medição longa sem supervisão
Uma linha de base MUST rodar com um único comando, sem ninguém no console. Quando a bateria
chega ao piso ou o console deixa de descarregar, a medição MUST parar limpa, com o jogo fechado e
os registros gravados. O mesmo comando, rodado de novo, MUST continuar dos registros já gravados,
sem repetir nenhum.

#### Scenario: Bateria no piso
- **WHEN** a bateria chega a 40% no meio da noite
- **THEN** nenhuma execução nova começa, o jogo aberto é fechado, o comando sai dizendo quantos registros faltam, e o console fica no launcher

#### Scenario: Retomada
- **WHEN** o comando roda de novo com a bateria entre 40% e o teto
- **THEN** ele começa pelo primeiro registro que falta, e o relatório final tem cada trecho com as suas três execuções

### Requirement: Linha de base do R36S
O R36S MUST ter uma linha de base do Lume com todas as classes do conjunto, ports 3D incluída,
numa imagem identificada. O relatório MUST trazer, por classe, o tempo de quadro, o ruído, o
gargalo publicado e a energia, sem nomes de jogos.

#### Scenario: Relatório do R36S
- **WHEN** a linha de base do R36S termina
- **THEN** `docs/benchmark/r36s.md` traz cada classe com o tempo de quadro médio e o p99, o ruído, o gargalo (`gpu`, `cpu` ou `sync`), a potência média e a versão da imagem, e nenhum nome de jogo nem caminho de ROM
