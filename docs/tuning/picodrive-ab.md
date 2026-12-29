# Um core para os Sega de 8 e 16 bits: `picodrive` contra `genesis_plus_gx`

Estudo de 2026-12-20, para a decisão do usuário de 2026-12-21: a imagem leva **um core por
sistema** (arcade e N64 à parte). Hoje Master System, Game Gear, SG-1000, Mega Drive e Sega CD
abrem no `genesis_plus_gx_lume`, com o `picodrive` do upstream como alternativo (Master System,
Mega Drive e Sega CD); o 32X usa o `picodrive_lume`. O usuário prefere ficar **só com o
`picodrive`** (mais leve no ARM, e o pacote do Genesis Plus GX sairia da imagem), **desde que
ele prove ser melhor e use a BIOS original**. Este estudo junta o que dá para saber sem os
consoles (fonte fixada, medidas no PC) e deixa o protocolo das provas no aparelho. **O catálogo
não muda aqui:** a troca espera as provas no console e o ouvido do usuário.

Fontes lidas: `picodrive` `1890c293` (aport `libretro-picodrive`, `0_git20260926`) e
`Genesis-Plus-GX` `b72b8c96` (aport `libretro-genesis-plus-gx`, `0_git20260403`), os `.info`
do `libretro-core-info` 1.22.2 e o netplay do RetroArch 1.22.2. Ferramentas do PC:
[`tools/core-ab-harness/`](../../tools/core-ab-harness/README.md). Nenhum nome de jogo: os
jogos são as posições do conjunto de teste; as medidas por jogo, os WAV e as capturas ficam em
`cache/tmp/picodrive-ab/`, fora do git.

## 1. BIOS por sistema

As BIOS ficam na pasta de sistema do RetroArch (`system_directory = "/storage/bios"`, a pasta
`bios` do cartão). Os dois cores procuram os arquivos na raiz dela.

| Sistema | `genesis_plus_gx` | `picodrive` (upstream) | `picodrive_lume` com o patch 0001 |
|---|---|---|---|
| Mega Drive (TMSS, tela "PRODUCED BY OR UNDER LICENSE FROM SEGA") | `bios_MD.bin` (lê os primeiros 2 KB) com `genesis_plus_gx_bios = enabled`, que a imagem já liga (`.opt` de fábrica) | **não tem**: nenhum mapeamento de boot ROM nem registrador `$A14101`; o comentário "Act as TMSS BIOS" de `pico/media.c` é só a detecção do cabeçalho | `bios_MD.bin` com `picodrive_bios = enabled` (opção nova, padrão desligado): mesma tela do Genesis Plus GX, depois o jogo |
| Sega CD | `bios_CD_U.bin`, `bios_CD_E.bin`, `bios_CD_J.bin`, obrigatória, pela região do disco | obrigatória, pela região do disco; aceita os mesmos nomes e também `us_scd2_9306`, `SegaCDBIOS9303`, `us_scd1_9210` (EUA), `eu_mcd2_9306`, `eu_mcd2_9303`, `eu_mcd1_9210` (Europa), `jp_mcd2_921222`, `jp_mcd1_9112`, `jp_mcd1_9111` (Japão), em `.bin` ou `.zip` (`find_bios()` em `platform/libretro/libretro.c`) | igual ao upstream |
| Master System | `bios_U.sms`, `bios_E.sms`, `bios_J.sms` (opcionais), com a mesma opção `genesis_plus_gx_bios` | **não tem**: começa no estado de depois da BIOS (`pico/sms.c`, sem a porta `$3E` de controle de memória) | igual ao upstream (um patch seria maior que o do Mega Drive: porta `$3E`, troca BIOS/cartucho no mapeador do Z80, campo no estado) |
| Game Gear | `bios.gg` (opcional) | não tem | igual |
| 32X | não emula o 32X | sem BIOS: o libretro nunca carrega as BIOS do 32X (o código de `platform/common/emu.c` está em `#if 0`), roda a partida interna (HLE, `pico/32x/32x.c`) | igual; com a opção ligada, o cartucho de 32X passa pela tela do TMSS antes, como num console com TMSS (conferido no PC) |

