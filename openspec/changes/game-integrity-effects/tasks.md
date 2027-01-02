# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez), ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO,
MERGE. Nenhum nó TREE.
Outras changes ativas no branch, que dividem esses recursos: `msx-core`, `wonderswan-core`,
`neogeo-pocket-core`, `usb-link-stability`, `tamagotchi-core`, `lume-link`, `release-pipeline`,
`lume-tennis`, `lume-integration`, `launcher-adjustments` e `battery-tracking`.
**Espera externa:** a 3.1 vem depois do build que o usuário vai jogar (MSX, Neo Geo Pocket e WonderSwan) e
não divide a janela com as provas dele.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | AG | opus | 1 |
| 1.2 | 1.1 | — | AG | opus | 2 |
| 2.1 | — | — | AG | sonnet | 1 |
| 2.2 | — | — | AG | opus | 1 |
| 2.3 | 1.1, 2.1 | — | AG | opus | 2 |
| 2.4 | 1.1 | — | AG | opus | 3 |
| 2.5 | 2.2 | — | PR | — | 3 |
| 2.6 | 2.3 | — | PR | — | 3 |
| 2.7 | 2.6 | — | PR | — | 3 |
| 2.9 | 4.1 | — | PR | — | 3 |
| 2.10 | — | GA36, R36S | PR | — | 3 |
| 2.11 | — | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S | PR | — | 3 |
| 2.12 | 2.7 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO | PR | — | 3 |
| 2.13 | 2.8, 2.12 | — | PR | — | 3 |
| 2.14 | 2.12 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO | PR | — | 3 |
| 2.15 | 2.14 | CPU, GA36, R36S | AG | opus | 3 |
| 2.16 | — | CPU | AG | sonnet | 2 |
| 2.17 | 2.4 | CPU, ARCH:aarch64, R36S, USUARIO | AG | opus | 3 |
| 2.18 | 2.17, `controller-profiles` 2.2 | CPU, USUARIO | AG | opus | 3 |
| 2.19 | 2.18 | CPU, USUARIO | AG | opus | 3 |
| 2.20 | — | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, USUARIO | AG | opus | 3 |
| 3.1 | 2.1, 2.2, 2.3 | CPU, ARCH:armv7, ARCH:aarch64, MERGE | PR | — | 3 |
| 3.2 | 3.1 | GA36, R36S | PR | — | 4 |
| 4.1 | 1.1 | USUARIO | PR | — | 2 |
| 3.3 | 2.4, 2.5, 2.6, 2.7, 2.9, 2.10, 2.11, 2.12, 3.2 | CPU, ARCH:armv7, ARCH:aarch64, GA36, R36S, MERGE | PR | — | 5 |
| 4.2 | 3.2, 3.3 | GA36, R36S, USUARIO | PR | — | 6 |

Modelos aprovados pelo usuário em 2026-12-26.

```
1.1 (medição) ─┬─> 2.3 (Mega Drive, Sega CD, 32X) ─┐
               └─> 4.1 (decisão NES e SNES)        ├─> 3.1 (build) ─> 3.2 (prova automática) ─> 4.2 (usuário)
2.1 (Game Gear) ─> 2.3 (mesmo core) ─────────────┤
2.2 (Atari 2600) ──────────────────────────────────┘
```

A 2.4 (piscar de dois em dois quadros) sai da 1.1, corre junto com a 3.1 e a 3.2 e entra no build da 3.3, com a 2.5 (Atari 2600, na sessão principal). A 1.2
só mede; um filtro que ela pedir vira tarefa nova.

Caminho crítico: 1.1 → 2.3 → 3.1 → 3.2 → 3.3 → 4.2.

Ondas:
- 1: 1.1, 2.1 e 2.2 em paralelo (só PC).
- 2: 2.3; a 4.1 pode ser respondida enquanto isso.
- 2 também: 1.2 (modelo aprovado pelo usuário em 2026-12-26).
- 3 a 6: 3.1, 3.2, 3.3 e 4.2, um de cada vez; a 2.4 em paralelo com a 3.1 e a 3.2.

