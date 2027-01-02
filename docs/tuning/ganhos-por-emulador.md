# Ganhos por emulador: o que levar para uma versão nova

Este guia serve para o dia em que um emulador for atualizado. Para cada um, diz o que o Lume mudou, quanto isso rendeu,
como conferir na versão nova e o que já foi tentado sem ganho. Estado de 2026-12-31.

- O porquê e os detalhes de cada mudança estão no **cabeçalho do próprio patch**. Aqui fica o resumo.
- As medidas completas estão em [`codigo-emuladores.md`](codigo-emuladores.md), [`ga36.md`](ga36.md) e [`r36s.md`](r36s.md).
- "Não medido" quer dizer que não há número só daquele patch. Os jogos são números, nunca nomes.
- O teste `tests/unit/test_gains_doc.py` falha se um patch entrar ou sair sem passar por este guia.

## Como atualizar um emulador

1. **Fixar a versão nova** no `APKBUILD` (só versão estável; core sem lançamento, um commit). Guardar o pacote antigo: ele
   é o lado A de todas as comparações.
2. **Aplicar os patches na ordem dos números.** Para cada um que não aplicar, ler o cabeçalho e escolher:
   - o upstream já resolveu: provar com o teste da linha e apagar o patch;
   - o código só mudou de lugar: refazer o patch com o mesmo comportamento;
   - o código foi reescrito: medir primeiro se o problema ainda existe. O ganho antigo não vale por si só.
3. **Regenerar as variantes** com `.venv/bin/lume cores-lume` (cores de `aports/_lume_patches/`).
4. **Provar no PC que o jogo é o mesmo,** antes de medir velocidade: imagem, som e estado quadro a quadro
   (`tools/core-ab-harness/`, e `tests/yabause/` para o Saturn). Se a versão nova muda a emulação de propósito, a comparação
   certa é versão nova sem os patches contra versão nova com eles.
5. **Olhar a imagem.** Comparar com o core antigo não acha um defeito que os dois têm.
6. **Abrir os save states antigos** e conferir os saves. Se o formato mudou, o usuário precisa saber antes da troca.
7. **Treinar o perfil (PGO) de novo** onde houver um. Um perfil de outra versão não serve. Receita e armadilhas em
   [`../BUILD.md`](../BUILD.md); a prova é `lume profile-check` no log do pacote. Treinar por último, com todos os patches.
8. **Medir nos dois consoles** em ordem A, B, B, A, a partir do mesmo save state, começando a 58 °C ou menos, com jogos leves
   e pesados, 2D e 3D. Nenhum jogo pode piorar.
9. **Partidas entre consoles:** se o estado ou o que o jogo vê mudou, subir o `display_version` do core em `INFO_OVERRIDES`
   (`src/lume_tool/cores_lume.py`), atualizar `LINK_PATCHES` em `tests/unit/test_cores_lume.py` e instalar **os dois consoles
   juntos**. Versões diferentes não jogam entre si.

### O que se aprendeu e vale para qualquer emulador

- **Achar a thread que limita antes de mexer.** No Saturn do GA36 é a principal; no N64 era o driver; no PSP do R36S era a GPU
  e hoje é a CPU. Otimizar outra thread não aparece no jogo.
- **Dividir o trabalho rende mais que cortar contas:** o maior ganho do N64 foi pôr o OpenGL em outra thread.
- **Bytes copiados não são tempo.** Tirar uma cópia da cache já deu empate (PSP, 0021).
- **`memcpy` do Alpine tem testes embutidos** (*fortify*). Num laço muito quente com tamanho fixo, eles pesam.
- **Desvio indireto único no recompilador é caro** no Cortex-A7 e no A35: vale um cache pequeno na frente da busca de blocos.
- **Ler memória da GPU com a CPU é lento** nos dois consoles. Montar em memória comum e enviar.
- **Overclock não resolveu** o Saturn no GA36: ele esquenta e baixa o clock sozinho.
- **Conferir o console parado antes de medir.** Processos esquecidos de um teste já estragaram uma noite de medidas.

## Onde cada sistema está

100% é a velocidade do aparelho original. A tela do R36S faz 59,02 Hz e a do GA36, 55,13 Hz: um jogo de 60 Hz no R36S segue a
tela e marca perto de 98,4%, que é a velocidade cheia ali.

| Sistema | GA36 | R36S |
|---|---|---|
| Saturn, luta 3D | 92% | 81% |
| Saturn, corrida 3D | 96% | 98 a 99% |
| Saturn, tiro 3D | 96% | 98% |
| Saturn, filme | 91% | 100% |
| Saturn, 2D (50 Hz) | 100% | 100% |
| N64, jogos 1 a 4 | 98 a 100% | cheia (97,0 a 98,5%) |
| PSP, futebol pesado | 29,5 a 29,7 de 30 imagens/s | 30 de 30 |
| PSP, mundo aberto | 87% da velocidade, cerca de 8 imagens/s | cerca de 25 de 30 andando, pior segundo de 12 a 22 |
| SNES, com e sem Super FX | 100% | cheia |
| Mega Drive, 32X | 100% | cheia |
| PS1, Game Boy | 100% | cheia |
| Atari 2600 | 100% | cheia |
| Arcade, placa M92 | 100% | sem medida no core que abre o jogo |
| Arcade, placa deco32 | 100%, falha de som em 6 de 40 s | 100%, sem falha |