**Veredito da BIOS:** com o patch, o `picodrive_lume` usa a BIOS original no Mega Drive e no
Sega CD; **perde** a BIOS do Master System e do Game Gear, que o Genesis Plus GX usa hoje
quando o arquivo está no cartão. O 32X continua sem BIOS real nos dois casos.

## 2. Som

### O que cada opção faz no código

**`picodrive`** (`platform/libretro/libretro_core_options.h`, `pico/sound/`):

- `picodrive_sound_rate` (16000 a 44100, `native`; padrão **44100**): sem o filtro FM, o YM2612
  é calculado **direto na taxa de saída** (`YM2612Init(clock, PicoIn.sndRate)` em
  `PsndRerate()`): os passos de fase e de envelope são escalados para 44,1 kHz, e o que passa de
  22 kHz volta como *aliasing*. `native` (~53267 Hz NTSC) calcula na taxa do chip e entrega essa
  taxa ao RetroArch, que reamostra.
- `picodrive_fm_filter` (padrão desligado): calcula o FM na taxa nativa e reamostra com um FIR
  polifásico (`YMFM_setup_FIR()`, razão racional perto de 53267/44100) antes de misturar.
- `picodrive_fmchip`: `ym2612` liga a distorção do DAC do Model 1 (*ladder effect*, `ST_DAC`);
  qualquer outro valor é o YM3438. O padrão declarado é `"off"`, que nem está na lista: na
  prática o padrão é **YM3438** (sem a distorção).
- `picodrive_audio_filter` + `picodrive_lowpass_range` (padrão desligado, 60%): passa-baixa de
  um polo na mistura (`mix_reset()`), o filtro do Model 1. O Genesis Plus GX tem o mesmo par.
- `picodrive_smsfm` (padrão desligado): a unidade FM do Master System (YM2413, `emu2413`), com
  FIR para a taxa de saída.
- Fixos no código: o DAC do canal 6 entra como amostra mantida na taxa de saída
  (`PsndRender()`); o PSG é o SN76496 do MAME, sem síntese limitada em banda; o áudio de CD é
  reamostrado de 44,1 kHz pelo vizinho mais próximo quando a saída não é 44,1 kHz.
- O YM2612 é o `fm.c` do MAME 0.216 com o SSG-EG trazido do Genesis Plus
  (`pico/sound/ym2612.c`).

**`genesis_plus_gx`** (`libretro/libretro_core_options.h`, `core/sound/`): o FM sempre na taxa
nativa e o FM, o PSG e o DAC misturados com síntese limitada em banda (`blip_buf`), sem
*aliasing* na reamostragem. `genesis_plus_gx_ym2612`: `mame (ym2612)` (padrão, o da imagem),
`mame (asic ym3438)`, `mame (enhanced ym3438)`, e os **Nuked** `nuked (ym2612)` e
`nuked (ym3438)`, exatos ao ciclo (o build tem `HAVE_YM3438_CORE`); `genesis_plus_gx_ym2413`
`auto`/`enabled`/`disabled` e `genesis_plus_gx_ym2413_core` `mame`/`nuked` para o Master
System; filtro passa-baixa e EQ de três bandas.

### Medida objetiva (PC)

Os dois cores compilados das fontes fixadas, os mesmos 2400 quadros (40 s, sem botões) de
quatro jogos de Mega Drive e do jogo de Master System do conjunto de teste, gravados em WAV com o
`runner` e comparados pelo `spectra.py` com a **referência Genesis Plus GX + Nuked YM2612**.
LSD = distância espectral log, em dB, de 50 Hz a 16 kHz, com o nível igualado (menor = mais
perto da referência); ">12k" = energia acima de 12 kHz relativa ao total (onde aparecem
*aliasing* e chiado; a referência fica em -22 a -28 dB).

| Variante | LSD MD (4 jogos) | >12k contra a referência | Nível | CPU no PC |
|---|---|---|---|---|
| `genesis_plus_gx` padrão (MAME YM2612, o da imagem) | 0,22 a 0,97 dB | igual (0 a -0,4 dB) | -0,2 a -0,3 dB | 1,00 |
| `picodrive` padrão (44,1 kHz, YM3438) | 1,40 a 2,29 dB | **+4,3 a +7,0 dB** | -1,4 a -1,9 dB | 0,73 |
| `picodrive` + `picodrive_fm_filter` | 1,06 a 1,76 dB | +3,1 a +3,3 dB | -1,4 a -1,7 dB | 0,74 |
| `picodrive` `native` + `ym2612` | 1,25 a 1,71 dB | +4,1 a +6,2 dB | -1,2 a -1,6 dB | 0,74 |