A 2.1 e a 2.3 mexem no mesmo core (`genesis-plus-gx`): patches separados, e a 2.3 parte do resultado da 2.1.

Janelas de aparelho:
- **Sem o usuário, os dois consoles no cabo:** 3.2.
- **Com o usuário:** 4.2. A 4.1 é só a decisão, com fotos no PC.

## 1. Medição

- [x] 1.1 Medidor no PC em `tests/effects/` (D5): alternância entre quadros, pontos alternados na linha e modo de 512 colunas, provado com imagens geradas de resultado conhecido; depois, a medição do NES, do Super Nintendo e do Mega Drive com o conjunto de teste, agregada por sistema em `docs/tuning/screen-effects.md`. Verificação: os testes do medidor passam, o relatório traz a parte dos jogos que usa cada truque e nenhum nome de jogo ou caminho aparece nele.
- [x] 1.2 Procurar o mesmo truque nos outros sistemas (D10): CPS1, CPS2, Neo Geo, PC Engine, Master System e PlayStation, só com os jogos mais prováveis, com o medidor da 1.1; e o inventário, com fontes, dos outros efeitos que dependiam da tela em todos os sistemas da imagem. Verificação: tabela agregada em `docs/tuning/screen-effects.md` e, por sistema, a indicação de filtro ou não.

## 2. Efeitos