## Sega Saturn no GA36: `libretro-yabause`

Commit `80f30ebb`, OpenGL não usado: tudo na CPU. PGO armv7 com perfil próprio, contas exatas (`FASTMATH=0`,
`-ffp-contract=off`). O core original não tinha velocidade para jogar: sem as threads, a abertura do jogo 1 ficava em 18,9%.

**Patches em `aports/libretro-yabause`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | recompilador ARM dos dois SH-2 | sem ele não há velocidade para jogar |
| 0002 | `libchdr` atual | abre `.chd` com zstd e flac |
| 0003 | VDP1 e VDP2 em threads de vídeo | com a 0004: 18,9 → 45,6% na abertura |
| 0004 | som (68000 e SCSP) em outra thread | junto com a 0003 |
| 0005 | save states completos | carregar segue igual ao jogo original |
| 0006 | discos europeus a 50 Hz | velocidade certa |
| 0007 | faixas de áudio do CD | som que faltava |
| 0008 | recusa disco estragado com aviso | antes, tela preta |
| 0009 | pulo de desenho de fábrica | 46 → 97% na abertura |
| 0010 | botões pela posição | conforto |
| 0011 | VDP1 desenha na troca de quadro | imagem certa |
| 0012 | linhas rápidas do VDP1 | menos CPU no desenho; não medido sozinho |
| 0013 | quadro pulado mantém o VDP1 | imagem certa com o pulo |
| 0014 | registradores de linha do campo novo | acaba com o piscar |
| 0015 | copia só a memória de vídeo escrita | menos cópia; não medido sozinho |
| 0016 | passa por cima dos laços de espera | menos CPU; não medido sozinho |
| 0017 | aproveita imagens atrasadas | mais imagens novas; não medido sozinho |
| 0018 | camadas do VDP2 por células | menos CPU no desenho; não medido sozinho |
| 0019 | devolve os blocos do CD num reset | tira um travamento ao apertar Start |
| 0020 | pulo volta ao normal depois do avanço rápido | defeito |
| 0021 | MAC lê a RAM direto | luta 74 → 81%; corrida +1,4 ponto |
| 0022 | acorda o som a cada duas linhas | luta: cerca de +3 pontos |
| 0023 | pula células escondidas ou cortadas | com 0024 e 0025: +27% de imagens novas na luta |
| 0024 | camadas com zoom por células | junto com a 0023 |
| 0025 | linhas rápidas em 8 bits | junto com a 0023 |
| 0026 | atraso pequeno não é esquecido | 2D 96,6 → 99,7%, corrida 93,1 → 96,2%, tiro 92,8 → 96,3%; silêncios no 2D de 6,3 para 0,5/s |
| 0027 | o segundo SH-2 acha seus blocos | luta 85,1 → 91,9% |

- **Dependências:** 0017, 0018, 0023 e 0024 mexem no mesmo código de desenho, em sequência. 0009, 0013, 0017, 0020 e 0026
  formam a regra do pulo: levar juntos.
- **O perfil** sozinho rendeu uns 5 pontos na corrida (86,9 → 92%).
- **Fora do core, e necessário:** RetroArch 0038 com `LUME_FRAME_DMABUF=1` (luta 81,8 → 90,1%).
- **Conferir:** `tests/yabause/compare.py` em vários discos (imagem, som e RAM), depois `tests/device/saturn_ab.py`.
- **Tentado, sem entrar** (patches em `openspec/changes/saturn-emulator/`): espera mais barata; menos trabalho por fatia (luta
  +0,6 e filme +1,2, mas tiro -0,2); turnos curtos do som (luta +3, tiro pior); afinidade de núcleos (perde imagens); escravo
  em outro núcleo (ganho pequeno para o risco); overclock.
- **Por terminar**, no branch `wt/saturn-tuning`: `proposed-later-wait.patch`, tiro 96,07 → 97,98% e silêncios de 4,3 para
  2,4/s, com as outras cenas ainda sem veredito; transparência da malha (`proposed-mesh-transparency.patch`), que hoje custa
  0,65 ponto na corrida.

## Sega Saturn no R36S: `yabasanshiro-standalone`

Versão 1.6.4, commit `381d4ad9`, desenho na GPU. PGO aarch64, treinado no console porque a imagem precisa da GPU dele.

