# Design

## Context

O launcher já resolve emulador, aspecto e shader em três camadas (`lume_core::options`) e passa o resultado ao
RetroArch só para aquela execução (`--lume-set`, `--set-shader`; `lume-ui/src/launch.rs`). O RetroArch amplia
hoje sem filtro (`video_smooth` desligado), menos no Doom, que o liga em `retroarch-core.keys`. A linha Shader do
menu existe, mas a imagem não traz nenhum shader (P-68).

Ampliação na tela de 640x480, com o aspecto do core:

| Sistema | Imagem | Ampliação (largura x altura) |
|---|---|---|
| CPS1, CPS2 | 384x224 | 1,67 x 2,14 |
| SNES | 256x224 | 2,50 x 2,14 |
| GBA | 240x160 | 2,67 x 2,67 |
| WonderSwan | 224x144 | 2,86 x 2,85 |
| Mega Drive, Neo Geo | 320x224 | 2,00 x 2,14 |
| PlayStation em 320x240 | 320x240 | 2,00 x 2,00 |

As fotos simuladas no PC (CPS2, GBA, SNES e WonderSwan) mostram: sem filtro, pontos de larguras diferentes e o
pontilhado do CPS2 com manchas em grade; no Nítido, pontos iguais e contorno definido; no Suave, a imagem toda
perde contorno.

## Goals / Non-Goals

**Goals:** o usuário escolhe por console e por jogo; um bom padrão de fábrica; nenhum quadro perdido.

**Non-Goals:** scanlines, CRT e outros enfeites (P-68); filtros que redesenham os pontos (xBR, HQx); PSP e N64.

## Decisions

### D1. Três valores numa opção própria
`off`, `sharp` e `soft`, num campo novo das camadas, separado do Shader. *Alternativa:* pôr o Nítido na lista de
shaders; esconderia o Suave, que não é shader, e misturaria a escolha com enfeites.

### D2. Suave é o filtro da GPU
`soft` liga `video_smooth`; `off` o desliga. Não há passo a mais: a GPU já lê a textura uma vez por ponto da tela,
e no Doom isso não custou CPU.

### D3. Nítido é um shader próprio, com duas formas a medir
1. **Um passo:** o shader calcula a posição dentro do ponto e mistura só na emenda. É o mais leve, mas a Mali-400
   faz contas no fragmento com pouca precisão, e a posição pode errar em imagens largas.
2. **Dois passos:** amplia 2x sem filtro e depois usa o bilinear. Não depende da precisão, mas gasta um passo e
   memória de vídeo.

A primeira que ficar correta e em velocidade cheia no GA36 vale para os dois consoles. Se nenhuma ficar, o Nítido
não é oferecido no GA36.

### D4. Um shader escolhido pelo usuário vence
Com um shader na linha Shader, o Nítido não é aplicado: dois shaders ao mesmo tempo mudariam o resultado do que o
usuário escolheu. O Desligado e o Suave continuam valendo para a última ampliação.

### D5. Padrão de fábrica no catálogo
Campo `smooth` por sistema em `systems.json`; ausente quer dizer `off`. O usuário escolheu pelas fotos
(2026-12-26): `sharp` em `cps1`, `cps2`, `snes`, `gba` e `wonderswan`; `soft` no `doom` (como hoje) e `off` no resto. O sistema `arcade` mistura
tamanhos de imagem e é decidido depois das medições.

### D6. A regra do Doom sai do core
As linhas `video_smooth=true` do `prboom` saem de `retroarch-core.keys`; senão venceriam a escolha do usuário ou
seriam vencidas por ela sem ninguém saber.

### D7. A suavização é um agrado e nunca pesa no jogo (usuário, 2026-12-26)
"A suavização não pode pesar no console, é apenas um agrado visual, mas a experiência do jogo não pode ser
afetada." Ela é o contrário dos efeitos que os jogos usavam, que fazem parte do jogo: na dúvida, sai.

