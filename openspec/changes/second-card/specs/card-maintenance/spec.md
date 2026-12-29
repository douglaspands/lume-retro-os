# Spec Delta

## ADDED Requirements

### Requirement: Instalar o Lume num cartão 2 em uso
"Instalar no cartão 2" MUST funcionar com o cartão 2 já reconhecido: depois da confirmação de que tudo nele será apagado, o sistema o libera, formata e instala. Com um jogo ou uma cópia usando o cartão 2, MUST recusar sem gravar nada.

#### Scenario: Cartão 2 com jogos na lista
- **WHEN** o usuário confirma "Formatar e instalar" com os jogos do cartão 2 na lista
- **THEN** o Lume é instalado no cartão, e ele volta como um cartão 2 vazio

#### Scenario: Cancelar
- **WHEN** o usuário cancela a pergunta
- **THEN** o cartão 2 não muda e os jogos dele continuam na lista

### Requirement: Cartão 2 no painel Cartão
O painel Cartão MUST mostrar o espaço livre do cartão 2 quando ele está em uso, ou o motivo quando ele não pôde ser usado.

#### Scenario: Dois cartões
- **WHEN** o usuário abre o painel Cartão com os dois cartões em uso
- **THEN** vê o espaço livre de cada um
