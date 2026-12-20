# Spec Delta

## ADDED Requirements

### Requirement: Limite de velocidade com a GPU adormecida
No R36S, mudar o limite de velocidade da GPU enquanto ela está adormecida pela economia de energia MUST NOT travar o console nem deixar a GPU sem responder. O limite novo MUST valer quando a GPU acordar.

#### Scenario: Trocas seguidas com a GPU adormecida
- **WHEN** o limite ou a velocidade da GPU muda 5000 vezes com ela adormecida, e ela acorda depois de cada troca
- **THEN** o console continua funcionando, e o log do kernel não tem nenhuma falta de confirmação do domínio da GPU

#### Scenario: Volta de um jogo com overclock
- **WHEN** um jogo com o overclock da GPU ligado fecha e o launcher volta, 50 vezes seguidas
- **THEN** o launcher aparece todas as vezes, sem reinício, e a GPU fica no máximo na velocidade do menu
