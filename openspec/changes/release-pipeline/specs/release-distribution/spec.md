# Spec Delta

## Purpose

Entrega a imagem pronta do Lume Retro OS para download, com o necessário para conferir a origem,
gravar o cartão sem compilar nada e respeitar as licenças do que vai dentro dela.

## ADDED Requirements

### Requirement: Imagem para download na release
Cada release MUST trazer a imagem única dos dois consoles, comprimida e completa, pronta para
gravar num cartão sem outro arquivo. Cada arquivo da release MUST ter menos de 2 GiB.

#### Scenario: Baixar e gravar
- **WHEN** uma pessoa sem o repositório baixa a imagem da release e a grava num cartão
- **THEN** o cartão dá boot no GA36 e no R36S, e a partição dos jogos é criada no primeiro boot

#### Scenario: Arquivo acima do limite
- **WHEN** um arquivo a publicar tem 2 GiB ou mais
- **THEN** a publicação para antes do primeiro envio e diz qual arquivo passou do limite

### Requirement: Conteúdo verificável da release
A release MUST trazer o SHA256 de cada arquivo, a identificação do build e do commit, os
manifestos de pacotes de cada console e as notas da versão.

#### Scenario: Conferir o download
- **WHEN** a pessoa confere a imagem baixada com o arquivo de checksums da release
- **THEN** o SHA256 bate, e o build e o commit da release são os mesmos do `VERSION` gravado no cartão

### Requirement: Só um build conhecido é publicado
A publicação MUST aceitar só um build completo da imagem, sem mudanças fora do commit, com o commit
presente no GitHub e a tag igual à versão do sistema. Qualquer outro caso MUST ser recusado antes
do primeiro envio.

#### Scenario: Build com mudanças locais
- **WHEN** o build foi feito com arquivos alterados e não commitados
- **THEN** a publicação é recusada com o motivo e nada é enviado

#### Scenario: Build pontual ou experimental
- **WHEN** o build escolhido não tem a imagem completa ou é um experimento
- **THEN** a publicação é recusada e diz qual comando gera um build publicável

#### Scenario: Tag diferente da versão
- **WHEN** a tag pedida não corresponde à versão do sistema na imagem
- **THEN** a publicação é recusada e mostra as duas versões

### Requirement: Publicação pública só pelo usuário
O comando e o pipeline MUST criar a release em rascunho e MUST NOT torná-la pública. O rascunho
MUST dizer em qual console a imagem ainda não foi provada.

#### Scenario: Rascunho pronto
- **WHEN** o envio termina
- **THEN** a release existe só como rascunho, visível a quem administra o repositório, com a lista de provas a fazer no GA36 e no R36S

#### Scenario: Versão já publicada
- **WHEN** a versão já tem uma release pública
- **THEN** o envio é recusado, sem trocar nenhum arquivo dela

### Requirement: Envio que pode ser retomado
Um envio interrompido MUST poder ser repetido sem duplicar arquivos. A release MUST só ser dada
como pronta depois de cada arquivo enviado ser conferido no GitHub por tamanho e SHA256.

#### Scenario: Queda da rede no meio
- **WHEN** o envio cai e o comando roda de novo com o mesmo build
- **THEN** os arquivos já conferidos ficam, os que faltam ou estão incompletos são enviados

### Requirement: Licenças e fontes junto da imagem
A release MUST trazer o fonte exato dos pacotes compilados pelo projeto, com os patches, e a lista
de licenças dos componentes. As notas MUST dizer que há núcleos de uso não comercial e que a área
de boot dos fabricantes não está sob a GPL do Lume.

#### Scenario: Fonte de um pacote do projeto
- **WHEN** a pessoa procura o fonte de um pacote compilado pelo projeto e presente na imagem
- **THEN** o encontra nos arquivos da mesma release, na versão usada no build

#### Scenario: Pacote sem licença conhecida
- **WHEN** um pacote da imagem não declara a licença
- **THEN** a publicação é recusada e diz o nome do pacote

### Requirement: Nada privado na release
A publicação MUST recusar um conjunto de arquivos com jogos, saves, chaves privadas, credenciais de
rede ou caminhos da pasta pessoal do usuário.

#### Scenario: Chave ou jogo no conjunto
- **WHEN** a conferência acha uma chave privada ou um arquivo de jogo no que seria enviado
- **THEN** a publicação para antes do primeiro envio e diz o arquivo, sem mostrar o conteúdo dele

### Requirement: Guia de gravação sem o projeto
A documentação MUST explicar como baixar, conferir e gravar a imagem no Linux, no Windows e no
macOS com um programa gráfico, avisando que o cartão é apagado.

#### Scenario: Gravação fora do Linux
- **WHEN** a pessoa segue o guia no Windows ou no macOS
- **THEN** grava o cartão sem instalar o projeto nem descomprimir a imagem à mão