- O `picodrive` padrão é o mais longe da referência e tem bem mais energia nos agudos
  (*aliasing* do FM calculado a 44,1 kHz, DAC e PSG sem limite de banda): soa mais "áspero".
- O **filtro FM** é a melhor opção de qualidade do `picodrive`: aproxima o espectro e baixa o
  excesso de agudos para cerca de +3 dB, por ~1% de CPU no PC. Nem com ele o `picodrive` chega ao
  Genesis Plus GX com o MAME padrão.
- **Master System:** o `picodrive` padrão tem um **nível DC de 6% da escala** no PSG (piso dos
  trechos quietos em -34 dBFS, contra silêncio digital no Genesis Plus GX): inaudível parado,
  mas dá estalo ao começar e ao pausar. E o jogo de teste (ocidental) toca no Genesis Plus GX
  padrão a **trilha FM** (a opção `auto` ligou a unidade FM), e no `picodrive` padrão a trilha do
  PSG (a de um Master System ocidental); com `picodrive_smsfm = on` o `picodrive` toca a mesma
  trilha FM (LSD 1,9 dB contra a FM Nuked). Qual trilha é a certa é escolha do usuário.

**Para ouvir (só no PC, fora do git):** `cache/tmp/picodrive-ab/wav/`, um arquivo por jogo e
variante, os mesmos quadros em todos: `mdNN-1-gx-mame-lume-default` (o de hoje),
`mdNN-2-gx-nuked-reference`, `mdNN-3-pd-default`, `mdNN-4-pd-fmfilter`,
`mdNN-5-pd-native-ym2612` (53267 Hz) e `sms01-*`. Sugestão: ouvir em ordem trocada, sem olhar o
nome, primeiro no fone.

**Veredito do som (preliminar):** pelo número, o `picodrive` soa pior que o Genesis Plus GX de
hoje; com o filtro FM a diferença cai para perto de metade. A decisão é do ouvido do usuário,
no fone e no alto-falante do console (protocolo, item 5).

## 3. Custo de CPU (PC, relativo)

Tempo de CPU só do `retro_run` (`runner`, relógio da thread), 3600 quadros com uma sequência
fixa de botões, 3 repetições, mediana por jogo; build x86_64 do Makefile do upstream (`-O3`,
LTO), o mesmo caminho de código C dos consoles (68000 no FAME, Z80 no CZ80; no armv7 e no
aarch64 o Lume também não usa o Cyclone nem o DrZ80). Razão contra o `genesis_plus_gx` padrão,
média geométrica:

| Sistema (jogos) | `picodrive` padrão | `picodrive` + filtro FM | `picodrive` native + ym2612 | outras |
|---|---|---|---|---|
| Mega Drive (10) | **0,73** (0,65 a 0,79) | 0,74 | 0,74 | `genesis_plus_gx` Nuked YM2612: 2,47 |
| Master System (1) | **0,65** | com `picodrive_smsfm`: 0,91 | | Genesis Plus GX com FM Nuked: 2,58 |
| Sega CD (1) | **0,78** | | native: 0,78 | Genesis Plus GX Nuked: 2,36 |