- [ ] 2.1 Game Gear (D2): patch do Genesis Plus GX que limita `lcd_filter` ao Game Gear e aceita a mistura de meio a meio, opção de fábrica ligada, texto em inglês, português e espanhol. Verificação: teste em C com cartucho gerado mostra o sprite alternado como a média; Mega Drive e Master System saem iguais ponto a ponto; estado igual com e sem o efeito; testes dos aports passam.
- [ ] 2.2 Atari 2600 (D3): patch do Stella que usa a detecção de alternância no modo `auto` para o cartucho fora da tabela. Verificação: teste com cartuchos gerados, um que alterna (liga) e um que não alterna (imagem igual à do `off`); cartucho da tabela continua ligado desde o início; estado igual; custo medido no PC.
- [ ] 2.3 Mega Drive, Sega CD e 32X (D4): `lume_dither.h` igual no Genesis Plus GX e no PicoDrive, com opção ligada de fábrica e a regra fechada pela 1.1 (7 pontos ou mais, com fase oposta na linha vizinha ou cores próximas). Verificação: teste em C com xadrez, colunas, texto, degradê e borda de tela; ponto fora do padrão não muda; os dois arquivos são idênticos (teste de unidade); estado igual; perfil PGO do `picodrive_lume` conferido; custo por quadro medido no PC, com o pior caso (D8).
- [ ] 2.4 Piscar de dois quadros sim, dois não (D9): Neo Geo Pocket e Color, WonderSwan, Game Gear e MSX, atrás de uma opção que não é a de fábrica. Verificação: teste em C com A A B B gerado sai firme, o que se move não ganha rastro novo, estado igual com e sem; o medidor mostra o que sobra e o rastro antes e depois; custo no PC; fotos para o usuário. **GA36, 2027-01-02:** velocidade cheia e 0 falha de som nos cinco sistemas, com o trabalho de 8% a menos a 2,5% a mais que o valor de hoje; rastro a mais numa animação que troca de pose a cada dois quadros (números em `docs/tuning/screen-effects.md`). **Decisão no mesmo dia (D22):** o `steady` passa a ser o padrão do Game Gear, do Neo Geo Pocket e do WonderSwan; no MSX fica como escolha. O usuário viu a imagem no R36S em 2027-01-02 e aprovou ("ficou ótimo"). **R36S, 2027-01-02:** velocidade cheia e 0 falha de som nos três sistemas que têm o valor de fábrica, com o trabalho de 8% a menos a 6% a mais.
- [ ] 2.5 Atari 2600: objeto que aparece em um de cada três ou quatro quadros (D11): segurar só o ponto que pisca em ciclo, no patch do Stella, com o fósforo em `auto`. Verificação: teste em C com cartucho gerado de quatro objetos alternados sai firme (menor brilho a pelo menos 85% do maior), o que se move não ganha rastro além do `auto` de hoje, `off` igual ao upstream, estado igual; custo medido no PC e velocidade cheia nos dois consoles; fotos para o usuário.
- [ ] 2.6 Mega Drive, Sega CD e 32X: pontilhado ralo do degradê, um ponto em cada quatro (D12), no `lume_dither.h`. Verificação: teste em C com o degradê gerado de passos 1/8, 1/4, 1/2 e 3/4 sai liso em todos; estrelas, letras, texturas e pontos soltos não mudam; os dois arquivos continuam idênticos; estado igual; custo por quadro medido no PC e velocidade cheia nos dois consoles; fotos para o usuário.
- [ ] 2.7 Mega Drive, Sega CD e 32X: água e vidro desenhados em colunas (D13), no `lume_dither.h`. Verificação: teste em C com colunas e malhas sobre fundo liso e sobre fundo que muda sai com metade do desenho, igual a uma referência lenta; letras de até 9 linhas, medidores, grade e textura de madeira não mudam; fora das áreas a imagem é igual ponto a ponto; os dois arquivos idênticos; estado igual; custo por quadro no PC, com o pior caso, e velocidade cheia nos dois consoles; fotos para o usuário.
- [ ] 2.8 Arcade (D14): Neo Geo e CPS2 no `fbalpha2012`, mistura só do ponto que se alterna a cada quadro. Verificação: teste em C (`tests/alternate/`) com sombra alternada sai firme e igual em todos os quadros, o que se move não deixa rastro, o que pisca mais devagar continua a piscar; o core com o patch compila; custo e velocidade cheia nos dois consoles; se custar quadros, fica desligado naquele console.
- [ ] 2.9 NES (D15): rodízio de sprites no `fceumm`, pelo desenho dos sprites e não pela imagem pronta. Verificação: teste em C (`tests/effects/run_nes_sprites.sh`) com o sprite cortado pelo limite firme, o escondido de propósito escondido, o alternado a meio tom sem rastro, o piscar lento igual e o estado igual com e sem; medição no acervo; custo e velocidade cheia nos dois consoles; o usuário confere a imagem.
- [x] 2.10 Game Boy e Color (D16, o usuário, 2026-12-30): `gambatte_mix_frames` passa de `mix` para `lcd_ghosting` de fábrica, uma vez por cartão e sem passar por cima da escolha do jogador. Verificação: testes dos padrões de fábrica passam; piscar e rastro de cada valor medidos no PC; velocidade e som nos dois consoles não pioram em relação ao `mix`. **Feito em 2026-12-30:** PC medido; R36S a 99% nos dois sistemas, sem falha de som, igual ao `mix`; GA36 medido (Game Boy a 100,5% sem falha de som; num jogo de Color, 98% e umas 40 falhas de som com os três valores, o `mix` incluído, tarefa 7.16 da `emulator-code-tuning`) e a regra dos cartões provada nele com cópias em RAM.
- [ ] 2.11 Game Boy Color e GBA (D17, o usuário, 2026-12-31): opção de cores suaves de quatro valores no `gambatte_lume` e no `gpsp_lume`, `light` de fábrica, uma vez por cartão. Verificação: cada cor igual à conta de referência; desligada, imagem, som e estado iguais aos do pacote de hoje; Game Boy comum igual ao de hoje com ela ligada; custo no GBA medido nos dois consoles (leve, pesado, 2D e 3D) antes de virar padrão numa imagem; o usuário confere a imagem. **Feito no PC em 2026-12-31:** cada cor igual à conta nos três níveis; armv7 e aarch64, 6 jogos de GBA, 6 de Color e 4 de Game Boy: desligada, imagem e som como hoje; ligada, cada ponto igual à conta e som igual; Game Boy comum igual. Os estados são iguais, fora o relógio do cartucho e 8 bytes da paleta que o Gambatte já grava sem valor definido. **R36S, GBA com a mistura ligada, 4 jogos** (core sozinho a 1296 MHz): +0,27 a +0,35 ms por quadro de 16,7 ms; a tabela leva 42 ms ao abrir o jogo (91 ms a 600 MHz). O conjunto não tem jogo de GBA com polígonos; o mais perto foi uma pista em perspectiva. **Jogo aberto pelo launcher, clock do governador, desligado x `light`, 2026-12-31:** R36S, GBA e Color, 40 s em A,B,B,A: 59,2 fps e 0 falha de som nos dois casos, clock médio 866 e 854 MHz no GBA, 1011 e 1027 no Color; GA36, GBA numa pista em movimento, 22 s: 59,9 a 60,0 fps, 0 falha, 1344 MHz nos dois; Color no GA36 só numa abertura de 12 s com ela ligada: 60,0 fps, 0 falha. `light` de fábrica aprovado para a imagem pela coordenadora. O usuário aprovou a imagem em 2027-01-01 (4.2). **Falta:** a conferência na imagem instalada e o Color em A/B no GA36.
- [ ] 2.12 Mega Drive, Sega CD e 32X (D18, o usuário, 2026-12-31): degradê sem faixa horizontal e valor `full` na opção, no `lume_dither.h`. Verificação: teste em C igual à referência lenta (degradê sem faixa; letra, tijolo e grade iguais), imagem e estado certos nos dois cores; custo e velocidade cheia, sem falha de som a mais, nos dois consoles; o usuário escolhe metade ou inteira. **Feito no PC em 2026-12-31:** testes sem falha. **Nos consoles no mesmo dia,** jogo aberto pelo launcher numa cena em movimento, instalado x metade x inteira (A,B,C,C,B,A): Mega Drive e 32X na velocidade cheia nos três casos, 0 falha de som; o Mega Drive pede mais clock (GA36 912 para ~1020 MHz; R36S ~1120 para ~1228 MHz), igual para metade e inteira. Metade fica de fábrica até a escolha do usuário. **O custo, no mesmo dia:** numa thread só não passou na régua da coordenadora (p99 do jogo mais pesado + pior cena até 14 ms), e a imagem de hoje saiu com o filtro anterior. Em faixas, com duas threads ajudando, a pior cena no R36S custa menos que a do anterior (3,8 x 4,6 ms, Mega Drive e 32X) e passa na régua; imagem igual ponto a ponto, volta de estado igual com as threads ligadas (PC). Números em `docs/tuning/screen-effects.md`. **Cores treinados, nos dois consoles:** pior cena mais barata que a do anterior também no GA36 (3,6 x 4,8 ms); velocidade cheia, 0 falha de som e clock igual ou menor em 24 aberturas (Mega Drive e um 32X pesado); o uso somado dos núcleos sobe ~20% no Mega Drive. **Partida entre os consoles:** cinco de 60 s, 0 perdas de sincronia, e o filtro não muda as falhas de som. A coordenadora aprovou para a imagem. **Falta:** baixar o uso somado nas cenas leves, um Mega Drive sem malha, a bateria fora do carregador, Sega CD num console, e a escolha.
- [ ] 2.13 Mega Drive, Sega CD e 32X: rodar no PC a mistura seletiva da 2.8 nas cenas gravadas em que sombra, clarão e fumaça piscam e nas de fundo que treme. Verificação: contagem de pontos juntados nos dois grupos; se pegar os efeitos sem tocar no fundo, vira proposta; senão, fecha com o número.
- [ ] 2.14 Mega Drive, Sega CD e 32X: o melhor do cabo e do tubo em toda a imagem (D19, o usuário, 2027-01-01). Primeiro achar por que as linhas da tela de abertura relatada continuam: a metade da D12 ou uma regra que não as reconhece. Depois os candidatos A, B e C no PC. Verificação: fotos no tamanho real da tela e ampliadas, em cenas de abertura, água, degradê, sombra, letras finas e barras de vida, para o usuário escolher; letra e contorno sem perda de brilho; sem cor falsa nas bordas; estado igual; pior cena dentro da régua de custo da 2.12; só então código nos dois cores, e velocidade cheia sem falha de som a mais nos dois consoles. **Feito no PC em 2027-01-02:** causa achada (grupos curtos, não a metade), regra nova nos dois cores, letra e medidor intactos nas cenas vistas; a cor espalhada ficou para a próxima change. **Medido nos dois consoles em 2027-01-02**, com o perfil treinado: velocidade a menos de 1 ponto do core instalado nos 3 s mais lentos e nenhuma falha de som, na cena mais pesada de Mega Drive e em dois jogos de 32X ou mais por console. O 32X do GA36 passa do limite de tempo e sai desligado de fábrica ali (`screen-effects.md`). **Falta:** Sega CD num console e o usuário conferir a imagem. **Para a próxima change:** filtro mais barato para o 32X no GA36.
- [ ] 2.15 O filtro escolhido na 2.14 nos outros sistemas da D20: Master System, PlayStation, Saturn, PC Engine, NES, Neo Geo, CPS-2 e CPS-1, um de cada vez, do mais barato ao mais caro. Verificação: fotos do antes e do depois por sistema, com letra fina e contorno sem perda; estado igual; velocidade cheia nos dois consoles; o sistema que não mostrar ganho, ou custar quadros, fica fora com o número no `screen-effects.md`. **Em 2027-01-02:** Master System no código (um jogo só visto, velocidade não medida nos consoles); PC Engine, NES e PlayStation fora, com os números. Saturn na próxima change. **Placas (2027-01-02):** Neo Geo e CPS-2 com o filtro (patch 0015 do `libretro-fbalpha2012`), CPS-1 fora porque perde janelas e grades; provado no PC; nos consoles o Neo Geo passou dos 14 ms (16,3 no GA36 e 14,1 no R36S) e o CPS-2 só no GA36 (15,4; no R36S, 12,1), então a opção sai desligada nos dois e fica como escolha do jogador; falta o olho do usuário. Para a próxima change: filtro mais barato, ou um padrão por placa. **Limites conhecidos do filtro (`lume_dither.h` congelado nesta imagem), para a próxima change:** letra fina sobre caixa de texto em malha perde uma coluna (a perna do meio de um "m", CPS-2), porque a área de `lume_columns_grow` sai da malha e entra na letra; a malha encostada na letra não junta; coluna canelada ganha dentes. Ideia, não testada: a área de malha crescer só por picos de malha.
- [ ] 2.16 Bordas que a TV escondia (D21): NES, Master System, PC Engine, Neo Geo e, se for sem custo, Nintendo 64, ligadas de fábrica uma vez por cartão sem passar por cima da escolha do jogador. Verificação: fotos do antes e do depois de vários jogos por sistema, sem texto nem medidor cortado; imagem em 4:3; estado igual; testes dos padrões de fábrica passam. **Feito no PC em 2027-01-01:** NES (8 colunas só à direita, decisão da coordenadora), Master System, PC Engine e Neo Geo prontos e provados: sem texto nem medidor cortado, imagem cortada igual ao miolo da inteira, estado igual, testes dos padrões de fábrica passam; Nintendo 64 fora (o Glide64 não tem a opção). O formato do ponto fica o de antes: só o Neo Geo sai em 4:3 (NES 1,265, Master System 1,476, PC Engine 1,257). **Falta** construir (`libretro-fbalpha2012-lume`, `lume-retroarch-cfg`), conferir nos consoles e o usuário ver a imagem.
- [ ] 2.17 Rastro mais longo nos portáteis (D22, o usuário, 2027-01-01): valor `ghost` no Genesis Plus GX (só Game Gear), no Beetle NeoPop e no Beetle WonderSwan. Verificação: cada ponto igual à conta de referência; save state e som iguais com e sem; quadro pulado como nos outros valores; custo no PC; o usuário vê no aparelho.
- [ ] 2.18 Linha "Tipo de tela" nas opções do sistema e do jogo (D22). Verificação: testes do catálogo e das três camadas passam; sem escolha, nada é mandado; telas medidas em 640x480 no teste de régua; o valor herdado é o de fábrica, "Transp. firme". **Feito no PC em 2027-01-02:** o catálogo, as três camadas, a linha e o envio na abertura. Os `.opt` de fábrica e a ordem do catálogo estão juntos no `wt/handheld-blend`. O usuário viu a imagem no R36S em 2027-01-02 e aprovou ("ficou ótimo").
- [ ] 2.19 Linha "Linhas da tela" no launcher (D23). Verificação: aparece em todo sistema do RetroArch e em nenhum outro; desligada de fábrica e sem mandar nada; ligada, `lume_lines` com o valor escolhido, também na partida sem o jogo; régua em 640x480 nos três idiomas. **Feito no PC em 2027-01-02.** O desenho é o patch 0047 do RetroArch (2.20, D24). **Falta** o usuário ver no aparelho.