**Patches em `aports/yabasanshiro-standalone`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | compila sem rede, com as bibliotecas do sistema | `.chd` com zstd |
| 0002 | sem RetroAchievements | menos código, rede e uma thread |
| 0003 | musl e Mesa | sem ele não abre |
| 0004 | chaves de medição, desligadas | é o que permite medir; levar cedo |
| 0005 | diz o erro do disco | antes, tela preta |
| 0006 | leitura do ponto já desenhado no Mesa | sem ele os shaders não compilam |
| 0007 | posições de save state do Lume | integração |
| 0008 | som 12 dB mais alto, com limitador | jogos quase mudos no alto-falante |
| 0009 | discos europeus a 50 Hz | corriam 20% rápido demais |
| 0010 | programa do DSP de som decodificado uma vez | menos CPU no som; não medido sozinho |
| 0011 | texturas montadas em memória comum | era metade do tempo da thread de vídeo em 3D |
| 0012 | imagem suavizada só na cópia para a tela | aparência |
| 0013 | SH-2 lê a RAM sem chamar função | menos CPU; não medido sozinho |
| 0014 | um save nunca é gravado por cima de outro | perda de saves |
| 0015 | controle e perfil de botões do Lume; no controle 3D, L e R movem o gatilho | integração; os gatilhos ficavam no meio do curso |

- **Threads de som e vídeo:** 37,9 → 76,8% na abertura. **Pulo de desenho:** 78,1 → 97,6%. **Perfil:** luta 79,6 → 80,9%.
- **O limite da luta é também calor:** chega a 80 °C em menos de um minuto a 1296 MHz.
- **Prioridade numa troca:** 0014 (saves) e 0009 antes de qualquer ganho de velocidade.
- **Tentado, sem entrar:** GPU a 520 MHz (sem efeito), clock variável, teto fixo de clock (luta perde de 2 a 9 pontos).

## PSP: `ppsspp-standalone`

Versão 1.20.4. O R36S desenha por Vulkan (PanVK) e o GA36 por OpenGL ES 2 (lima). PGO só no armv7.

**Patches em `aports/ppsspp-standalone`:**

| Patch | Console | O que faz | Ganho ou defeito resolvido |
|---|---|---|---|
| 0001 | GA36 | alfa opaco antes de mostrar | tela escura ou preta |
| 0002 | os dois | posições de save state do Lume | integração |
| 0003 | os dois | borda nas barras pretas | aparência |
| 0004 | R36S | desenha sem índices no PanVK | jogo 1: 5,8 → 13,3 quadros/s; jogo 2: 3,8 → 7,8 |
| 0005 | GA36 | índices na memória do programa | jogo 1: 5,2 → 6,0 |
| 0006 | GA36 | trabalhos mais curtos para o lima | jogo 1: 6,0 → 7,6 |
| 0007 | R36S | matrizes em push constants | jogo 1: 13,3 → 15,3; jogo 2 igual |
| 0008 | R36S | um command buffer por passada | jogo 2: 8,1 → 10,5; jogo 1 igual |
| 0009 | os dois | som depois de uma queda | o jogo seguinte abria mudo |
| 0010 | os dois | reusa a memória das listas de comandos | com 0011: R36S 25,6 → 28,4 quadros/s no mundo aberto, personagem parado numa parede; GA36 28,8 → 30,2 numa cena de futebol |
| 0011 | GA36 | decodificador de vértices todo em NEON | junto com a 0010 |
| 0012 | os dois | cada bloco faz o próprio salto | com 0013: R36S 33,1 → 32,4 ms; GA36 sem ganho |
| 0013 | os dois | `vslt` e `vsge` compilados | junto com a 0012 |
| 0014 | os dois | pede a memória antes de usar | R36S 32,8 → 30,8 ms; GA36 sem ganho |
| 0016 | GA36 | opção para as flags do perfil | -4,6% e -1,7% de emulação |
| 0017 | GA36 | reusa a matriz dos ossos | -2,7% no jogo 1; por vértice, de -16 a -53% |
| 0018 | os dois | objetos da GPU na thread do emulador | quedas ao abrir (no PC, 13 de 24 → 0 de 24) |
| 0019 | R36S | a 0017 em 64 bits | -2,2% e -1,4% |
| 0020 | os dois | descarta desenhos fora da tela | GA36: segundos lentos de 10 para 3 em 51; R36S: -2,7% |
| 0022 | os dois | só pula com meio quadro de atraso | R36S 26,8 → 29,6 imagens/s parado numa parede, andando não medido; GA36 28,7 → 29,6 |

- **0004 a 0008 contornam o driver.** Numa versão nova do Mesa, medir de novo sem cada um: podem ter ficado desnecessários.
  A 0006 já perdeu parte do motivo com o `lume-gpu-0004`, e foi mantida depois de uma contagem.
- **0010 a 0014, 0017, 0019 e 0020** valem para qualquer driver.
- **Conferir a imagem, não só os quadros:** uma opção que acelerava já deixou a tela preta.
- **Tentado, sem entrar:** ligação direta de blocos (0015, ganho não medido); decodificar direto no buffer de envio (0021,
  empate); limpeza de profundidade (0023, a GPU já sobrava); perfil retreinado (empate); botões por evento no SDL (falha de
  som em 3 de 7 rodadas); som com `nice -8` (7,0 → 5,9 ms, pedia metade); vértices num ajudante (só simulado).