O `picodrive` gasta **cerca de 25% a 35% menos CPU** que o Genesis Plus GX, e as opções de
qualidade de som dele custam ~1%. O x86 não é o A7 nem o A35 (cache, previsão de desvio, o
68000 do Genesis Plus GX é outro): **o número que decide é o clock médio no console** (item 1
do protocolo). Indício anterior, fraco: no GA36 (`docs/tuning/ga36.md`, seção de cores,
2026-12-07) o `picodrive_lume` ficou a 756 MHz de média em dois jogos sem família (pelo plano,
provavelmente o Mega Drive #1 e o 32X #1), contra 816 MHz do `genesis_plus_gx_lume` no Mega
Drive #1.

## 4. Netplay e estados salvos

O modo `pads` do `lume-link` usa o netplay do RetroArch por sincronização de entrada, com
*rollback* (o RetroArch carrega o estado de um quadro passado e refaz os quadros) e um CRC do
estado a cada 600 quadros (`netplay_check_frames`).

- Os dois `.info` do 1.22.2 declaram `savestate_features = "deterministic"`.
- **Replay determinístico (PC, 11 jogos, 600 quadros a partir de um estado):**

  | Teste | `genesis_plus_gx` | `picodrive` |
  |---|---|---|
  | dois replays do mesmo estado: imagens iguais | 11 de 11 | 11 de 11 (estado no quadro 30), 10 de 11 (quadro 900) |
  | dois replays do mesmo estado: estado final igual | **11 de 11** | 4 de 11 |
  | jogo ao vivo contra replay: estado final igual | 3 a 5 de 11 | 1 a 2 de 11 |

  O Genesis Plus GX é exato replay contra replay; o `picodrive` não é, e num jogo a imagem
  diverge. As diferenças do `picodrive` ficam nos contadores de ciclo do 68000 e no estado do
  FM (o FM calculado na taxa de saída descarta o resto da posição a cada `PsndClear()`), e o
  som dele nunca é igual entre dois replays. Num netplay com muitos *rollbacks* (Wi-Fi), o
  `picodrive` tem mais risco de dessincronia visível; o primeiro CRC diferente desliga as
  conferências sem aviso (`docs/LUME-LINK.md`).
- **32 contra 64 bits (GA36 armv7 × R36S aarch64):** no `picodrive` os blocos copiados para o
  estado (`PicoVideo`, `PicoMisc`, `PicoMS`, `mcd_misc`) só têm campos de largura fixa, sem
  ponteiro nem `long`: o estado tem o mesmo formato nos dois. Os dois consoles rodam o mesmo
  caminho C (FAME, CZ80); o dynarec SH-2 só entra no 32X. No Genesis Plus GX não foi conferido
  campo a campo.
- O `PicoReset()` do `picodrive` começa a CPU num ponto aleatório do quadro (`rand()`): os dois
  consoles só ficam iguais depois que o host manda o estado dele ao cliente.
- As opções do core precisam ser iguais nos dois consoles (a taxa do som muda o estado do FM e
  o CRC).
- **Saves de bateria (`.srm`):** os dois guardam os bytes do jogo nos mesmos endereços, mas o
  `picodrive` preenche o resto com `0x00` e grava a SRAM inteira, e o Genesis Plus GX preenche
  com `0xFF` e corta o fim vazio (dois jogos do conjunto: 16384 contra 13260 bytes, 1024 contra
  604). Deve funcionar trocado, **a conferir no console** com um save real antes da troca.
  Estados salvos (`.state`) não passam de um core para o outro.

## 5. Precisão conhecida

- Som: o descrito no item 2 (FM na taxa de saída, DAC e PSG sem limite de banda, CD pelo
  vizinho mais próximo); o YM2612 do `picodrive` é um MAME 0.216 adaptado, o do Genesis Plus GX
  tem as correções do autor e os Nuked opcionais.
- Imagem e tempo: o `picodrive` é o core rápido, com aproximações (o próprio `.info` do 1.22.2:
  "lower accuracy than Genesis Plus GX and BlastEm"); o Genesis Plus GX é o de referência entre
  os dois. A lista de jogos que só rodam certo no Genesis Plus GX não foi levantada sem rede: a
  prova é a da imagem no console (item 3 do protocolo), jogo a jogo do conjunto.
- O renderizador padrão do `picodrive` é o `accurate` (o mais lento e o certo para trocas de
  paleta no meio do quadro); não mudar.

## 6. O patch da BIOS do Mega Drive (`0001`)

`aports/_lume_patches/libretro-picodrive/0001-optional-mega-drive-tmss-boot-rom.patch`, só nos
builds `_lume` (`picodrive_lume`, `picodrive_lto_lume`); o `picodrive` do upstream fica sem
ele. Reaplicável a cada atualização do core (7 arquivos, 173 linhas, `patch -p1` limpo na fonte
fixada).

- Opção `picodrive_bios` (`disabled`/`enabled`, padrão desligado). Ligada, o frontend lê os
  primeiros 2 KB de `bios_MD.bin` (como o Genesis Plus GX; o arquivo do cartão do usuário tem
  16 KB) e o core, ao ligar um cartucho, mapeia a BIOS sobre os primeiros 64 KB do cartucho;
  `$A14101` bit 0 = 1 devolve o cartucho, 0 a BIOS. O registrador de versão passa a 1 (console
  com TMSS). A trava do VDP do TMSS não é emulada.
- O mapeamento fica no `pad0` (sem uso) do bloco `MISC` do estado, agora `tmss`: estados antigos
  carregam com o cartucho, e um estado salvo durante a tela da BIOS volta com ela.
- **Prova no PC** (`tools/core-ab-harness/tmss_check.py`, os 10 jogos de Mega Drive): `off`
  (opção desligada, 1800 quadros com imagem e som idênticos ao core sem o patch), `screen` (a
  tela da BIOS nos quadros 60 e 120 igual à do Genesis Plus GX, e a passagem ao cartucho) e
  `replay` (estado salvo na BIOS refeito até depois da passagem com as mesmas imagens): **10 de
  10**. Um jogo de 32X passa pela tela e liga o 32X normalmente.

## 7. Veredito preliminar

| Critério | Resultado |
|---|---|
| CPU | **a favor do `picodrive`**: 25% a 35% menos no PC; falta o clock no console |
| BIOS original | Mega Drive e Sega CD **sim** (o Mega Drive com o patch 0001); Master System e Game Gear **não** (o Genesis Plus GX usa hoje) |
| Som | **contra**: mais longe da referência e mais áspero; o filtro FM reduz a diferença; decide o ouvido |
| Netplay | **contra**: o Genesis Plus GX é exato replay contra replay, o `picodrive` não |
| Imagem | a provar no console |

Ainda **não está provado que o `picodrive` é melhor**: ganha em CPU, empata na BIOS do Mega
Drive e do Sega CD (com o patch), perde a do Master System e do Game Gear, e perde no som e no
netplay. Se as provas no console confirmarem o ganho de clock e o usuário aceitar o som com o
filtro FM, a troca teria de levar: `picodrive_lume` com `picodrive_fm_filter = on` e
`picodrive_bios = enabled` no `.opt` de fábrica (`config/PicoDrive/PicoDrive.opt`); a decisão do
`picodrive_smsfm`; o Game Gear e o SG-1000 também no `picodrive` (para o pacote do Genesis Plus
GX sair); a entrada `link` (modo `pads`) passada para o `picodrive_lume`; e a conferência dos
saves de bateria. A troca fica na P-149.

## 8. Protocolo no aparelho (para a sessão principal)

Uma janela por console (GA36 e R36S), com o usuário para os itens 3, 5 e 6. Antes: o pacote
`libretro-picodrive-lume` (e o `-lto-lume`, se for medir) compilado com o patch 0001 e enviado;
no Quick Menu do `picodrive_lume`, Opções, aparece "Mega Drive Boot ROM (Restart)". O conjunto
de teste no cartão (`lume dev roms push`) e `bios_MD.bin`, `bios_CD_U.bin`, `bios_CD_E.bin`,
`bios_CD_J.bin` em `/storage/bios`.

1. **Clock para velocidade cheia** (sem o usuário, ~2 h por console):
   `.venv/bin/python tests/device/tuning_ab.py sega-cores --console <console>` (A, B, A por
   jogo: 10 de Mega Drive, 1 de Master System, 1 de Sega CD; `genesis_plus_gx_lume` contra
   `picodrive_lume` e `picodrive`). Lê-se na seção de cores de `docs/tuning/<console>.md` e em
   `out/tuning/<console>-cores.jsonl`: velocidade cheia (≥ 99%) em todos os jogos, falhas de
   áudio não maiores que as do padrão, e o **clock médio** de cada core; o ganho conta acima do
   ruído (piso de 10 MHz). Sem velocidade cheia em algum jogo, o `picodrive` não substitui.
2. **Custo das opções de som** (sem o usuário): no cartão, `picodrive_lume` como core por jogo
   dos jogos 1, 4 e 7 de Mega Drive (opções do jogo, Core); então
   `tuning_ab.py picodrive-sound --console <console>`; desfazer o core por jogo depois. Aceito
   se o filtro FM mantém a velocidade cheia e o clock sobe pouco (o quanto é aceitável decide o
   usuário, regra da bateria primeiro).
3. **Imagem** (usuário, ~10 min por jogo): cada jogo de Mega Drive, o de Master System e o de
   Sega CD, 5 minutos no `picodrive_lume` e depois no `genesis_plus_gx_lume`, nos mesmos
   trechos: efeitos de *raster*, paleta trocada no meio do quadro, sombra e realce, limite de
   *sprites*, tremidas, telas de transição. Qualquer diferença vira linha do estudo (sem nome do
   jogo). Capturas de tela só no PC e apagadas depois.
4. **BIOS** (usuário olha a tela): em `config/PicoDrive/PicoDrive.opt`,
   `picodrive_bios = "enabled"`; um jogo de Mega Drive abre com a tela de licença (~3 s) e
   depois o jogo; salvar estado durante a tela, carregar, e o jogo segue; `Reiniciar` no Quick
   Menu vai direto ao jogo (como o reset de um console). O jogo de Sega CD abre com a BIOS da
   região do disco. Master System e Game Gear: confirmar que o `picodrive` abre sem a tela da
   BIOS (esperado). Desfazer a opção depois, se a troca não for aprovada.
5. **Ouvido** (usuário): antes, os WAV do PC (item 2). No console, o mesmo jogo e trecho no
   `genesis_plus_gx_lume` (hoje), no `picodrive_lume` padrão e com `picodrive_fm_filter = on`,
   no alto-falante e no fone, a 60% de volume; no Master System, com e sem
   `picodrive_smsfm`. Registrar a preferência e se o estalo do nível DC do Master System aparece
   ao pausar.
6. **Netplay** (dois consoles, usuário joga): modo `pads` de um jogo de Mega Drive, 10 minutos
   no `genesis_plus_gx_lume` e depois no `picodrive` (o core com a entrada `link` hoje), pelo
   USB e pela Wi-Fi; olhar as duas telas lado a lado: as posições divergem? Contar os avisos de
   dessincronia do RetroArch no log.
7. **Saves**: um save de bateria (`.srm`) de um jogo que salva, feito no
   `genesis_plus_gx_lume`, aberto no `picodrive_lume` (e o contrário): o progresso aparece?

## 9. Clock no R36S (item 1 do protocolo, 2026-12-29)

Imagem `20261228-223325`, `genesis_plus_gx_lume` (A) contra `picodrive_lume` r6 (B), A,B,A por jogo, 20 s de espera e
40 s medidos, sem botões, saves e estados na RAM. Seis dos dez jogos de Mega Drive (a janela era curta), o de Master System e
o de Sega CD. **Os dois cores ficam em velocidade cheia, sem falha de som, nos oito.** O A é a média das duas rodadas.

| Sistema | Jogo | A, MHz | B, MHz | Diferença | Temperatura A → B, °C |
|---|---|---|---|---|---|
| Mega Drive | #1 | 1217 | 817 | -400 | 60,2 → 56,0 |
| Mega Drive | #2 | 1034 | 801 | -233 | 57,4 → 55,5 |
| Mega Drive | #4 | 827 | 741 | -86 | 55,6 → 54,7 |
| Mega Drive | #5 | 1110 | 831 | -279 | 58,1 → 55,4 |
| Mega Drive | #7 | 1096 | 881 | -215 | 58,1 → 55,9 |
| Mega Drive | #9 | 1135 | 894 | -241 | 58,5 → 55,6 |
| Master System | #1 | 772 | 724 | -48 | 54,6 → 54,1 |
| Sega CD | #1 | 1071 | 829 | -242 | 57,8 → 55,6 |
| **Média** | 8 | **1033** | **815** | **-218 (21%)** | **57,5 → 55,4** |

- O ganho aparece em todos os jogos, sempre acima do ruído (as duas rodadas do A diferem de 4 a 35 MHz).
- É clock e temperatura, **não horas de bateria**: a corrente só se mede com o console fora do carregador.
- O `picodrive_lume` rodou como está hoje: sem o filtro FM e sem a BIOS do Mega Drive. O custo das duas opções no console não
  foi medido.
- Falta o GA36, e faltam os itens 2 a 7. A troca é decisão do usuário; nada mudou no catálogo.
