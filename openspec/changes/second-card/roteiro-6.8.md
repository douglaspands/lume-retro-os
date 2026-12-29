# Roteiro da 6.8: cartão 2 falso no R36S, 1ª entrega

Sem o usuário, pelo cabo. Nenhum passo suspende o console: só o botão de energia o acorda. O sono fica para a 6.2.
O desligamento com o slot 2 travado também fica fora: só com o usuário acordado e avisado.

Os tempos são estimativas, ainda sem medida no console. Total: cerca de 1 hora, mais os 5 minutos do passo 0.

## Regras durante o teste

- **Saves do cartão 1:** nada começa sem a cópia no PC, feita pelo `start`. **Nenhum jogo do cartão 1 é aberto.** Os testes
  abrem só jogos livres postos no cartão falso.
- **Configurações:** nenhuma é mudada. Confirmação de "Limpar opções", "Instalar" ou "Formatar" não é aceita no teste.
- **Sono:** com o PC no cabo, o launcher parado não pede para dormir (`idle_suspend`, `pc_connected`). O verbo `arm` da
  ferramenta e os roteiros com `suspend` não são usados.
- **Fotos da tela:** ficam em `cache/tmp/` e são apagadas no fim, porque a grade mostra nomes de jogos. Só fica a do painel
  Cartão, sem nome de jogo, para a wiki.
- **Parar na hora:** se o `end` acusar qualquer diferença nos saves, se o console não responder por 3 minutos, ou se algo for
  montado que não seja o cartão falso (`state` diz `NOT BY THE TEST`). Aí a coordenadora é avisada antes de qualquer
  conserto.

## Passos

| # | O que fazer | O que tem de acontecer | Tempo |
|---|---|---|---|
| 0 | **Antes de instalar a imagem com o cartão 2:** `boot_timing.py run --boots 5` na imagem de otimização | 5 tempos da primeira tela, para comparar no passo 13 | 5 min |
| 1 | Imagem nova, sem cartão falso. `card2_fake.py state`, os eventos `FAIL` do boot, foto do launcher. Guardar o sha256 dos `gamelist.xml` do cartão 1 | `slot2 absent`, nenhum erro novo, lista igual à de antes, sem `SD1` nem `SD2` | 3 min |
| 2 | `card2_fake.py start` | saves e states copiados para o PC, com o sha256 | 3 min |
| 3 | `card exfat`; `put` de dois jogos livres com save, de um sistema que já existe no cartão 1; `dup` de um jogo do cartão 1 | `slot2 ready`; o aviso de cartão posto; os jogos na grade; `SD1` e `SD2` só no repetido | 6 min |
| 4 | Abrir um jogo livre **do cartão 2**, gravar save e state, fechar, abrir de novo | o `state` conta os arquivos novos no cartão 2; o jogo volta de onde parou. Depois da segunda vez, nenhum arquivo novo nem mudado em `saves/` e `states/` do cartão 1 (`kept_saves.card_sums` contra a cópia do passo 2) | 7 min |
| 5 | `put` em `ports` de um script de teste que só termina, e abrir | recusa `card2_port`, com o texto na tela; o script não roda | 3 min |
| 6 | Com o jogo do passo 4 aberto: `ask eject-card2`. Fechar o jogo e pedir de novo | primeiro `fail game`, e o jogo segue; depois `ok` e `slot2 safe` | 4 min |
| 7 | Em `safe`: `ask mount-card2`; remover de novo; `pull`; `back` | volta a `ready`; depois `absent`; com o cartão de volta, os saves dele estão lá | 4 min |
| 8 | No launcher: `pull --keep` sem remover antes, e `back` | `gone` e o aviso; os jogos dele somem da grade; na volta, `ready` | 4 min |
| 9 | No meio do jogo do cartão 2: `pull --keep`, e `back` | o jogo fecha com o motivo; o launcher volta; na volta, vale o último save gravado | 5 min |
| 10 | `card fat32`: repetir os passos 4, 6 e 8, só o caminho principal | o mesmo do exFAT | 7 min |
| 11 | `card lume`, `dirty`, `other`, `unreadable`, `readonly`, um de cada vez; foto do painel em cada um | `ready`, `ready` depois da verificação, `refused badfs`, `refused read`, `refused readonly`; o painel diz o motivo e nunca formata sozinho | 9 min |
| 12 | `card exfat` e `fail` (o cartão fica, mas nada é lido), depois `pull` | o launcher continua respondendo aos botões; o painel mostra o erro | 3 min |
| 13 | `card2_fake.py end`; `boot_timing.py run --boots 5`; `boot_timing.py compare` com o passo 0 | saves com o mesmo sha256; a primeira tela no mesmo tempo, dentro da variação | 8 min |

A foto do painel Cartão para a wiki sai no passo 3, em inglês, português e espanhol só se der para trocar o idioma sem gravar a
configuração; senão, só no idioma em que o console está.

## Como tudo volta ao que era

- **Cartão falso:** vive na RAM. O `end` desliga tudo. Se o cabo cair, o console limpa sozinho 30 minutos depois do último
  comando, e um reinício também acaba com o teste.
- **Saves e states do cartão 1:** o `end` compara o sha256 de todos. A ferramenta só lê; se houver diferença, ela acusa e
  não conserta. A cópia fica no PC.
- **Listas do cartão 1:** o sha256 dos `gamelist.xml` é comparado com o do passo 1.
- **O que fica no cartão 1:** as linhas do teste no `events.log`, e talvez uma pasta `recovery/card2-*`, se o reparo do cartão
  sujo guardar uma cópia. O `end` diz o nome dela, e quem apaga é o usuário.
- **Imagem:** se a nova der problema, voltar para a de otimização, instalada antes dela. Isso é com a coordenadora.

## O que este teste não prova

- O contato, a detecção elétrica e a troca física de um cartão; o evento do udev; a leitura do CID e do tipo SD; a velocidade.
- O boot com um cartão no slot 2, e o GA36 inteiro.
- **Dormir e acordar:** o tempo a mais em exFAT e em FAT32, a troca e a retirada durante o sono, a remoção logo depois de
  acordar, o aviso de sono que espera o cartão e o cancelamento pelo botão. Vai para a 6.2, com o usuário.
- **Desligar com o slot 2 travado** (`poweroff -n -f`): por último, com o usuário avisado.
- Abrir um jogo do cartão 1 nesta imagem: não é feito para não mexer nos saves. O usuário confere no teste dele.
- A recusa do port usa um script de teste no cartão 2, e não um port de verdade repetido nos dois cartões.