- **O que limita hoje no R36S é a cache L2,** não as contas: gastar menos memória rende mais. No GA36 não há mudança pronta com
  ganho provável acima de 3%.

## Nintendo 64: `libretro-parallel-n64`

Commit `cb83dd0a`, Glide64, o mesmo core nos dois consoles. PGO nos dois (até +6% no GA36 e +5% no R36S).

**Patches em `aports/_lume_patches/libretro-parallel-n64`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | partida entre consoles, botões em passo igual | recurso |
| 0002 | perda de sincronia só com duas janelas seguidas | alarme falso na partida |
| 0003 | um hash por pedaço da RDRAM | acha onde difere |
| 0004 | só conta o pedaço que continua diferente | alarme falso |
| 0005 | um pedaço sozinho demora mais a contar | alarme falso |
| 0006 | CP0 e `ERET` sem o interpretador | com 0007 a 0012: jogo 1 de 23,4 para 14,1 ms no GA36 e de 25,5 para 15,4 no R36S |
| 0007 | liga os desvios condicionais entre blocos (arm64) | no grupo da 0006 |
| 0008 | cache pequeno na frente da tabela de endereços | no grupo da 0006 |
| 0009 | som em NEON | jogo 3 do GA36, no grupo: 28,8 → 19,9 ms |
| 0010 | não repete estado do GL | no grupo da 0006 |
| 0011 | hash de texturas em NEON (armv7) | no grupo da 0006 |
| 0012 | envia só os uniforms que mudaram | pequeno, só GA36 |
| 0013 | lista de microcódigo em fluxo vai ao renderizador | um jogo de 10 → 71% no R36S e de 9 → 93% no GA36 |
| 0014 | mantém o recorte entre pedaços da lista | só aparecia um quarto da tela |
| 0015 | estado do GL só quando algo é desenhado | com 0016 e 0017: jogo 2 do GA36 92,4 → 96,0% |
| 0016 | soma da textura só se foi recarregada | junto com a 0015 |
| 0017 | triângulo sem recorte vai direto ao lote | junto com a 0015 |
| 0018 | figura desenhada linha a linha num lote só | jogo 4: GA36 65,5 → 100%, R36S 77,6 → 97,4% |
| 0019 | carga de textura numa passada | carga de 4 KB: 13,9 → 3,6 µs no GA36 |
| 0020 | cor por vértice só onde é lida | desfaz o custo da 0018 no jogo 1 |
| 0021 | CRC32 sem o teste do `memcpy` protegido | R36S: -1,3% no jogo 3 |

- **Dependências:** 0002 a 0005 dependem da 0001. No Glide64, 0010, 0012, 0015, 0016, 0017, 0018 e 0020 se encadeiam: aplicar em
  ordem. A 0020 só existe por causa da 0018.
- **O maior ganho está no Mesa:** `lume-gpu-0004` e `0005` no GA36 (jogo 3, 72 → 98%) e `lume-gpu-0006` no R36S (87 → 98%), com
  `mesa_glthread=true` só para este core.
- **Conferir:** estado, som e imagem em dez jogos, nas duas arquiteturas. **Todos os jogos:** um erro da 0010 só aparecia em 2 de
  1707 imagens de um deles. A 0018 muda o último bit da cor, o que foi aceito.
- **Save states:** os antigos abrem, menos o do jogo que a 0013 corrigiu.
- **Tentado, sem entrar:** leitura da textura em NEON; perfil novo (muda a imagem por causa do `-Ofast`); hash por região da
  TMEM; som em outra thread (mudaria o ritmo do jogo); outros plugins de vídeo (`gliden64`, `gln64`, `rice`).

## Super Nintendo: `libretro-snes9x2005-plus`

Commit `a79dfe90`, PGO nos dois consoles (-2,3% no GA36 e -5,2% no R36S por quadro).

**Patches em `aports/_lume_patches/libretro-snes9x2005-plus`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | um formato de save state para 32 e 64 bits | partida entre os consoles |
| 0002 | tempo do SPC700 em 64 bits em todo build | mesmo jogo nos dois |
| 0003 | limpa ponteiros do HDMA | byte variável no estado |
| 0004 | registro de destino do `RPIX` | erro do Super FX |
| 0005 | interpretador novo do Super FX | metade do tempo do chip; com 0006 a 0008 e perfil, quadro 33% mais curto no GA36 e 36% no R36S |
| 0006 | tiles de quatro em quatro pontos | com 0007: -4,0% no GA36 e -11,1% no R36S |
| 0007 | linhas de quatro em quatro pontos | junto com a 0006 |
| 0008 | não calcula vozes mudas | -1,0% |
| 0009 | tempo do retraço e do HDMA como no console | faixa preta que piscava: 676 e 956 vezes → 1 e 0 |
| 0010 | HDMA em andamento no estado | carga no meio da imagem |
| 0011 | Super FX no ritmo do console | jogos corriam rápido demais (16,9 → 7,2 imagens/s num deles; o certo é 6,8) |
| 0012 | chips do cartucho no estado | 163 de 1219 cargas diferentes → 0 |
| 0013 | interrupção no fim da instrução | tempo certo; velocidade igual |
| 0014 | DSP-4 do Snes9x atual | imagem quebrada num jogo |

