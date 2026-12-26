# Design

## Context

Lido no código em 2026-12-26; **nada foi compilado nem medido**. Commits: `libretro/beetle-ngp-libretro`
`a50d5ac288a81f2104ddf43195a4efdd15c72227`, `libretro/beetle-wswan-libretro`
`77d26500ac23f7d30ecfd4014a9ce2bdcbe67963` e `libretro/blueMSX-libretro`
`75de53a3c851e1e951f09add6b59314cdf06b46b` (os dois últimos já são os dos aports).

**Neo Geo Pocket (`mednafen_ngp`)**
- Extensões `ngp`, `ngc`, `ngpc` e `npc`; o RetroArch extrai o `.zip`. A BIOS é emulada no próprio core
  (`biosHLE.c`), sem arquivo.
- Tela 160x152, 20:19, 60,25 quadros por segundo. Um jogador, sete botões. A única opção é o idioma do
  aparelho (`ngp_language`: inglês ou japonês).
- Botões: o de baixo do console é o A do aparelho, o da direita é o B, e o Start é o Option.
- **Save do cartucho:** o core grava um arquivo `.flash` na pasta de saves, e **só ao fechar o jogo**
  (`rom_unload` chama `flash_commit`). O RetroArch não vê esse save (`retro_get_memory_data` só dá a RAM),
  então a gravação periódica dele não vale aqui: com a bateria no fim, o progresso se perde.
- **Cabo:** as chamadas de comunicação da BIOS existem, mas acabam em três funções vazias
  (`system_comms_read`, `_poll` e `_write`, em `system.c`).

**WonderSwan (`mednafen_wswan`)**
- A porta serial e o cabo já são emulados (`comm.c`), pela interface `RETRO_ENVIRONMENT_GET_LINK_INTERFACE`
  (109, experimental). O RetroArch 1.22.2 do Lume **não a tem**, então hoje o cabo nunca aparece.
- Essa interface faz os dois aparelhos andarem em passo por tempo emulado. O byte leva 800 ou 3.200 ciclos
  de 3,072 MHz (0,26 ou 1,04 ms), bem menos que a ida e volta pelo cabo USB.
- Cada aparelho tem o próprio relógio serial, sem relógio comum no cabo.

**MSX e ColecoVision (`bluemsx`)**
- Os dois controles são emulados. Não há cabo entre aparelhos para emular aqui: são jogos de dois controles.
- O netplay do RetroArch **recusa** o core: o `.info` declara `savestate_features = "serialized"`, e ele pede
  `deterministic`. O estado é de 4 MB, copiado a cada quadro no netplay: o PlayStation, com 4,25 MB, já está
  pausado por falta de velocidade no GA36 (P-153).
- O relógio do MSX2 vem da hora do console (`RTC.c`).

O `lume-link` já tem os dois caminhos necessários: o cabo por `netpacket` com o jogo pedindo a ligação
(`gpsp`, arquivo `link-want`) e os controles em passo dentro do core (`parallel_n64`).

## Goals / Non-Goals

**Goals:** o Neo Geo Pocket pronto só com as ROMs; velocidade cheia no menor clock possível; partida entre
o GA36 e o R36S nos quatro sistemas, onde a prova permitir, sem telas novas.

**Non-Goals:** cabo com o Dreamcast, mais de dois consoles, core RACE, cabo serial do MSX, partida entre
consoles iguais (P-151) e qualquer mudança no netplay do RetroArch.

## Decisions

### D1. Beetle NeoPop, um build por imagem
Escolha do usuário. Core sem lançamento, fixado num commit. O aport segue o do `libretro-mednafen-wswan`,
e o `cores_lume.py` gera as variantes. O RACE só entra em discussão se o Beetle não chegar à velocidade cheia.

### D2. Dois sistemas, `ngp` e `ngpc` (pedido do usuário, 2026-12-26)
Uma lista para o Neo Geo Pocket e outra para o Neo Geo Pocket Color, como o Game Boy e o Game Boy Color. O core é o
mesmo e reconhece o modelo pelo cartucho; quem define a lista é a pasta. O logo é marca registrada: fica só no
cartão; sem ele, o Dock mostra a sigla `NGP` ou `NGPC`. A partida pelo cabo pode juntar os dois, como no aparelho.
*Antes:* um sistema só, `ngp`, como no WonderSwan.

