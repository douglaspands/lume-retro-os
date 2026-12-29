# N64: emulação numa thread e desenho em outra (análise, sem código)

2026-12-29, change `emulator-code-tuning`. Os jogos são citados pelo número da lista do console.

**Recomendação: não começar agora.** A thread de GL do driver tira da emulação boa parte do que esta divisão tiraria, sem
mexer no emulador. No GA36 ela já está em uso. No R36S levou o jogo 3 de 86,7 para 98,4%, que é o teto da tela (59,02 Hz).
Reabrir só se, com essa thread, sobrar um jogo abaixo da velocidade cheia.

## Quanto tempo é desenho

Thread de emulação, em ms por quadro, com o perfilador ligado (ele aumenta o tempo). Para 60 quadros por segundo ela
precisa ficar abaixo de 16,7 ms. "Desenho" soma a lista de desenho e os vértices, texturas e combinador, a camada GL, o
driver e a parte do kernel que envia à GPU. O resto é "emulação". O teto supõe duas threads que nunca se esperam: vale a
maior das duas.

| Console e jogo | Total | Desenho | Emulação | Teto com a divisão | Situação do perfil |
|---|---|---|---|---|---|
| R36S, 3 | 20,5 | 11,9 | 8,6 | 11,9 (-42%) | core com 0001 a 0020, sem a thread de GL |
| R36S, 2 | 21,6 | 9,8 | 11,8 | 11,8 (-45%) | core antigo |
| R36S, 4 | 28,9 | 17,4 | 11,5 | 17,4 (-40%) | core antigo, antes do 0018, que acelerou essa cena |
| GA36, 3 | 22,4 | 12,8 | 9,7 | 12,8 (-43%) | sem a thread de GL |
| GA36, 3 | 15,3 | 6,6 | 8,7 | 8,7 (-43%) | com a thread de GL, que usa mais 5,6 ms em outro núcleo |
| GA36, 4 | 22,2 | 14,3 | 8,0 | 14,3 (-36%) | core antigo, sem a thread de GL |

**Falta medir:** o jogo 1 nos dois consoles; os jogos 2 e 4 com o core atual; o R36S com a thread de GL.

O teto não será alcançado: a conta não inclui copiar dados, passar comandos nem esperar.

## Quantas vezes uma parte espera a outra

- **O jogo lendo a imagem de volta: nenhuma vez.** Em dez jogos no PC, nos primeiros 1800 quadros de cada um, o core não
  fez nenhum `glReadPixels`. Isso cobre abertura e demonstração, não todas as fases. Quando acontece, a emulação tem de
  esperar o desenho terminar.
- **Fim de imagem: uma vez por imagem mostrada**, ou 0,4 a 0,9 por quadro nesses jogos.
- **Memória do jogo: o ponto difícil.** O emulador avisa o fim da lista ao jogo cerca de 21 µs depois, e o fim do desenho
  cerca de 85 µs depois, em tempo do N64. O jogo pode então reescrever listas, vértices e texturas que a outra thread ainda
  não leu. Avisar mais tarde muda o ritmo do jogo; copiar tudo custa tempo.

## Onde cortar

| Corte | O que sai da emulação | Problema |
|---|---|---|
| A. Driver | driver e envio à GPU | nenhum no emulador: é a thread de GL, já feita |
| B. Camada GL | A, mais 0,9 a 1,3 ms | ganho pequeno depois de A |
| C. Comandos do RDP | B, mais texturas e combinador (0,5 a 1,2 ms) | copiar a memória de texturas (4 KB) quando ela muda |
| D. Lista inteira | todo o desenho | o jogo reescreve a memória; copiar os 4 a 8 MB por imagem é caro demais |

- Depois de A, os cortes B e C juntos tiram 1,8 ms dos 15,3 do jogo 3 no GA36 (12%), antes de descontar as cópias.
  Só o D chega perto do teto, e é o de maior risco para a imagem.
- **Contexto GL:** o RetroArch entrega o contexto à thread que roda o core. C e D precisam de um segundo contexto ou de
  devolver os comandos a essa thread.
- **Memória:** poucos MB para as filas (estimativa). **Atraso:** até uma imagem a mais entre o botão e a tela, a menos que
  a emulação espere no fim de cada imagem, o que devolve parte do ganho.
- **Núcleos:** com a thread de GL seriam três threads pesadas em quatro núcleos, com mais calor e bateria.

## Quando reabrir

1. Medir os jogos do cartão no R36S com a thread de GL e listar os que ficam abaixo da velocidade cheia.
2. Tirar o perfil só desses. Se o teto calculado for de pelo menos 10% do quadro, vira uma change própria, pelo corte D e
   com protótipo no PC (imagem igual em dez jogos) antes de qualquer console.
3. Se nenhum ficar abaixo, o assunto fecha. O tempo rende mais no recompilador, que nenhuma thread de vídeo alivia.