- **Se a troca for para o Snes9x atual:** 0004, 0009, 0013 e 0014 aproximam este core dele, e tendem a sobrar. 0005 a 0008 são o
  que torna o Super FX possível no GA36: sem algo equivalente, a troca perde velocidade.
- **Conferir:** `gsu_lockstep.py` compara os dois interpretadores do Super FX instrução por instrução.
- **Tentado, sem entrar:** contas de cor em NEON; tiles com `memcpy`; recompilador do Super FX (teto de 15 a 18%).

## Mega Drive, Sega CD, Master System e Game Gear: `libretro-genesis-plus-gx`

Commit `b72b8c96`. PGO aarch64 (5,6 a 8,7% por quadro em sete jogos); o GA36 ainda não tem perfil.

**Patches em `aports/libretro-genesis-plus-gx`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0004 | tela lenta do Game Gear | sprite que piscava fica transparente |
| 0005 | junta o pontilhado que a TV misturava, em faixas de 3 threads | pior cena: GA36 4,84 → 3,65 ms, R36S 4,57 → 3,84 ms |
| 0006 | valor `steady` contra o piscar de dois em dois | padrão do Game Gear desde 2027-01-02 |
| 0007 | valor `ghost`: o atraso do Game Boy Color no Game Gear | menos piscar, rastro maior |

**Patches em `aports/_lume_patches/libretro-genesis-plus-gx`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | um formato de save state para 32 e 64 bits | partida entre os consoles |
| 0002 | a carga mantém a unidade do Sega CD | defeito do upstream |
| 0003 | tempo do som e do barramento no estado | estado reenviado a cada 10 s na partida |
| 0004 | carga rápida mantém o tempo do som | idem |
| 0005 | quadros sem imagem e carga não perdem nada | falhas de som do GA36 na partida, com a RetroArch 0043: ~68 → 0 a 1 por minuto |
| 0006 | os controles seguem de onde estavam depois de uma carga | partida: um jogo perdia o passo 12 a 33 vezes em 25 s, agora nenhuma |

- `lume_dither.h` é o mesmo arquivo do PicoDrive: mudar nos dois. O mesmo vale para `lume_flicker.h` nos quatro cores que o têm
  e para `lume_ghost.h` nos três que o têm (ele usa partes do `lume_flicker.h`).

## 32X: `libretro-picodrive`

Commit `1890c293`. PGO nos dois (-3,8% no R36S e -3,6% no GA36). **No armv7, ligar o recompilador dos SH-2
(`use_sh2drc=1`): 38,7% → velocidade cheia.** O Makefile não o liga sozinho no Alpine.

**Patches em `aports/libretro-picodrive`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0003 | junta o pontilhado, em faixas de 3 threads; no GA36 vem desligado | pior cena: GA36 4,83 → 3,63 ms, R36S 4,56 → 3,83 ms; a regra de 2027-01-02 custa cerca de 2 ms a mais no GA36 |

**Patches em `aports/_lume_patches/libretro-picodrive`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | ROM de abertura do Mega Drive, opcional | recurso |
| 0002 | relógios do FM e paleta iguais depois da carga | sincronia na partida |
| 0003 | a carga segue como o jogo de onde veio | falhas de som na partida: 70 e 108 → 0 |
| 0004 | o quadro refeito na partida não é desenhado | no PC, -24 a -53% por quadro refeito; falta medir no console |

- O perfil acha funções estáticas pela linha: o patch do pontilhado foi escrito para não deslocar o `libretro.c`.
- **Tentado, sem entrar** (`wt/filter-light`): dividir só as imagens pesadas; piorou o clock no R36S.

## Game Boy e Game Boy Color: `libretro-gambatte`

Commit `cd1e180b`.

**Patches em `aports/_lume_patches/libretro-gambatte`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | cabo de rede que nunca trava o jogo | recurso |
| 0002 | avisa quando o jogo quer o cabo | ligação automática |
| 0003 | cores suaves do Game Boy Color, nível leve de fábrica | aparência; +0,3 ms por quadro no R36S |
| 0004 | olhar a porta não perde bits | bytes errados na troca |
| 0005 | o cabo responde com o jogo dormindo | falhas de som no R36S de 161 para 2 e 8 em 30 s; resposta de 12,7 para 5 ms |
| 0006 | o estado do mesmo jogo é igual nos dois consoles | partida que perdia a sincronia a cada segundo |
| 0007 | partida com as duas máquinas em cada console | no começo, de 37 para 59 quadros por segundo; falhas de som de 133 para 2 |