### D3. Save do cartucho gravado logo, patch `0001-lume-flash-save.patch`
O core passa a gravar o `.flash` cerca de 2 segundos depois da última escrita no cartucho, e continua gravando
ao fechar. Vai para um arquivo temporário, que troca de nome no fim, para uma queda de energia no meio não
estragar o save anterior. Sem escrita nova, nenhum acesso ao cartão. O formato não muda.

A cópia do save antes da partida (`lume-link`) precisa incluir o `.flash`: a 4.4 confere.

### D4. Uma peça comum para os cabos, sobre o `netpacket`
Neo Geo Pocket e WonderSwan trocam bytes por uma porta serial. Um arquivo C pequeno, igual nos dois patches,
cuida de: fila de bytes nos dois sentidos, sessão do `netpacket`, conferência de versão, queda da ligação e o
`link-want` (mesmo contrato do `gpsp`). A tarefa 4.1 fixa essa interface com testes antes dos dois patches.

Alternativa recusada: levar a interface de ligação nova ao RetroArch. É grande, experimental e mexeria no
programa que abre todos os sistemas.

### D5. Neo Geo Pocket: preencher as três funções vazias
O byte escrito entra na fila de saída; o recebido é entregue no ritmo da porta, e não todos de uma vez. O
estado da fila **não** entra no save state: carregar um estado durante a partida fica recusado, como no N64.
Como o jogo pergunta à BIOS se chegou byte, espera-se que aceite o atraso do cabo; a 4.2 confirma com
um programa de teste, e a 6.2 com jogos.

### D6. WonderSwan: o cabo que já existe, com outro transporte
O `comm.c` continua com a emulação da porta; muda só quem leva o byte. Dois modos possíveis:
1. **Livre** (primeiro a tentar): o byte recebido entra na porta quando chega, no ritmo dela, sem parar o outro
   console. É barato e não trava, mas um jogo que espere resposta em menos tempo que o cabo pode desistir.
2. **Em passo:** os dois aparelhos esperam um pelo outro, como o upstream faz. É fiel, mas cada espera custa
   uma ida e volta pelo cabo e pode derrubar a velocidade.

A 4.3 mede os dois no PC com atraso de cabo simulado, e o livre fica se os programas de teste passarem.

**Escolhido: o livre** (4.3, 2026-12-26). Dois cores em dois processos, um quadro a cada 13,25 ms, atraso de ida;
`MEASURE=1` no `tests/wswan/run_tests.sh` refaz a tabela. O em passo é o do upstream sem mudança, sobre a peça
comum. "Respostas" são perguntas de um byte respondidas em 150 quadros.

| Modo | Atraso | Quadros/s: 9.600 / 38.400 | Bytes certos: 9.600 / 38.400 | Respostas: 9.600 / 38.400 |
|---|---|---|---|---|
| Livre | 0, 1 e 2 ms | 75,5 / 75,5 | todos / todos | 149 / 149 |
| Livre | 10 ms | 75,5 / 75,5 | todos / todos | 74 / 74 |
| Em passo | 0 ms | 75,5 / 75,5 | todos / todos | 938 / 3.592 |
| Em passo | 1 ms | 37,7 / 29,1 | todos / perde | 932 / 2.005 |
| Em passo | 2 ms | 32,4 / 31,3 | perde / perde | 932 / 985 |
| Em passo | 10 ms | 32,1 / 32,1 | perde / perde | 150 / 150 |

Motivo: o em passo espera o cabo a cada 800 ciclos (0,26 ms), até 51 vezes por quadro; com 1 ms de ida a velocidade
já cai à metade, e só não cai mais porque a espera tem limite (50 ms por quadro), que é quando ele perde bytes. O
livre passou em todos os programas. O preço dele é a demora: cerca de uma resposta por quadro (13 ms; até 2 quadros
de espera com 10 ms de ida), contra 0,5 a 2 ms no cabo de verdade. Um jogo que desista antes disso não liga; só a
6.2 mostra se algum desiste.

### D7. MSX e ColecoVision: controles em passo, dentro do core
O mesmo desenho do N64 (`docs/LUME-LINK.md`, "Multijogador no N64"): ao entrar, quem hospeda manda o estado
uma vez; depois só os botões viajam, 2 quadros adiantados. Não há cópia do estado a cada quadro.