- [ ] 2.20 Linhas escuras por escolha do usuário (D24, o usuário, 2027-01-02): patch 0047 do RetroArch, chave `lume_lines` (`rows`, `cols` ou `grid`, pelas linhas e colunas do aparelho original), desligada de fábrica; a linha no launcher é de outra sessão. Dependências: o build dos dois consoles pela coordenadora, `GA36` e `R36S` para a medida, `USUARIO` para ver. Verificação: no PC, desligada é igual ponto a ponto ao RetroArch sem o patch, e ligada toda linha do jogo perde a mesma luz, com e sem borda e nada sobre o menu; nos consoles, mesma velocidade e mesmas falhas de som com ela ligada e desligada, em `gl` e em `vulkan`; o usuário aprova a imagem.
  - **Feito no PC em 2027-01-02** (`tests/unit/test_retroarch_lines.py` e o RetroArch inteiro, sem tela, em `tests/retroarch/lines.py`): sem a chave, vazia ou com valor desconhecido, 120 imagens de mesa e 60 de portátil, ponto a ponto, iguais às do RetroArch sem o patch; ligada, a perda de luz de cada linha do jogo varia menos de 1 ponto percentual em 224, 240, 200 e 192 linhas; a borda e a grade juntas, cada uma no seu lugar; nada sobre o menu; a imagem das linhas é feita uma vez por jogo. Só no driver `gl`, com o Mesa do PC. Os pacotes 1.22.2-r149 do RetroArch compilam para aarch64 e armv7.
  - **Força:** a força (26/32) ele já aprovou no R36S, num teste feito no core do Game Gear (2027-01-02). Se o `vulkan` desenhar errado, com ele não se desenha nada, e isso fica escrito aqui e no `docs/CATALOG.md` (coordenadora, 2027-01-02).
  - **Medida preparada em 2027-01-02, nenhum console usado:** a sequência, as chaves e os arquivos foram conferidos no PC com um console de mentira. Cada rodada parte do mesmo state, mede 900 quadros, e tira uma foto no mesmo quadro, com e sem a grade, e outra com o menu do Fn aberto (`--fn-menu`, novo). O PC não tem driver Vulkan nos containers: a primeira vez do `vulkan` é no R36S.
    - `gl`, nos dois consoles: `.venv/bin/python tests/device/driver_ab.py --console r36s --tools <ferramentas do console> --lib A=image --lib B=image --bin A=<retroarch novo> --bin B=<retroarch novo> --set A:lume_lines= --set B:lume_lines=grid --runs A,B,B,A --watch --state --from-frame 600 --to-frame 1500 --settle 300 --cool 60 --shots <pasta em cache/> --fn-menu --systems gba snes n64`.
    - `vulkan`, só no R36S: o mesmo com `--set A:video_driver=vulkan --set A:video_context_driver=khr_display`, os dois também para o `B`, `--runs A,B` e `--systems gba psx` (o core do N64 pede `gl`).
  - **Medido no R36S em 2027-01-02** (04:22 a 04:52, pacote 1.22.2-r149 em RAM sobre a imagem, sem a grade e com ela, A,B,B,A, do mesmo state):

    | `gl` | Velocidade | Linha de execução do emulador | GPU, fragmentos por quadro | Períodos de som curtos |
    |---|---|---|---|---|
    | GBA, com borda | 99,2% e 99,2% | -0,3% | 1,5 e 4,4 ms, a 200 MHz | 0 e 0 |
    | SNES | 98,6% e 98,7% | +0,7% | 1,2 e 4,5 ms, a 200 MHz | 0 e 0 |
    | N64, jogo pesado | 98,3% e 98,1% | +3,1% | 3,8 ms a 215 MHz e 4,7 ms a 320 MHz | 2 e 3 sem; 3 e 5 com |

    O custo é quase todo da GPU: 3 ms por quadro a 200 MHz, e no N64 o clock dela sobe. A bateria não foi medida. Imagem: no GBA, 160 linhas e 240 colunas, nada mudado fora do jogo, em `gl` e em `vulkan`; no PlayStation em `gl`, a grade de 320x240 certa. No SNES e no N64 a foto é escura demais para contar as linhas. O menu do Fn abre por cima sem linhas nele, nos dois drivers.
  - **PlayStation em `vulkan`:** o RetroArch fecha sozinho na abertura em parte das vezes (falha de segmentação), também com o pacote da imagem (r146) e sem a chave: não vem das linhas. A grade não foi vista nesse par. O padrão do R36S é `gl`.
  - **Medido no GA36 em 2027-01-02** (05:22 a 06:08, imagem `20270102-045347`, o RetroArch instalado nas duas, `gl`, sem nada e com a grade, A,B,B,A do mesmo state; o N64 é por posição na lista):

    | Jogo | Velocidade | Linha de execução do emulador | GPU (pp) por quadro | Períodos de som curtos em 15 s |
    |---|---|---|---|---|
    | GBA, com borda | igual | +1,0% | 2,0 e 4,0 ms | 0 e 0 |
    | SNES | igual | +0,3% | 1,4 e 4,1 ms | 0 e 0 |
    | SNES, só `rows` | igual | +0,4% | 1,4 e 3,9 ms | 0 e 0 |
    | PlayStation | igual | -1,0% | 1,7 e 2,0 ms | 0 e 0 |
    | Saturn | 94,4% e 94,4% | +1,7% | 1,5 e 4,0 ms | 71 e 69: já falhava sem a grade |
    | N64, posição 1 | igual | +0,9% | 3,6 e 5,1 ms | 0 e 0 |
    | N64, posição 2 | -0,1% | +2,9% | 3,4 e 5,2 ms | 0 e 0 |
    | N64, posição 4 | igual | +5,7% | 4,3 e 5,8 ms | 4 e 4 |
    | **N64, posição 3, o mais pesado** | -0,2% | +1,7% | 4,5 e 6,7 ms | **0 em todas as 5 sem nada; 2 a 7 em todas as 5 com a grade** |
    | o mesmo, só `rows` | igual | +0,5% | 4,5 e 6,1 ms | 0 e 1 |

    A velocidade se mantém. Num N64 pesado, a grade faz o som falhar de vez em quando, e só as linhas quase não (só duas rodadas). No PlayStation a GPU quase não subiu: as linhas não apareceram em toda a parte medida. Imagem certa em todos os pontos claros: GBA (160 linhas e 240 colunas), SNES (`grid` e `rows`) e N64. O menu do Fn abre sem linhas nele.
  - **O som do N64 pesado no R36S, 2027-01-02** (06:10 a 06:23, a mesma imagem, N64 na posição 3, 13 rodadas do mesmo state): períodos curtos em 15 s sem nada 1, 1, 2, 4, 1; com a grade 3, 4, 2, 3, 2; só `rows` 7, 2, 2. Com as quatro rodadas da madrugada, a média é 2,0 sem nada e 3,1 com a grade. O jogo já falha sem as linhas, e a grade soma no máximo perto de uma falha em 15 s; a diferença é pequena demais para ter certeza (o acaso daria uma igual em 6% dos casos; no GA36, 0,4%). `rows` não foi melhor que a grade. A velocidade (98,2%) e o clock do processador ficam iguais, a linha de execução sobe 1,9%, e o clock da GPU sobe de 215 para 320 MHz com qualquer uma das duas.
  - **Falta:** o usuário ver nos dois consoles, e ouvir um N64 pesado com a grade no GA36.
  - **Para a próxima change:** um aviso na linha do launcher quando a escolha não mostra nada naquele sistema ou jogo (arcade em pé, colunas nos CPS); nesta imagem fica só a lista do `docs/CATALOG.md` (coordenadora, 2027-01-02).