- O fantasma da tela lenta é opção do próprio core, ligada de fábrica pelo catálogo. Conferir: `tests/gambatte/link_test.c`.

## Game Boy Advance: `libretro-gpsp`

Commit `b0d5d27a`. **Ligar o recompilador (`HAVE_DYNAREC=1` com `CPU_ARCH`):** velocidade cheia a 600 MHz no GA36, contra 874
sem ele. O Makefile só o liga sozinho no x86.

**Patches em `aports/_lume_patches/libretro-gpsp`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | cabo link, modo multijogador | recurso |
| 0002 | avisa quando o jogo quer o cabo | ligação automática |
| 0003 | o segundo console é dado como ausente por tempo | partida que não voltava depois de uma pausa |
| 0004 | a palavra do segundo console no seu momento | envio do programa por um cartucho só |
| 0005 | cabo link, modo normal | recurso |
| 0006 | abre sem cartucho | jogar com um cartucho só |
| 0007 | cores suaves, nível leve de fábrica | aparência |
| 0008 | o tempo da divisão no recompilador de 64 bits | os dois consoles no mesmo ponto do jogo |
| 0009 | partida com as duas máquinas em cada console | de 25 para 59 quadros por segundo |

## NES: `libretro-fceumm`

Commit `449db5de`.

**Patches em `aports/_lume_patches/libretro-fceumm`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | junta os sprites desenhados em rodízio | sprites que piscavam |

## Arcade: `libretro-fbalpha2012`

Versão 0.2.97.29, commit `0ce31536`. CPS-1, CPS-2 e Neo Geo.

**Patches em `aports/_lume_patches/libretro-fbalpha2012`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | QSound sem ponteiro no estado | partida entre os consoles |
| 0002 | uPD7759 salvo de verdade | estado errado |
| 0003 | Z80 sem ponteiros no estado | partida |
| 0004 | GA20 e K007232 salvos de verdade | estado errado |
| 0005 | bancos do MSM6295 em 32 bits | tamanho igual nos dois |
| 0006 | camadas da M92 fora do bloco salvo | tamanho igual nos dois |
| 0007 | V25 sem ponteiro no estado | tamanho igual nos dois |
| 0008 | junta o que alterna a cada quadro (Neo Geo, CPS-2) | sombras que piscavam |
| 0009 | cópias que se sobrepõem no Neo Geo | o jogo fechava ao abrir |
| 0010 | YM2610 continua YM2610 | som errado; `=` no lugar de `==` |
| 0011 | o estado leva tudo que o próximo quadro usa | com a RetroArch 0043: falhas de som na partida de 79 para 9 por minuto |
| 0012 | o quadro refeito na partida não é desenhado (CPS-1, CPS-2, Neo Geo e System 16B) | o desenho levava de 15 a 18 ms por quadro no GA36; falta medir no console |
| 0013 | a carga repõe o banco do som e os bits escondidos | os dois consoles discordavam depois de uma carga |
| 0014 | Neo Geo de 320 colunas sai em 304, com opção para desligar | as 8 colunas de cada lado que o tubo escondia |
| 0015 | junta o pontilhado que o tubo misturava (Neo Geo e CPS-2) | transparências, céus e medidores lisos; desligado de fábrica: 4,5 ms a mais por quadro no GA36 e 3,5 no R36S, e o Neo Geo passa dos 14 ms nos dois (16,3 e 14,1 em 99% dos quadros) |

- **Numa troca para o FBNeo atual:** a 0009 já está lá. Conferir as outras uma a uma; as de ponteiro dependem do chip.
- **Por terminar**, no branch `wt/link-perf`: o estado de mais quatro jogos. A placa M72 não tem save state.

## Arcade: `libretro-fbneo`

Commit `77016b4d`, PGO armv7 (+7% e +2% nos dois jogos que batiam no limite).

**Patches em `aports/_lume_patches/libretro-fbneo`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | pula o laço de espera da placa deco32 | GA36 20,2 → 10,5 ms por quadro; R36S 15,9 → 7,8 ms |

## Arcade: `libretro-mame2003-plus`

Commit `2a60eda7`, PGO armv7 (95,5 → 99,0%).

**Patches em `aports/_lume_patches/libretro-mame2003-plus`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | desenha cada bloco linha por linha | M92 no GA36: 12,1 → 11,2 ms |
| 0002 | não redesenha o bloco igual | 11,2 → 10,3 ms; falhas de som de 25 para 0 em 40 s |
| 0003 | GA20 sem endereços da sessão | carregar o estado derrubava o emulador |
| 0004 | timers temporários no fim da lista | idem, depois de um reset |

## PlayStation: `libretro-pcsx-rearmed`

Commit `7b0e8f8f`, com recompilador e thread de desenho do upstream.

**Patches em `aports/libretro-pcsx-rearmed`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | barreiras entre o jogo e a thread do recompilador | queda rara; 63 aberturas seguidas sem falha |
| 0002 | sem a thread do recompilador em partida | os dois consoles seguem iguais |