Isso exige que o GA36 (32 bits) e o R36S (64 bits) emulem **exatamente igual**. A 5.1 prova isso no PC antes de
qualquer patch de partida. Se não for igual e a causa não tiver correção pequena, o modo **não entra** e vira
pendência. Na sessão, o relógio do MSX2 é o de quem hospeda. A BIOS e as opções de emulação têm de ser as
mesmas: a oferta do convite leva essa informação, e a partida nem abre se for diferente.

O teclado na tela **fica ligado na partida, em passo** (decisão da 5.2): muito jogo de MSX só começa ou só
escolhe o número de jogadores pelo teclado, e o console não tem outro. Cada console desenha e comanda o seu;
só as teclas viajam, e as dos dois se somam, porque o MSX tem um teclado só.

### D8. Catálogo e início da partida
| Core | Modo | `how` | Mesmo jogo |
|---|---|---|---|
| `mednafen_ngp_*` | `cable` | `netpacket` | não |
| `mednafen_wswan_*` | `cable` | `netpacket` | não |
| `bluemsx_*` | `pads` | `netpacket` | sim |

O convite usa as telas atuais. Nos dois cabos, a ligação automática pelo `link-want` também vale, como no GBA.
Cada modo nasceu `paused`. *Mudança do usuário (2026-12-26):* os modos entram ligados no build que vai
para a prova 6.2; o que falhar nela volta para `paused`.

### D9. Opções de fábrica, imagem e tema
Idioma do aparelho em inglês; o japonês fica como opção por jogo. Escala pela regra dos portáteis: inteira cabe
em 3x, 480x456. Cor própria nos temas `lume` e `lume-marcas`, com contraste de pelo menos 3:1 e fonte anotada.

### D10. Prova
O roteiro abre os jogos pela posição na lista, sem saber quais são. Os documentos registram só se passou, sem
nomes, contagens nem origem dos jogos. Os testes no PC usam cartuchos gerados pelo próprio teste. Jogos livres
para o conjunto de exemplo entram com a fonte e a licença anotadas (P-113).

### D11. A tela lenta dos portáteis
As telas do Neo Geo Pocket e do WonderSwan demoravam a trocar de imagem, e jogos contavam com isso: um sprite
desenhado quadro sim, quadro não parecia transparente (pedido do usuário em 2026-12-26, com base no que ele leu
sobre os aparelhos; não há medida nossa da tela original). O core mistura cada quadro com o anterior, meio a
meio, como o `gpsp_frame_mixing` do GBA, por `ngp_lcd_ghosting` e `wswan_lcd_ghosting`, ligadas de fábrica e com
texto em inglês, espanhol e português.

O WonderSwan roda a 75 quadros por segundo e a tela a 60: o core pula um em cada cinco. Esse quadro também é
desenhado e entra na mistura; sem ele, dois quadros da mesma fase se juntariam 15 vezes por segundo e o sprite
piscaria.

A mistura é feita no core, e não por um shader, para custar pouco e não depender do driver de vídeo. Ela só
muda a imagem mostrada: o estado, o som e as partidas a dois ficam iguais.

## Risks / Trade-offs

- **[Jogo que não aceita o atraso do cabo]** → modo em passo no WonderSwan; no Neo Geo Pocket, anotar que
  esse modo de jogo não liga.
- **[Emulação do MSX diferente entre 32 e 64 bits]** → a 5.1 vem antes; sem igualdade, o modo não entra.
- **[GA36 sem folga na partida]** → modo `paused` e pendência; o jogo sozinho não muda.
- **[Patches no WonderSwan e no MSX, já provados]** → sem ligação, o caminho custa um teste por quadro, e as
  provas dos dois sistemas são repetidas na 6.2.
- **[Pouco jogo tem modo para dois]** → esperado; o convite só faz sentido nos que têm.

## Decisões tomadas sem o usuário

| Decisão | Por quê | Onde mudar |
|---|---|---|
| Fica na imagem o build com LTO (`mednafen_ngp_lto_lume`) | os três empatam em velocidade e som; ele pede o menor clock (GA36: 1152 MHz contra 1200 dos outros dois; R36S: 1003 contra 1103) | `systems.json`, `rootfs/packages.txt`, `ADOPTED` em `cores_lume.py` |

## Migration Plan

Só acrescenta: um cartão antigo ganha a pasta no boot. Voltar ao build anterior deixa a pasta sem uso. Saves e
estados do WonderSwan e do MSX MUST continuar abrindo.

## Open Questions

- Nenhuma que mude o que será construído. O usuário ainda aprova os modelos dos agentes.