- **Fica desligada de fábrica até ser medida.** Os padrões escolhidos na 1.1 só entram no catálogo depois da
  3.2, e só no console em que passarem. O Doom continua Suave: já era assim, e não custou CPU.
- **Medido no GA36** (2026-12-26), num dos jogos mais pesados do Neo Geo Pocket Color, com velocidade cheia e
  sem falha de som em todos: sem suavização, 55,1 fps e GPU a 181 MHz em média; Suave, 55,1 fps e 182 MHz;
  Nítido de duas passagens, 55,0 fps e 262 MHz; Nítido de uma, 54,7 fps e 405 MHz (97% do tempo no máximo,
  408 MHz). A rodada sem filtro do Nítido não o tirou, então a referência é a da medição do Suave.
- **Decidido com esses números** (o usuário deixou a decisão com o agente, 2026-12-26): o Nítido sai de fábrica
  nos cinco sistemas e fica no menu; o Neo Geo Pocket e o Color ganham Suave, que alivia o serrilhado e o
  degradê que o usuário notou, desde que o R36S também não mostre custo.
- **Medido em 2026-12-27**, um jogo pesado por sistema, contra o mesmo jogo sem suavização:

  | Console | Sistema | Desligado | Suave | Nítido |
  |---|---|---|---|---|
  | GA36 | SNES | 53,2 fps | 53,2 | 52,8 |
  | GA36 | WonderSwan | 54,7 fps | 54,7 | 54,4 |
  | GA36 | CPS2 | 55,1 fps | 55,1 | 54,2 |
  | R36S | SNES | 58,5 fps | 58,5 | 58,5 |
  | R36S | GBA | 59,0 fps | 59,0 | 58,9 (CPU de 745 para 791 MHz) |
  | R36S | WonderSwan | 59,0 fps | 59,0 | 59,0 |

  O Nítido fica desligado de fábrica nos dois: pesa no GA36, e na tela pequena o usuário não vê o ganho. A medição
  parou aí, com o acordo dele; Mega Drive, Neo Geo Pocket no R36S e CPS2 no R36S ficaram sem número.
- **Suave de fábrica também no WonderSwan, no MSX e no MSX2** (2026-12-27): o usuário notou pontos muito grandes
  neles e no Neo Geo Pocket. São as imagens com menos pontos, ampliadas de 2,5 a 3 vezes ou mais. O MSX ainda
  precisa ser medido.
- **Para passar**, nos jogos mais pesados do sistema, contra o mesmo jogo sem suavização: nenhum quadro a
  menos, velocidade cheia, nenhuma falha de som, clock da CPU sem aumento acima do ruído e GPU com folga
  para o HUD e os avisos por cima do jogo.
- **Se o Nítido não passar**, mede-se a forma de duas passagens; se ela também não passar, o sistema fica
  desligado naquele console. Um filtro de efeito do jogo tem prioridade: os dois são medidos juntos.

## Risks / Trade-offs

- [Precisão da Mali-400 deforma o Nítido de um passo] → comparar a captura do console com a imagem calculada no PC
  antes de escolher a forma.
- [Mais um passo de GPU gasta bateria] → medir o clock da GPU com e sem, nos jogos mais pesados.
- [As fotos do PC não são a tela do console] → o usuário confirma nos dois aparelhos antes de fechar.
- [Mais uma linha no menu] → medir a tela contra o protótipo em 640x480; o usuário aprova o protótipo antes.

## Migration Plan

Um cartão sem a opção usa o padrão do catálogo. **Voltar ao build anterior não é de graça** (achado da
2.1): os builds anteriores a este recusam o arquivo de opções inteiro quando ele tem um campo que não
conhecem, e a gravação seguinte perde as outras escolhas daquele arquivo. Só acontece com quem mudou a
linha Suavizar e depois voltou; antes de voltar, guardar uma cópia dos arquivos de opções. Deste build
em diante, campo e valor desconhecidos são ignorados, o que um teste confere.

## Open Questions

Nenhuma que mude o que será feito; o sistema `arcade` é decidido depois da 3.2.