- **Manter ligada a thread de desenho:** sem ela o clock do R36S sobe de 779 para 980 MHz.
- Ganhos de fora do core: vídeo do RetroArch em thread (GA36, 50 a 53 → 55 quadros/s) e RetroArch 0038 com dma-buf.
- **Tentado, sem entrar:** som em thread, sem eco, sem interpolação, sem pontilhado: nenhum ganho acima do ruído.

## Atari 2600: `libretro-stella`

Versão 7.0c, commit `c4016ea4`.

**Patches em `aports/libretro-stella`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | fósforo automático nos jogos que alternam objetos | objetos que piscavam |
| 0002 | segura o objeto desenhado em um de três ou quatro quadros | idem |
| 0003 | passa de uma vez pelos ciclos sem nada | GA36 12,1 → 8,1 e 14,1 → 10,7 ms; R36S -40 e -28% |

## MSX e ColecoVision: `libretro-bluemsx`

Commit `75de53a3`, build com LTO (pede o menor clock dos três testados no GA36).

**Patches em `aports/libretro-bluemsx`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | botões do controle | jogável sem teclado |
| 0002 | escolha da máquina, com BIOS livre de reserva | abre sem o BIOS original |
| 0003 | tabelas do FM com o tamanho certo | escrita fora da tabela |
| 0004 | recorte da imagem | aparência |
| 0005 | analógico esquerdo | conforto |
| 0006 | mesmo estado em 32 e 64 bits | partida |
| 0007 | partida em passo igual | recurso |
| 0008 | persistência da TV | sprites que piscavam |
| 0009 | valor `steady` | opção |
| 0010 | teclas de função | conforto |
| 0011 | mapa de teclas por jogo | conforto |
| 0012 | mouse | recurso |

Conferir: `tests/bluemsx/`. Não há ganho de velocidade nos patches: ele já roda em velocidade cheia.

## Neo Geo Pocket: `libretro-mednafen-ngp`

Commit `a50d5ac2`, build com LTO (GA36: 1152 MHz contra 1200; R36S: 1003 contra 1103).

**Patches em `aports/libretro-mednafen-ngp`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | save gravado 2 s depois da última escrita | perda de save |
| 0002 | cabo link | recurso |
| 0003 | tela lenta do portátil | sprites que piscavam |
| 0004 | valor `steady` | o padrão desde 2027-01-02 |
| 0005 | menos trabalho na memória, no Z80 e no vídeo | cerca de -14% por quadro no PC, mesma imagem e som |
| 0006 | valor `ghost`: o rastro mais longo do core do Game Boy Color | opção, para o usuário comparar |

## WonderSwan: `libretro-mednafen-wswan`

Commit `77d26500`.

**Patches em `aports/libretro-mednafen-wswan`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | orientação automática e segundo direcional | jogos em pé |
| 0002 | cabo link | recurso |
| 0003 | tela lenta do portátil | sprites que piscavam |
| 0004 | valor `steady` | o padrão desde 2027-01-02 |
| 0005 | valor `ghost`: o rastro mais longo do core do Game Boy Color | opção, para o usuário comparar |

## Tamagotchi: `libretro-tamagotchi`

Commit `7a671916`.

**Patches em `aports/libretro-tamagotchi`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | ZIP estragado não derruba o core | queda |
| 0002 | o bicho vive com o console desligado | recurso; guarda o save |
| 0003 | laços de espera somados e recompilador próprio | menos CPU nos modelos mais novos; não medido neste guia |
| 0004 | ícones e roda como no brinquedo | aparência |

- **Cuidado:** os bichos do usuário estão nos saves. Provar a abertura de um save antigo com `tests/tamagotchi/` antes de instalar.

## Doom: `libretro-prboom`

Commit `ab781e69`, build com LTO (mesma velocidade com 948 MHz, contra 1042, no GA36).

**Patches em `aports/libretro-prboom`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | textos no idioma do sistema | tradução |
| 0002 | controle | conforto |
| 0003 | correr sempre | conforto |
| 0004 | teclado e mouse | conforto |

## PC Engine: `libretro-mednafen-pce-fast`

Commit `2de1ce1c`. Nenhum patch de velocidade: cheia nos dois consoles. Na partida, quem ajuda é o RetroArch (0043 e 0044).

**Patches em `aports/libretro-mednafen-pce-fast`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001 | o controle de 2 ou 6 botões é o da opção: nem um save state nem o L2 o trocam | controles |

## Peças comuns a todos

Uma troca destas mexe em todos os emuladores de uma vez: medir ao menos SNES, N64, PSP, PS1 e Saturn.

### RetroArch 1.22.2

**Patches em `aports/retroarch`:**

