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
pontilhado do CPS2 com manchas em grade; no Suave, a imagem toda perde contorno. Um terceiro modo, o Nítido, foi
feito, medido e removido (D3).

## Goals / Non-Goals

**Goals:** o usuário escolhe por console e por jogo; um bom padrão de fábrica; nenhum quadro perdido.

**Non-Goals:** scanlines, CRT e outros enfeites (P-68); filtros que redesenham os pontos (xBR, HQx); PSP e N64.

## Decisions

### D1. Dois valores numa opção própria
`off` e `soft`, num campo novo das camadas, separado do Shader.

### D2. Suave é o filtro da GPU
`soft` liga `video_smooth`; `off` o desliga. Não há passo a mais: a GPU já lê a textura uma vez por ponto da tela,
e no Doom isso não custou CPU.

### D3. Nítido removido (usuário, 2026-12-27)
O Nítido misturava só a emenda entre dois pontos, com um shader próprio em um ou dois passos. Funcionava, mas
custava até 0,9 quadro por segundo no GA36 e, no tamanho da tela dos consoles, não mostrou vantagem sobre o Suave (D7). Saíram
o valor do menu, os shaders do pacote e os testes deles; o código fica no histórico do git (`b40afcf4`). Um arquivo
de opções que ainda tenha `sharp` é lido como "sem escolha": o jogo volta ao padrão, sem perder as outras opções.

### D4. O shader do usuário não muda a suavização
(A linha Shader saiu do menu em 2026-12-28, a pedido do usuário, até uma change própria trazer shaders: P-68.)
O Desligado e o Suave valem para a última ampliação, com ou sem um shader na linha Shader.

### D5. Padrão de fábrica no catálogo
Campo `smooth` por sistema em `systems.json`; ausente quer dizer `off`. O usuário escolheu pelas fotos
(2026-12-26) o Nítido em cinco sistemas; sem ele, vale a lista da D7: `soft` em `ngp`, `ngpc`, `wonderswan`, `msx`,
`msx2` e `doom`, e `off` no resto. Em 2026-12-28 o usuário pediu `soft` nos portáteis: também `gba`, `gb`, `gbc`, `gamegear` e o `tamagotchi` colorido.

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

  O Nítido pesa no GA36, e na tela pequena o usuário não vê o ganho; por isso saiu (D3). A medição parou aí, com
  o acordo dele; Mega Drive, Neo Geo Pocket no R36S e CPS2 no R36S ficaram sem número.
- **Suave de fábrica também no WonderSwan, no MSX e no MSX2** (2026-12-27): o usuário notou pontos muito grandes
  neles e no Neo Geo Pocket. São as imagens com menos pontos, ampliadas de 2,5 a 3 vezes ou mais. O MSX ainda
  precisa ser medido.
- **Suave de fábrica também no GBA, no Game Boy e no Game Boy Color** (usuário, 2026-12-28): "ative o modo suavização como
  default do gba e gbc" e, sobre o gb e o gbc, "quero que deixe default a suavização ligada". O GBA não perdeu velocidade no R36S (tabela acima); o GBA no GA36 e o Game Boy e o Color
  nos dois ainda precisam ser medidos.
- **Suave de fábrica nos portáteis** (usuário, 2026-12-28): "todos os portateis se beneficiam da suavização, pode
  deixar default para todos", "menos o tamagotchi monocromatico" e "o psp pode ignorar tambem". O usuário notou a
  vantagem no GB, GBC, GBA, Neo Geo Pocket e Color, WonderSwan e Game Gear. O sistema `tamagotchi` tem os dois
  tipos de aparelho: o campo `smooth_min_size` os separa pelo tamanho da ROM (até 640 KB, monocromático; de 4 MB
  em diante, colorido). O PSP fica com o filtro do próprio PPSSPP. O Game Gear ainda precisa ser medido.
- **Suave de fábrica também nos arcades e nos consoles de mesa** (usuário, 2026-12-28): "todos os arcades e
  consoles de mesa se beneficiam da suavização, pode deixar ativo por padrão, salve a excessão do Atari, que achei
  melhor sem a suavização". Ficam em `off` só o `atari2600`, os Tamagotchi monocromáticos e o que não é do
  RetroArch (PSP, LÖVE e ports).
- **Para passar**, nos jogos mais pesados do sistema, contra o mesmo jogo sem suavização: nenhum quadro a
  menos, velocidade cheia, nenhuma falha de som, clock da CPU sem aumento acima do ruído e GPU com folga
  para o HUD e os avisos por cima do jogo.
- Um filtro de efeito do jogo tem prioridade: os dois são medidos juntos.

## Risks / Trade-offs

- [As fotos do PC não são a tela do console] → o usuário confirma nos dois aparelhos antes de fechar.
- [Mais uma linha no menu] → medir a tela contra o protótipo em 640x480; o usuário aprova o protótipo antes.

## Migration Plan

Um cartão sem a opção usa o padrão do catálogo. **Voltar ao build anterior não é de graça** (achado da
2.1): os builds anteriores a este recusam o arquivo de opções inteiro quando ele tem um campo que não
conhecem, e a gravação seguinte perde as outras escolhas daquele arquivo. Só acontece com quem mudou a
linha Suavizar e depois voltou; antes de voltar, guardar uma cópia dos arquivos de opções. Deste build
em diante, campo e valor desconhecidos são ignorados, o que um teste confere.

## Open Questions

Nenhuma.
