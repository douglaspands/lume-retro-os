# Spec Delta

## ADDED Requirements

### Requirement: Formatar o cartão 2 para jogos
Com qualquer cartão SD no slot 2, o painel Cartão MUST oferecer "Formatar cartão 2", que apaga tudo nele e o deixa em exFAT, com o espaço todo para jogos, sem o sistema, e já em uso. O cartão do sistema MUST NOT ser alterado.

#### Scenario: Cartão novo ou ilegível
- **WHEN** o usuário põe um cartão que o console não lê e confirma "Formatar cartão 2"
- **THEN** o cartão fica vazio e em uso, com o espaço livre no painel, e o app pode copiar jogos para ele

#### Scenario: Falha ao formatar
- **WHEN** a gravação falha ou a energia cai no meio
- **THEN** o painel diz que falhou, ou mostra o cartão como não lido no boot seguinte, e a opção continua disponível

### Requirement: Confirmação antes de formatar o cartão 2
"Formatar cartão 2" MUST avisar que tudo no cartão será apagado, com o tamanho dele, e começar com o foco em Cancelar. Com um jogo ou uma cópia usando o cartão 2, MUST recusar sem gravar nada.

#### Scenario: Engano
- **WHEN** a pergunta aparece e o usuário aperta A sem mover o foco
- **THEN** o cartão 2 não muda

#### Scenario: Cópia em andamento
- **WHEN** o app está copiando para o cartão 2 e a formatação é pedida
- **THEN** ela é recusada com o motivo, e a cópia continua

### Requirement: Instalar o Lume num cartão 2 em uso
"Instalar no cartão 2" MUST funcionar com o cartão 2 já reconhecido: depois da confirmação de que tudo nele será apagado, o sistema o libera, formata e instala. Com um jogo ou uma cópia usando o cartão 2, MUST recusar sem gravar nada. O kernel que o GA36 carrega do cartão novo MUST ser o mesmo da pasta dele na `BOOT` desse cartão; se ele não puder ser montado, a instalação MUST recusar sem gravar nada.

#### Scenario: Cartão 2 com jogos na lista
- **WHEN** o usuário confirma "Formatar e instalar" com os jogos do cartão 2 na lista
- **THEN** o Lume é instalado no cartão, e ele volta como um cartão 2 vazio

#### Scenario: Sistema atualizado pelo R36S
- **WHEN** o cartão em uso tem na área de boot um kernel do GA36 mais antigo que o da `BOOT`, e o usuário instala num cartão 2
- **THEN** o cartão novo sai com o kernel da `BOOT`

#### Scenario: Falta o kernel do GA36
- **WHEN** a `BOOT` em uso não tem o kernel ou o device tree do GA36
- **THEN** a instalação é recusada, com o motivo na tela, e o cartão 2 não muda

#### Scenario: Cancelar
- **WHEN** o usuário cancela a pergunta
- **THEN** o cartão 2 não muda e os jogos dele continuam na lista

### Requirement: Cartão 2 no painel Cartão
O painel Cartão MUST mostrar o espaço livre do cartão 2 quando ele está em uso, ou o motivo quando ele não pôde ser usado.

#### Scenario: Dois cartões
- **WHEN** o usuário abre o painel Cartão com os dois cartões em uso
- **THEN** vê o espaço livre de cada um