| Patch | O que faz | Ganho ou defeito resolvido |
|---|---|---|
| 0001, 0002, 0010 | "Sair" diz o que vai acontecer e confirma | menu |
| 0003 | espera limitada no som | o jogo congelava se o som parasse |
| 0004, 0022 | estado do jogo para o sistema | medição; queda com core sem informação |
| 0005, 0006, 0007, 0009 | volume, padrões, gravação da configuração, comandos só locais | sistema e segurança |
| 0011, 0012, 0013, 0019, 0020, 0021, 0037 | menu e avisos do Lume | interface |
| 0014, 0016, 0018 | fecha o som parado; segue o fone Bluetooth | cerca de 12 mA a menos com o jogo parado no GA36 |
| 0015, 0033 | controle só de leitura; turbo em X e Y | controles |
| 0017 | conta os trechos de silêncio | sem ela, falhas de som não aparecem nas medidas |
| 0023 | imagem do core em dma-buf linear | GA36, com a 0038: Saturn, luta 81,8 → 90,1% |
| 0024, 0025, 0026, 0027, 0030 | partidas pelo cabo | recurso |
| 0028, 0029 | registro do que a partida faz | medição |
| 0031 | save trocado inteiro, nunca por cima | save perdido com a bateria fora |
| 0032 | espera a tela em vez de desistir | falha ao abrir |
| 0034 | borda do portátil | aparência |
| 0035 | FPS conta imagens novas | número honesto |
| 0036 | jogo atrasado não espera a tela | cena pesada de 75 → 90% no R36S |
| 0038 | não reenvia imagem repetida | GA36: Saturn, luta 81,7 → 89,7%; R36S: PS1 9,50 → 8,49 ms |
| 0041 | menos estados quando são grandes | partida de PS1: memória livre de 144 para 555 MB |
| 0042 | estado tirado durante uma espera | salto na partida |
| 0043 | o console adiantado segue o outro pelo som | falhas por minuto no GA36: SNES 70 → 0, NES 72 → 0, PC Engine 67 → 2 |
| 0044 | estado comprimido mais rápido | falhas no começo da partida no R36S: 12 a 16 → 0 |
| 0045 | perfil de botões, tipo de controle e opções do core de um jogo, sem gravar nada; `LUME_PAD_MAP` | controles |
| 0046 | nenhum caminho gravado como `:/...` quando a pasta do programa vira `/` | as opções e os remapeamentos não se perdem |
| 0047 | linhas escuras entre as linhas ou as colunas do jogo; `lume_lines`, desligada de fábrica | escolha do usuário na tela; sem a chave, a imagem é idêntica |

- **Configuração que faz parte do ganho:** som `alsathread`, vídeo em thread, `audio_max_timing_skew` de 0,5% no GA36 e 2,5% no
  R36S, taxa real da tela (55,13 e 59,02 Hz), imagem em dma-buf.

### Mesa 26.3.1

**Patches em `aports/mesa`:**

| Patch | Console | O que faz | Ganho ou defeito resolvido |
|---|---|---|---|
| 0001 | R36S | PanVK conhece a tela | sem ele o PSP não abre em tela cheia |
| 0002 | os dois | mantém as cores escolhidas da tela | o Vulkan as apagava |
| 0003 | R36S | buffers do cache continuam mapeados | menos faltas de página; não medido sozinho aqui |
| 0004 | GA36 | acha o buffer sem percorrer a lista | N64, jogo 3: 72,4 → 76,0% |
| 0005 | GA36 | OpenGL em outra thread | N64, jogo 3: 76,0 → 98,3% |
| 0006 | R36S | OpenGL em outra thread | N64, jogo 3: 86,7 → 98,4% |
| 0008 | GA36 | esconde uma extensão que não funciona | sombras que sumiam |

- **Recusados,** em `openspec/changes/gpu-driver-tuning/patches/`: trocar textura ocupada, limitar o cache de buffers e perguntar
  menos ao kernel. Nenhum deu ganho nos jogos.
- **Conferir:** `glthread_race`, `glshare_race`, dEQP e foto do mesmo quadro. O mínimo para um console novo está na página de
  desenvolvimento da wiki.

### Kernel, energia e som

- **Kernel (`kernel/patches/`):** 0035 e 0036 contam o tempo da GPU e as imagens mostradas: sem eles as medidas param. 0038
  evita uma queda do R36S ao acordar a GPU.
- **Pedido de clock das threads de tempo real (`lume-power`, R36S):** 512 nos jogos, 0 no GBA e no SNES. Clock médio do GBA de 822
  para 611 MHz e do SNES de 919 para 755, sem perda. O gasto da bateria ainda não foi medido.
- **SDL:** nenhum patch. **Funções de memória em NEON no lugar das da musl:** sem ganho nos jogos.

## Efeitos de tela

Fazem parte do jogo, não são enfeite, e precisam sobreviver à troca de versão: fantasma nos portáteis, fósforo do Atari,
pontilhado do Mega Drive e do 32X, sprites em rodízio do NES, sombras do Neo Geo. O que os jogos usam e como foi medido está em
[`screen-effects.md`](screen-effects.md).
