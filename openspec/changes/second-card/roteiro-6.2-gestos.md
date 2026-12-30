# Gestos com o cartão 2 de verdade, R36S ligado (tarefa 6.2)

Imagem `20261230-010812` ou mais nova, nunca uma anterior com dois cartões (tarefa 2.16). O usuário faz, a coordenadora confere
pelo cabo e só então libera o próximo gesto. Uns 10 minutos. Vale para o R36S; o GA36 tem a sua janela depois do cartão novo.

## Antes
- **A entrada 1 nunca é tocada.** Marcar com o usuário qual é a 2 antes de começar.
- Bateria acima de 35%, launcher na tela, nenhum jogo aberto, nenhuma outra sessão usando o console.
- Cópia dos saves do cartão 1 no PC, conferida (`kept_saves.copy_card`), e o sha256 dos setores 0 e 4456448 do cartão 1.
- `slot2 ready`, os dois `ios` em 3,30 V, nenhum erro de mmc desde o boot. Anotar quantas linhas o `dmesg` já tem.
- Um jogo do cartão 2 escolhido antes. Nenhum jogo do cartão 1 é aberto durante o roteiro.

## Os gestos
| Nº | O usuário faz | O usuário vê | A coordenadora confere |
|---|---|---|---|
| 1 | Configurações > Cartão > "Remover cartão 2 com segurança" | "Já pode tirar o cartão 2" | `slot2 safe`, `/storage2` desmontado |
| 2 | Tira o cartão 2 | Nenhum aviso novo (o "Já pode tirar" do gesto 1 foi o último; "Cartão 2 retirado" só aparece sem a remoção segura); os jogos dele já não estão na lista | sem `mmcblk1`; **conferência do cartão 1** |
| 3 | Põe o cartão 2 | "Cartão 2: N jogos na lista" | `slot2 ready`; os dois `ios` em 3,30 V; **conferência do cartão 1** |
| 4 | Abre o jogo do cartão 2, grava um state (Fn+R1), espera o "pode ir" e **tira o cartão com o jogo aberto** | O jogo fecha, com o aviso de que o cartão 2 saiu | "card 2 came out"; launcher de pé; **conferência do cartão 1** |
| 5 | Põe o cartão 2 | "Cartão 2: N jogos na lista" | `slot2 ready`; o state do gesto 4 está lá; **conferência do cartão 1** |
| 6 | Aperta o botão de ligar (dorme), espera 10 s, **tira o cartão 2**, espera 10 s, aperta de novo | Launcher; "Cartão 2 retirado" | sem `mmcblk1`; **conferência do cartão 1** |
| 7 | Põe o cartão 2 | "Cartão 2: N jogos na lista" | `slot2 ready`; 3,30 V; **conferência do cartão 1** |
| 8 | Desliga pelo menu, com os dois cartões, espera apagar e liga | Launcher; os jogos do cartão 2 na lista | desligamento limpo no log; 0 erros; é o 10º boot da 2.16 |

**Conferência do cartão 1:** nenhuma linha nova de erro de `mmc0` ou `mmcblk0`, `/storage` gravável, setores 0 e 4456448 com o
mesmo sha256 (`iflag=direct`).

## Quando parar
**Parar tudo e desligar pelo menu** (sem reiniciar e sem pôr o cartão 2 de volta), se aparecer:
- qualquer erro de `mmc0` ou `mmcblk0`, `/storage` em só leitura, ou um dos dois setores com outro sha256;
- 1,80 V em qualquer um dos dois `ios`;
- tela parada por mais de 30 s, ou o console que não acorda.

Se o menu não responder: não tirar nenhum cartão, esperar a coordenadora. O console volta a ligar só com o cartão 1.

**Parar só o gesto e anotar**, sem repetir: mensagem diferente da tabela, cartão 2 que não volta para a lista, state do gesto
4 que falta.

**Não é motivo para parar:** erros de `mmc1`/`mmcblk1` ou do exFAT dele no instante do gesto 4, com o cartão arrancado em uso;
o reparo dele ao voltar no gesto 5, com o aviso na tela.

## Depois
- Saves do cartão 1 contra a cópia: só o do bichinho pode mudar, com a linha `[pet-live]` no log.
- Jogos do cartão 2 com o mesmo sha256 de antes; `fsck.exfat -n` nele, desmontado.
- Resultado de cada gesto na 6.2; se o gesto 8 passar sem erro, a 2.16 fecha.