## 3. Build e prova

- [ ] 3.1 Merge e build dos dois consoles, com `docs/CATALOG.md` atualizado. Verificação: build sem erro, suíte de unidade inteira passa e os cores abrem nas duas arquiteturas.
- [ ] 3.2 Prova automática curta nos dois consoles, só com os jogos mais exigentes de cada sistema (D8): Game Gear, Neo Geo Pocket Color, WonderSwan, MSX, ColecoVision, Atari 2600, Mega Drive, Sega CD, 32X, Neo Geo e CPS2 com o efeito ligado e desligado. Verificação: velocidade cheia e os mesmos quadros desenhados nos dois casos, sem falha de som a mais, clock médio anotado em `docs/tuning/`; Atari no GA36 medido primeiro.
- [ ] 3.3 Merge da 2.4, build e a mesma prova da 3.2 nos sistemas dela. Verificação: velocidade cheia com o efeito novo nos dois consoles; se custar quadros, fica desligado e o usuário é avisado. **2027-01-02:** os padrões de fábrica (`steady`) e a regra dos cartões antigos estão prontos no branch `wt/handheld-blend`, com o `wt/screen-type` dentro. **GA36, 2027-01-02, `ghost`:** velocidade cheia e 0 falha de som, mas o clock do WonderSwan sobe 31% numa cena com estrelas andando, e nenhuma cena rolava a tela inteira. Ele ficou como escolha, não de fábrica. **R36S, 2027-01-02, `steady`:** velocidade cheia e 0 falha de som em seis cenas, com os cores novos montados da RAM. **Falta** a mesma conferência com a imagem instalada.

## 4. Usuário

- [x] 4.1 Decisão do NES e do Super Nintendo (D6) com o número da 1.1 e fotos do antes e do depois. Verificação: a resposta fica no `design.md`; se for sim, as tarefas de implementação entram neste arquivo antes da 3.1.
- [x] 4.2 O usuário confere a imagem nos dois consoles, escolhe a mistura do Game Gear e aprova ou desliga cada efeito. Verificação: as escolhas estão nas opções de fábrica e as fotos com jogos foram apagadas. **Feito em 2027-01-01** (o usuário: "filtros de imagem em todos os consoles me parece funcionar muito bem, não identifiquei nenhum problema, marque como aprovado ou testado"): todos os efeitos aprovados como estão de fábrica, a mistura do Game Gear e as cores suaves do Color e do GBA incluídas. O que ele ainda quer melhorar no Mega Drive é a 2.14. **Antes, em parte** (o usuário, 2026-12-28: "testei todos os cores, e todos estão funcionando muito bem, inclusive os tamagotchi, pode aprovar os testes manuais desses consoles"): os cores aprovados com os efeitos ligados; falta a palavra dele sobre a mistura do Game Gear e cada efeito.
