# Spec Delta

## ADDED Requirements

### Requirement: Cartão 2 protegido na suspensão
Antes de suspender, o sistema MUST gravar o pendente do cartão 2 e deixá-lo só leitura. Ao acordar, MUST conferir se ele é o mesmo e não foi usado em outro aparelho, antes de qualquer gravação nele.

#### Scenario: Mesmo cartão
- **WHEN** o console acorda com o mesmo cartão 2, que não foi usado em outro lugar
- **THEN** o jogo ou o launcher continua de onde parou

### Requirement: Cartão 2 trocado durante a suspensão
Se o cartão 2 mudou ou saiu durante a suspensão, o sistema MUST NOT gravar nele o que estava na memória, MUST encerrar um jogo dele que estivesse aberto e MUST ler o cartão de novo. O console MUST NOT reiniciar por causa do cartão 2.

#### Scenario: Usado no outro console
- **WHEN** o cartão 2 sai de um console suspenso, recebe um save no outro console e volta
- **THEN** ao acordar o console lê o cartão de novo, o save feito no outro aparece e nada nele é corrompido

#### Scenario: Cartão retirado
- **WHEN** o console acorda sem o cartão 2
- **THEN** os jogos dele saem da lista, e o launcher avisa

#### Scenario: Botão de dormir com um trabalho no cartão 2
- **WHEN** o usuário toca o botão de ligar enquanto o cartão 2 está sendo reparado
- **THEN** a tela diz que o cartão 2 está em uso e que o console dorme quando terminar, e ele dorme sozinho no fim do reparo
