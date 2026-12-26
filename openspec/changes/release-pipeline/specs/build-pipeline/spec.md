# Spec Delta

## Purpose

Verifica cada mudança e compila a imagem dos consoles nas máquinas do GitHub, reaproveitando o que
não mudou, sem expor segredos e sem publicar nada sozinho.

## ADDED Requirements

### Requirement: Verificação a cada mudança
Todo push e todo pull request MUST rodar os testes de unidade do projeto, os testes do código em
Rust e a validação das specs, sem compilar a imagem e sem acesso a segredos.

#### Scenario: Teste quebrado
- **WHEN** um pull request quebra um teste
- **THEN** a verificação falha e mostra o teste que falhou

#### Scenario: Pull request de fora
- **WHEN** o pull request vem de uma cópia do repositório de outra pessoa
- **THEN** a verificação roda sem nenhum segredo e sem poder gravar no repositório

### Requirement: Imagem compilada por tag ou à mão
O pipeline MUST gerar a imagem quando uma tag de versão é enviada ou quando o usuário o dispara, e
MUST terminar na release em rascunho definida em `release-distribution`. Um push comum MUST NOT
gerar a imagem.

#### Scenario: Tag de versão
- **WHEN** o usuário envia a tag de uma versão
- **THEN** o pipeline gera a imagem do commit da tag e a deixa num rascunho de release

#### Scenario: Disparo de teste
- **WHEN** o usuário dispara o pipeline à mão sem uma tag
- **THEN** a imagem sai só como arquivo temporário da execução, sem criar uma release

### Requirement: Só o que mudou é compilado
O pipeline MUST reaproveitar os pacotes já compilados cujas entradas não mudaram e MUST compilar só
os outros. O resultado MUST NOT depender de o reaproveitamento existir.

#### Scenario: Mudança num pacote
- **WHEN** só um pacote do projeto mudou desde a última execução
- **THEN** o pipeline compila esse pacote e os que dependem dele, e o resumo lista os reaproveitados

#### Scenario: Sem pacotes guardados
- **WHEN** não há pacotes guardados para reaproveitar
- **THEN** o pipeline compila tudo ou continua numa nova execução a partir do que já ficou pronto

### Requirement: Pacotes reaproveitados conferidos
Um pacote reaproveitado MUST ter a assinatura do projeto e o SHA256 esperado. O que não confere MUST
ser descartado e compilado de novo.

#### Scenario: Pacote alterado
- **WHEN** um pacote guardado não bate com o SHA256 ou com a assinatura
- **THEN** ele não entra na imagem, o motivo aparece no registro e o pacote é compilado de novo

### Requirement: Progresso preservado no limite de tempo
Os pacotes prontos MUST ficar guardados mesmo quando um job falha ou chega ao limite de tempo, e a
execução seguinte MUST continuar deles.

#### Scenario: Limite de tempo
- **WHEN** um job para no limite de tempo com parte dos pacotes compilada
- **THEN** a execução seguinte não recompila os pacotes que já tinham ficado prontos

### Requirement: Segredos só na etapa que precisa
A chave que assina os pacotes MUST existir só nos jobs confiáveis que assinam e MUST NOT aparecer em
registros, caches, arquivos da execução nem na release. Esses jobs MUST exigir a aprovação do usuário.

#### Scenario: Job que assina
- **WHEN** a execução chega ao job que usa a chave
- **THEN** ele espera a aprovação do usuário, e a chave some da máquina no fim do job

### Requirement: Área de boot conferida
O pipeline MUST obter a área de boot dos fabricantes de uma release anterior do projeto, sem
guardá-la no repositório, e MUST conferi-la com o SHA256 fixado no código.

#### Scenario: Área de boot diferente
- **WHEN** a área de boot obtida não bate com o SHA256 fixado
- **THEN** o pipeline falha antes de montar a imagem

### Requirement: Mesma imagem do PC
A imagem do pipeline e a de um build local do mesmo commit MUST ter os mesmos pacotes, nas mesmas
versões e com o mesmo conteúdo, para cada console.

#### Scenario: Comparar as duas
- **WHEN** a imagem do pipeline é comparada com a do PC do mesmo commit
- **THEN** a única diferença é a identificação do build, ou a comparação lista cada pacote diferente
