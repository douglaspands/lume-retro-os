# Design

## Context

Motivação e escopo em `proposal.md`. O que condiciona a solução:

| | R36S | GA36 |
|---|---|---|
| CPU | 4x Cortex-A35, 64 bits, até 1296 MHz | 4x Cortex-A7, 32 bits, até 1200 MHz (1344 no overclock) |
| GPU | Mali-G31, `panfrost` (GLES 3) e PanVK | Mali-400, `lima`, só GLES 2 |
| 32X medido no projeto | 98,5% da velocidade | 33% a 1008 MHz, 39% a 1200 MHz (P-118) |

**Fontes lidas em 2026-12-27:**
- [`yabasanshiro-pirry`](https://github.com/pirrypirrypirry/yabasanshiro-pirry), versão 1.6.4, commit
  `381d4ad9e7118c928231513413318fe18fae138b`. Base: branch `pi4` do Yaba Sanshiro. Programa SDL2 com JIT
  dos SH-2 e desenho por GLES 3. O código também tem o JIT em ARM de 32 bits (`dynalib_arm.s`, sem uso
  pelo autor no nosso caso) e o desenho por CPU (`vidsoft.c`, com threads).
- [`libretro/yabause`](https://github.com/libretro/yabause), commit
  `80f30ebb54f5799b5eab577cef4fffb94c9f5ece`. Core do RetroArch com desenho por CPU e opção de threads. O
  JIT vem desligado (`DYNAREC = 0`), mas há a versão para ARM de 32 bits (`DYNAREC = 3`).

**Números públicos do R36S.** São [medições do autor](https://github.com/pirrypirrypirry/yabasanshiro-pirry-release/blob/main/tested-games-fps-vdp1.md),
com 60 como velocidade cheia. Nada foi medido no Lume.

| Jogo-alvo | Velocidade | Quadros que o jogo desenha | BIOS |
|---|---:|---:|---|
| Panzer Dragoon | 59,8 | 32 | não abre com ela |
| Panzer Dragoon II Zwei | 59,9 | 30,4 | precisa |
| Panzer Dragoon Saga | 60,0 | 61 | precisa |
| Daytona USA | 59,9 | 20,4 | — |
| Daytona USA CCE | 60 | 31 | — |
| NiGHTS into Dreams | 59,2 | 30,2 | — |
| Saturn Bomberman | 59,8 | 60,8 | — |

**Esses números não valem direto para o Lume.** O autor mediu com CPU a 1512 MHz, GPU a 600 MHz e memória a
924 MHz. No Lume a CPU para em 1296 MHz (14% menos) e a GPU em 480 MHz, ou 520 no overclock. O R36S do
projeto travou em segundos a 1416 MHz (`docs/referencia/r36s-arkos/README.md`, 6b), então subir a CPU está
descartado. Como a lista para em 60, ela não diz quanta folga cada jogo tinha.

## Goals / Non-Goals

**Goals:**
- Saber cedo, com medição, o que cada console consegue, antes de gastar com integração.
- Jogos-alvo em velocidade cheia, com som sem falhas, imagem certa e os atalhos do Lume.
- Partir do código pronto e manter as mudanças em patches numerados.

**Non-Goals:**
- Mudança que só serve a um jogo, escrita no código do emulador.
- Portar o desenho por GPU do Yaba Sanshiro para GLES 2.
- Overclock de CPU no R36S.

## Decisions

### D1. Uma prova por console antes da integração
Cada console tem uma porta de decisão: compilar sem mudanças funcionais, medir os jogos-alvo e só então
integrar.
- **R36S:** segue se os jogos-alvo abrirem com a imagem certa e a maioria passar de 80% da velocidade. A
  otimização (D9) cobre o que faltar.
- **GA36:** o resultado vai para o usuário com os números, e ele decide entre seguir, limitar aos jogos que
  passam ou parar. Não há medida pública que permita prometer.

Alternativa: integrar tudo e otimizar no fim. Recusada: o maior risco (driver no R36S, CPU no GA36) só
apareceria depois do trabalho feito.

### D2. R36S: `yabasanshiro-pirry` standalone
É o único com medidas nesse chip e já traz correções por jogo aplicadas de forma geral. Entra como
`aports/yabasanshiro-standalone`, só aarch64, commit fixo.
- **Build sem rede:** o CMake dele baixa `libchdr`, `zlib`, `libpng` e `nlohmann/json`. No aport tudo vira
  `source=` com sha512, ou biblioteca do Alpine.
- **RetroAchievements** fica fora: menos código e nenhuma conexão.

Alternativas: `beetle-saturn` (pesado demais para este chip), Kronos (pede OpenGL 4.3), Ymir (feito para
PC), `libretro/yabause` (sem desenho por GPU).

### D3. GA36: desenho por CPU, com dois candidatos medidos
O desenho por GPU usa shaders `300 es` e `310 es`, que o `lima` não tem. Sobra desenhar pela CPU e usar a
GPU só para mostrar a imagem.
- **Candidato A:** `libretro/yabause` com `DYNAREC=3`, threads e flags do Cortex-A7. Menos trabalho: é um
  core comum, com menus, atalhos e saves já prontos.
- **Candidato B:** a base do `yabasanshiro-pirry` com `dynalib_arm.s` e `vidsoft`. Mais trabalho, mas traz as
  correções e o ganho no JIT do autor.

O A é medido primeiro. O B só é feito se o A abrir os jogos e faltar velocidade. Um só vai para a imagem.

**Expectativa honesta:** o 32X tem os mesmos dois SH-2, em clock um pouco menor, e nenhum dos chips de vídeo
do Saturn, e chega a 39% a 1200 MHz. O caminho mais provável no GA36 é o de jogos 2D e o de jogos que
desenham 20 ou 30 quadros. Jogos 3D em velocidade cheia são improváveis.

### D4. Pular desenho sem mudar a velocidade do jogo
No GA36 o emulador pode deixar de **desenhar** quadros quando atrasa, desde que o jogo e o som sigam na
velocidade certa. No R36S o padrão era não pular; medido em 2026-12-28 (78% da velocidade sem pular, 97,6%
pulando, som sem falha nos dois), **o padrão passou a ser pular**, e só com o jogo atrasado. O relatório separa sempre a velocidade do jogo e os quadros
mostrados.

### D5. BIOS escolhida pelo código do disco
Um arquivo de dados liga o código do produto, lido do cabeçalho do disco, a `original`, `livre` ou `tanto
faz`. A lista parte da tabela pública do autor. Sem entrada, usa a BIOS livre embutida no emulador.
- Jogo que precisa da original sem ela no cartão: a abertura avisa qual arquivo falta, no idioma do sistema.
- A BIOS nunca entra na imagem, no pacote nem no git.

Alternativa: dois emuladores na lista, "com BIOS" e "sem BIOS", como faz o autor. Recusada: o jogador escolhe
o jogo, e o console resolve o resto.

### D6. Botões por posição
| Saturn | Console |
|---|---|
| A, B, C | esquerda, baixo, direita |
| X, Y, Z | L1, cima, R1 |
| L, R | L2, R2 |
| direcional | direcional |
| controle 3D | analógico esquerdo |

É o mapa que outro sistema do R36S já usa, e deixa os dois gatilhos no L2 e R2. Alguns jogos não aceitam o
controle 3D: nesses, o analógico esquerdo faz o papel do direcional. O usuário confere na janela de aparelho.

### D7. Integração pelo runner, no molde do PPSSPP
No R36S, `saturn-run` escolhe a BIOS, prepara `saves/saturn/` e abre o emulador como o usuário `game`.
- **Save state:** patch com os slots do sistema, como o `0002-lume-state-slots.patch` do PPSSPP.
- **Menu do emulador** pelo Fn+B; o menu do Lume segue no toque do Fn.
- **Saída** por SIGTERM: o patch grava a memória de saves antes de fechar.
- **Volume** só pelo sistema.

No GA36, se o escolhido for um core, vale o runner do RetroArch que já existe.

### D8. Transparência por pontos do Saturn
O Saturn tem um modo (`mesh`) que desenha ponto sim, ponto não, e os jogos o usavam como transparência,
porque o cabo de vídeo da época misturava os pontos. O próprio código do emulador registra isso
(`yglshaderes.c`, comentário do `Yglprg_vdp1_mesh_f`) e mantém os pontos, por ser o modo estável. O LCD do
console mostra a grade. Pela regra "Integridade dos games", o Lume entrega a transparência, ligada de fábrica.
- **Como:** marcar os pontos do `mesh` ao desenhar e misturá-los na composição final, com os pontos vizinhos,
  sem ler o quadro no meio do desenho. O autor anota que essa leitura dá fundo atrasado.
- O resto da imagem não muda. A opção desligada devolve exatamente a imagem do emulador.
- Não pode custar quadros: se custar num console, o usuário decide com a medida.

**Estudo no PC (2026-12-31), com um protótipo no core do GA36.** Quanto a malha aparece nos trechos de teste, com todos os quadros desenhados:

| Trecho | Quadros com malha | Pontos, média e máximo | O que é |
|---|---|---|---|
| Corrida | 61,7% | 210 e 1006 | sombra dos carros, painel animado |
| Tiro | 57,8% | 568 e 574 | cone do radar |
| Partida da luta | 15,2% | 432 e 777 | sombra no chão |
| Filme | 1,5% | 2339 e 3192 | brilho translúcido |
| 2D europeu | nenhum | | |

- **O protótipo:** um mapa ao lado de cada buffer do VDP1 guarda os pontos desenhados com o bit de malha. Na imagem pronta, o ponto marcado, e o buraco entre dois marcados, viram metade ele e metade os dois
  vizinhos da linha. Como a mistura vem depois da composição, tanto faz se o fundo é do VDP1 ou do VDP2.
- **Só entra ponto à vista:** se uma camada do VDP2 cobre o ponto, ele fica de fora. Sem isso, as letras por cima de uma sombra saíam listradas.
- **Limites conhecidos:** na borda encostada em desenho sólido sobra um pontilhado de um ponto, e o fundo atrás da malha perde um pouco de detalhe na horizontal.
- **Pronto no PC para o GA36 (2026-12-31):** `proposed-mesh-transparency.patch`, fora da série até ser medido. A opção `yabause_mesh_transparency` vem ligada de fábrica. Desligada, imagem, som e RAM são iguais aos
  do core da imagem em 6 trechos de jogo e 12 discos, com e sem threads. Ligada, só a imagem muda. O teste `tests/yabause/mesh.py` cobre malha sobre malha e a alta resolução de 8 bits do VDP1.
- **Medida no GA36 (2026-12-31, 7h51 a 8h50): recusada como está, por causa da corrida.** Lá a velocidade caiu 0,65 ponto, os silêncios subiram 1,0 por segundo e as imagens novas caíram de 22,9 para 21,2. Luta e tiro ficaram
  dentro dos limites, e a opção desligada empata. Filme e 2D não foram medidos. Próximo passo, no PC: baratear a marca ou a mistura. Números em `docs/tuning/ga36.md`.
- **Falta no GA36:** a versão mais barata e o usuário ver a imagem. Regra fixada antes da medida: em cada trecho, no máximo 0,15 ponto abaixo e 0,2 silêncio por segundo a mais; quatro rodadas de cada lado, seis perto do limite.
- **R36S:** só leitura do código. O byte de alfa do buffer do VDP1 está cheio; os bits baixos do azul estão livres, mas o sombreamento gouraud os suja. A mistura pede mais uma passada na GPU.
- **R36S, caminho proposto (2026-12-31, só leitura do código, nada escrito ainda):** o framebuffer do VDP1 já tem um stencil de 8 bits, e a lista só usa o bit 0 dele, no recorte do usuário que desenha do lado de fora. Outro bit, escrito com
  "substituir", guarda quem desenhou por último em cada ponto; as comparações e a limpeza do recorte passam a olhar só o bit 0. A marca é 1 nos programas de malha, 0 nos outros, e sem mudança na sombra e na meia transparência. Os programas do VDP1 não mudam e nenhum lê o fundo. A mistura fica na composição, que já lê esse framebuffer:
  no ponto marcado e no buraco entre marcados ela sai com metade da cor da malha e metade do vizinho do VDP1 ou, se ele estiver vazio, do VDP2, pela transparência que a GPU já faz. Não há passada a mais.
- **R36S, custo e risco a provar no protótipo:** até quatro leituras a mais por ponto na composição, só nos quadros com malha; um stencil por buffer, em textura (hoje os dois buffers dividem um só, que não pode ser lido); ler o stencil como textura pede GLES 3.1;
  e os quadros em que o VDP2 já usa a transparência para outra conta (soma, cor de linha) precisam de caso próprio.

### D9. Otimização medida e geral
Só depois da prova, e só nos jogos-alvo abaixo da meta. Ordem: flags e LTO, PGO, threads e afinidade,
depois o que o perfil mostrar (JIT, som, desenho). Cada passo é um A/B (A,B,A); fica o que ganha acima do
ruído sem mudar a imagem nem o som.
- O clock da memória e o overclock de GPU do R36S (520 MHz) são medidos também. O overclock é ligado de
  fábrica só no PSP e no N64, por decisão do usuário. Se o Saturn precisar dele, a mudança de padrão volta
  ao usuário com a medida.

### D10. Registro dos testes
Os documentos e testes não dizem que jogos ou BIOS o projeto tem. Os nomes acima vêm do pedido e da lista
pública. As medições do projeto usam números (#1, #2...), como em `docs/tuning/`.

### D11. O emulador pode ser montado com peças de vários (usuário, 2026-12-27)
O usuário não quer ficar preso a um emulador: o que importa é um emulador de Saturn funcional. As escolhas da
D2 e da D3 são o **ponto de partida**, e peças de outros projetos podem entrar nelas. O resultado precisa ter:
- **Disco em `.chd`**, o formato já usado nos outros sistemas de CD. É o formato principal dos testes.
  O CHD do projeto é o de CD com zstd nos dados e FLAC no som (`cdzs,cdfl`): a `libchdr` do emulador precisa
  ler os dois, e uma cópia antiga, sem zstd, é trocada.
- **Dynarec nos dois SH-2**, ligado de fábrica. O interpretador fica só para comparar.
- **Som numa thread e vídeo noutra**, e o resto do trabalho dividido entre os quatro núcleos onde a medida
  mostrar ganho (desenho por faixas, DSP do SCU, leitura e descompressão do disco).

Regras da mistura:
- Cada peça trazida anota o projeto, o commit e a licença, que precisa ser compatível com a do conjunto. A base
  é GPLv2: só entra código GPLv3 se os arquivos da base permitirem "ou posterior", conferido arquivo por
  arquivo.
- As peças entram como patches numerados sobre uma base fixa, com teste próprio.
- Uma thread não pode mudar o resultado: com e sem ela, a memória e a imagem são iguais, ou a diferença é
  explicada aqui.
- Mais núcleos em uso não é meta por si: fica a divisão que aumenta a velocidade medida no console.

## Risks / Trade-offs

- [Peças misturadas com tempos diferentes entre CPU, som e vídeo] → uma peça por vez, cada uma comparada com a
  versão anterior antes da próxima.

- [GA36 não chega à velocidade] → a prova 2.3 vem cedo e o usuário decide com números; o R36S não espera.
- [O `panfrost` desenha errado ou devagar; o autor não diz que driver usou] → é a primeira coisa medida. Um
  erro do driver vai para patch do Mesa ou do emulador, conforme a causa.
- [CPU 14% mais lenta que a do autor] → jogos sem folga ficam abaixo de 60; a D9 cobre o que der.
- [JIT de 32 bits sem uso recente: pode travar ou errar] → comparar no PC, sob QEMU, com o interpretador do
  mesmo emulador antes de levar ao console.
- [Projeto de uma pessoa, que pode parar] → commit fixo e patches nossos numerados.
- [Calor e bateria] → temperatura e clock entram em toda medição.
- [Leitura do cartão com CHD] → outro sistema relata cerca de 5% de ganho com `bin/cue`; medir os dois.

## Migration Plan

Entra como sistema novo: cartões antigos ganham a pasta no próximo início, e nada dos outros sistemas muda.
Para voltar atrás, tirar o sistema do catálogo e o pacote da imagem; os saves ficam no cartão. O sistema só
aparece num console depois de passar na prova dele.

## Achados da 1.2 (plano de medição, 2026-12-27)

Planos em `tests/device/tuning/saturn-{r36s,ga36}.toml`, leitor em `src/lume_tool/saturn_bench.py`, roteiro em
`tests/device/saturn_ab.py`. Lido no código do `yabasanshiro-pirry` no commit fixado; nada foi medido.

**O que a 1.3 precisa pôr no build da prova (R36S):**
- **Linha de estatística.** O programa só desenha os contadores na tela. Em `vdp2.cpp`, `FPSDisplay`, logo
  depois de fechar a janela de um segundo, imprimir no `stderr`
  `LUME-SATURN-STATS fps=%d std=%d vdp1=%d skip=%u under=%lu`.
- **Contador de falhas de som.** `sndsdl.c`, `MixAudio_Stretch`, preenche o período mesmo quando falta som
  (repete o trecho anterior), então o ALSA não vê a falha. `under` é um contador novo, que só cresce, de
  chamadas com `done < want` (o `underrun_count` de lá zera a cada segundo).
- **Threads desligadas.** O programa não tem chave. Para a variante `threads-off`, obedecer
  `SATURN_THREADS=0` e rodar com `--threads-switch`; sem isso a variante não é medida.
- **Nomes das threads.** Nenhuma é nomeada: todas aparecem como `yabasanshiro`. Um `prctl(PR_SET_NAME)` por
  thread deixa a tabela legível.
- **Bibliotecas gráficas.** `main.cpp` pede `libEGL.so` e `libGLESv2.so`; no Alpine os nomes têm versão. O
  `run.sh` da prova já define as duas variáveis do SDL.

**Divisão pelos núcleos, como o código está:** o som prende a própria thread nos núcleos 0 e 1 (`scsp.c`), a
de vídeo em 0 e 2 ou só no 0 (`vdp2.cpp`) e o desenho no 1 (`vidogl.c`). A thread principal fica livre. A
medição por núcleo e por thread mostra se isso serve ao A35.

**GA36:** no `libretro/yabause` a variante `threads-off` é `yabause_numthreads=1`, que só muda o número de
threads de desenho: não é o programa numa thread só. `vdp1` e `skip` só aparecem se o core da 2.1 imprimir a
mesma linha no `stderr`; sem ela, velocidade, quadros mostrados, som, clocks, temperatura e carga continuam
sendo medidos.

## Achados da 3.1

- **Não havia como esconder um sistema num console só.** O `core_by_arch` só troca o core. Entrou o
  campo `emulators_by_arch`, e a regra: o console mostra o sistema que tem emulador na arquitetura
  dele (`docs/CATALOG.md`, "Sistema oferecido por console", com a edição que liga cada console). O
  `saturn` está oculto nos dois, e a pasta `roms/saturn/` é criada no boot.
- **Pacote de um console só:** os testes `test_every_core_has_package_in_common_list` e
  `test_every_catalog_core_is_in_both_images` pedem todo core do catálogo nas duas imagens. Ao ligar o
  GA36 com um pacote só dele, os dois precisam aceitar o `board/ga36/hw-packages.txt` (tarefa 5.2).
- **Uma entrada por jogo de vários discos:** o indexador lista todo arquivo com extensão do sistema,
  então os `.chd` ao lado do `.m3u` também apareceriam. O `LEIA-ME.txt` manda guardar os discos numa
  subpasta que começa com ponto, que o indexador não lê. A 3.3 e a 3.4 precisam abrir o `.m3u` com
  esses caminhos relativos.
- **BIOS:** o catálogo vai sem nenhuma (`bios: []`); o nome do arquivo e o aviso ficam para a 3.2.

## Achados da 1.1

Pacote `aports/yabasanshiro-standalone` (commit `381d4ad9`), programa `/usr/bin/yabasanshiro`. O que segue vem
do código e dos testes no PC (`tests/saturn/`); nada aqui é velocidade de console.

**Peça trocada (D11):** a `libchdr` de 2019 que o projeto baixa não lê zstd. Entrou a `rtissera/libchdr` 0.3.0
(commit `93d8c239`, BSD-3-Clause), que lê `cdzs` e `cdfl`. Nenhum outro código de fora foi trazido.

**Dynarec:** o recompilador aarch64 dos dois SH-2 vem ligado. `SATURN_SH2=interpreter` troca pelo
interpretador, só para comparar. Quando o quadro é o mesmo, as imagens dos dois são iguais (diferença de até
cerca de 1% dos pontos em poucas amostras de tela animada), e o som é o mesmo.

| Thread | O que faz | De fábrica |
|---|---|---|
| principal (`yabasanshiro`) | SH-2 mestre e escravo (um depois do outro), SCU e o DSP dele, SMPC, bloco de CD, leitura e descompressão do `.chd` | ligada |
| `saturn-sound` | SCSP e o 68000, no tempo real | ligada, núcleo 3 |
| `saturn-video` | VDP1 e VDP2 por GLES | ligada, núcleo 1 |
| `saturn-rbg0` | fundo com rotação pela CPU | desligada: a rotação vai para a GPU (compute shader) |

`SATURN_THREADS=0` faz tudo na thread principal, e a imagem é a mesma. A quantidade de quadros mostrados por
segundo muda, e com ela a fase da animação em que cada quadro sai.

**O que ainda é em série, na ordem proposta** (só depois do perfil no console, D9):
1. Leitura e descompressão do `.chd` numa thread que lê adiante. O ponto existe e está vazio
   (`ISOCDReadAheadFAD`, em `cdbase.c`), o cache atual é de um bloco só, e o estado do jogo não muda. Código
   nosso sobre a mesma `libchdr`; risco baixo.
2. DSP do SCU em thread própria, só nos jogos que o usam. Precisa de sincronia no início, no fim e no DMA;
   risco médio.
3. SH-2 escravo em thread própria. É o maior ganho possível e o maior risco: os dois dividem a memória e os
   jogos contam com a ordem. Não foi achada uma peça pronta e conferida para trazer.

**Corrigido por nós** (patches 0003, 0005 e 0006):
- O programa não abria no Mesa: procurava `GL_ARM_shader_framebuffer_fetch` por pedaço do nome e achava a
  extensão `..._depth_stencil`. Agora compara o nome inteiro e usa a variante `EXT`; sem nenhuma das duas, lê o
  quadro como textura, com a mesma imagem (`SATURN_FBFETCH=0` força esse caminho).
- Disco que falta ou não abre deixava a tela preta. Agora o programa sai com código 1 e diz o motivo em
  inglês no stderr. Um bloco estragado vira erro de leitura; antes vinham os dados do bloco anterior.

**Medição:** com `LUME_SATURN_STATS=1`, uma linha por segundo no stderr:
`LUME-SATURN-STATS fps= std= vdp1= skip= under=`. `under` soma as faltas de som desde o início.

**Para a 1.3 medir:** a versão de GLES e as extensões do `panfrost`, `under` com a placa de som real, o tempo
de cada thread, `SATURN_THREADS=0` contra o padrão e `SATURN_FBFETCH=0` contra o padrão. O programa precisa de
`HOME` gravável (`$HOME/.yabasanshiro/`: a memória de backup tem 8 MB). LTO fica para a 5.1.

**Risco a olhar primeiro na 1.3:** o som. O SCSP é calculado amostra por amostra, em tempo real, e gasta
entre 13% e 18% de um núcleo do PC; um Cortex-A35 é várias vezes mais lento e pode ficar sem folga. Se `under`
subir com `fps` em 60, o gargalo é a `saturn-sound`, e não o SH-2 nem a GPU.

**O que o PC não prova:** a velocidade no console, o `panfrost` e a placa de som. As corridas longas usam uma
versão x86_64 com o interpretador e não valem para o recompilador ARM, que foi testado sob a QEMU.

## Achados da 2.1

Aport `aports/libretro-yabause/`, só `armv7`. Tudo abaixo foi provado no PC, com o core armv7 sob a QEMU.
A velocidade no console e a saída de som real são da 2.2.

**Base: `libretro/yabause` no commit `80f30ebb` (GPL-2.0 ou posterior).** Outras lidas e recusadas:
| Projeto | Motivo |
|---|---|
| `yabasanshiro` e `yabasanshiro-pirry` | os dois chips de vídeo exigem OpenGL ES 3; o `lima` só tem o 2 |
| Kronos | desenho por OpenGL 4.3 de computador |
| Beetle Saturn | preciso, mas sem recompilador: pesado demais para o Cortex-A7 |
| Ymir | GPLv3 e C++ de computador; serviu só de referência |

Peças de fora: `libchdr` 0.3.0 (BSD, com zstd, LZMA e dr_flac) no lugar da cópia antiga. O resto são
patches nossos sobre a base.

**Recompilador (patch 0001).** O do Ari64 para ARM de 32 bits estava no código, mas morto: não era registrado
no core libretro, não compilava com o GCC de hoje, o assembly não entrava na biblioteca e chamava a memória com
assinaturas antigas. Voltou a funcionar sem relocação em código (a musl recusa) e é o padrão. O que ele não
traduz (código fora da RAM e da BIOS, instrução desconhecida) vai para o interpretador.
- Para achar erros, `tests/yabause/make_disc.py` gera discos livres com código aleatório nas duas CPUs, e o
  teste compara registradores, MACH, MACL, SR e memória de cada bloco com o interpretador. No começo, 24 de 24
  discos davam diferença; no fim, as últimas 99 sementes dão igual.
- Os erros eram do código original: `XTRCT Rn,Rn`; `LDC` e `RTE` com bits do SR que não existem; `DIV1` com
  divisor negativo; `TAS.B`, `AND.B`, `XOR.B` e `OR.B` sem o endereço; registrador perdido ou relido velho ao
  mudar de lugar; T, MACH e MACL dados como livres cedo demais, também no delay slot e no fim do bloco;
  constante que não ia para o registrador no `CMP/EQ` e no `TST` imediatos. `NEGC`, `ADDV` e `SUBV` faltavam.

**Threads (patches 0003 e 0004).** Com quatro núcleos:
| Thread | Trabalho |
|---|---|
| a do RetroArch | os dois SH-2, SCU e seu DSP, SMPC, bloco do CD e a leitura do CHD |
| `sat-vdp1-0` | desenho dos sprites e polígonos (VDP1) |
| `sat-vdp2-0`, `sat-vdp2-1` | camadas de fundo e composição do quadro (VDP2), em faixas de 32 linhas |
| `sat-sound` | 68000 e SCSP |

As threads da base liam registradores e memória que o jogo mudava, e a imagem dependia da sorte. Agora cada
trabalho leva uma cópia do que lê, e a emulação espera onde o jogo veria o resultado.
**As threads não mudam o resultado:** imagem, som e RAM são iguais em todos os quadros, com e sem elas.

**Recompilador contra interpretador:** nos discos livres, em 3.000 quadros, imagem, som e RAM são iguais em todos
(`tests/yabause/run_tests.sh`). Em programas grandes, que não esperam só pelo quadro, há diferença de tempo:
- O interpretador pula laços de espera, e o recompilador não. É a causa da primeira diferença achada; sem o
  pulo, os quadros com imagem diferente caem de 483 para 15 em 2.500.
- O interpretador para na instrução em que acaba a fatia de tempo, e o recompilador, no fim do bloco. No fim do
  quadro, um pode estar um passo à frente num laço de cópia: diferem o contador e o byte que está sendo escrito.
- Nos dois casos a RAM volta a ficar igual poucos quadros depois, o que um erro de conta não faria. Uma
  animação pode sair um ou mais quadros antes ou depois.

**Erros da base que não eram do recompilador:**
- Disco de região de 50 Hz rodava em tempo de 60 Hz e era anunciado como 50: jogo lento e som fora do tom
  (patch 0006).
- As faixas de áudio do CD só tocavam com um filtro ligado ao leitor e espaço no buffer: o programa que
  desliga o filtro antes da música ficava mudo (patch 0007).
- Disco ausente ou estragado virava um leitor vazio, e o jogador caía no menu da BIOS. Agora o core recusa a
  abertura e diz o motivo no log (patch 0008).
- O save state não guardava o 68000, os buffers do CD, o watchdog e as duas telas do VDP1 (patch 0005).

**Disco europeu nos dois consoles (decisão do usuário, 2026-12-28):** roda na velocidade nativa, 50 Hz. O
emulador do R36S rodava qualquer disco a 60, 20% rápido demais, e por isso o mesmo jogo parecia lento no GA36.
Agora ele segue a região do disco, com a mesma regra do core do GA36 (`yabasanshiro-standalone`, patch 0009); um
save state gravado a 60 continua a 50. No PC, um disco europeu mostra 50 e um americano continua em 60; falta a
prova no R36S.

**Opções do core:** `yabause_sh2_core` (`dynarec`; `interpreter` para comparar), `yabause_numthreads` (1 a 4;
padrão 4) e `yabause_sound_thread` (`enabled`; `disabled`). A BIOS vem da pasta `system`
(`saturn_bios.bin`, `sega_101.bin` ou `mpr-17933.bin`); sem nenhuma, vale a embutida.

**Limites conhecidos:**
- O recompilador não pula os laços de espera, como o interpretador faz. Pular é o primeiro ganho a medir na D9.
- Código escrito por um espelho da RAM (0x06100000 em diante) não invalida o já traduzido. Não vimos programa
  que faça isso.
- `.cue` com um `.bin` só e três faixas ou mais soma os tempos errado (erro da base). O formato do projeto é o
  `.chd`, que está certo.
- O `mesh` sai em grade, como na base: é a tarefa 4.2.

## Espera pelo som na luta (GA36, 2026-12-29)

**O que os contadores mostraram:** a thread principal espera o tique do som em 9,1% do tempo.

**Diagnóstico errado:** pela leitura do código, a causa seria o bloco de amostras, que atrasa o relatório de interrupções. O patch
`refused-sound-tick.patch` tirou esse atraso sem mudar o resultado: doze discos, cinco jogos por 3000 campos, e a luta, o filme e a corrida por
15000 campos iguais. No console não deu ganho: luta 82,2 e 82,2% sem ele, 82,0 e 82,0% com ele; corrida 93,2 e 92,7% contra 92,2 e 92,8%.
As esperas caíram de umas 4.900 para uns 3.800 por janela de 300 campos, mas a soma ficou igual (0,55 e 0,58 s). **O patch não entra.**

**O que o rastro do escalonador mostrou** (3 s da luta, core instalado; o rastro pesa, a velocidade da rodada não vale):

| Thread | Rodando | Pronta, sem núcleo | Dessa espera, com outro núcleo parado | Quem estava no núcleo |
|---|---|---|---|---|
| `sat-sound` | 24,3% | 13,7% | 9,1% | vídeo do RetroArch 5,1; ninguém (tempo de acordar) 3,4; principal 2,5; `sat-vdp2` 1,1 |
| principal | 87,5% | 4,0% | 2,7% | `sat-sound` 1,5; vídeo do RetroArch 0,8 |
| vídeo do RetroArch | 23,6% | 3,0% | 1,7% | principal 1,1; `sat-sound` 0,6 |
| `sat-vdp2-0` e `-1` | 71,8 e 67,8% | 1,4 e 1,0% | 0,9 e 0,5% | divididos |

- **A thread do som acorda umas 6.200 vezes por segundo e às vezes cai na fila de um núcleo ocupado.** O dono fica até o fim da fatia dele
  (2,1 ms de base), e a principal para esperando o som.
- **Falta de lugar, não de núcleo:** os quatro somam 105% parados, e em 9,1% do tempo havia outro núcleo livre.
- **Nenhum serviço do sistema pesa:** `lume-logd` tira 0,3 ponto do som. `sh`, `dropbear` e parte do `kworker` são da própria medição.
- Que essa espera seja a mesma dos contadores ainda é uma hipótese: os tamanhos batem (uns 10% e 9,1%), falta mudar uma e ver a outra.

**Fatia curta só na thread do som (recusada em 2026-12-30, nas duas formas):** a própria thread pede ao escalonador uma fatia de 0,1 ms com
`sched_setattr`. Não é tempo real, a prioridade fica igual e não precisa de permissão. No PC, cinco jogos por 3000 campos iguais.

Com o core de medição (mesma mudança, perfil antigo, em que só a thread do som ficou sem perfil):

| Medida no GA36 | Core da imagem | Fatia curta |
|---|---|---|
| Luta, velocidade | 81,8 e 81,6% | 83,9 e 83,0% |
| Corrida, velocidade | 93,0% | 92,8% |
| Tiro 3D, velocidade | 89,1% | 89,3% |
| 2D europeu, velocidade | 96,5% | 96,6% |
| Filme, velocidade (dois pares) | 89,0 e 89,3% | 88,1 e 89,1% |
| Luta, espera da principal pelo tique, por janela | 0,57 s | 0,40 s |
| Luta, `sat-sound` pronta sem núcleo (rastro de 6 s) | 14,5% | 9,6% |
| Luta, thread do ALSA pronta sem núcleo (rastro de 6 s) | 2,4% | 2,1% |
| Filme, períodos de som em silêncio, por segundo | 8,9 e 8,7 | 8,3 e 8,5 |
| 2D europeu, idem | 5,6 | 5,7 |

- A espera pelo tique e a do escalonador caíram juntas, o que apoia a hipótese acima.
- **O filme, nesses dois pares, ficou 0,55 ponto abaixo**, com ruído de 0,5. A diferença estava na primeira linha de cada amostra, logo após
  carregar o state. A regra da rodada seguinte foi fixada antes dela: amostra a partir de 15 s depois do state, B não mais de 0,5 abaixo.
  Deu 89,95% nos dois (90,1 e 89,8 sem a fatia, 90,0 e 89,9 com ela).

Com o core final (perfil treinado de novo), GA36, 2026-12-30:

| Cena | Core da imagem | Core final | Média |
|---|---|---|---|
| Luta, quatro pares | 79,9, 82,1, 79,3 e 78,5% | 83,3, 81,2, 83,6 e 84,4% | 80,0 → **83,1%** |
| Filme, dois pares, a partir de 15 s | 90,1 e 89,9% | 89,9 e 90,5% | 90,0 → 90,2% |
| Corrida, um par, a partir de 15 s | 91,0% | 90,7% | |
| 2D europeu, um par, a partir de 15 s | 96,4% | 96,4% | |
| Tiro 3D, dois pares, a partir de 15 s | 93,0 e 92,4% | 91,7 e 92,4% | 92,7 → **92,05%** |
| Tiro 3D, períodos de som em silêncio, por segundo | 6,4 e 6,6 | 7,0 e 6,9 | |
| Luta, períodos de som em silêncio, por segundo | 13,4, 12,9, 13,6 e 14,1 | 11,0, 12,2, 12,0 e 11,4 | 13,5 → 11,7 |

- **A luta precisou de quatro pares:** nos dois primeiros a média subiu 1,25, mas as rodadas se cruzavam, com 2 pontos entre rodadas do mesmo
  core. A conta dos outros dois foi fixada antes: contam as oito rodadas, média mais de 0,5 acima e três dos quatro pares ganhos. Foram três.
- **Viés conferido depois:** o core da imagem pegou mais vezes o primeiro segundo após o state. Sem essas linhas, nos dois, o ganho é de 3,0.
- **O tiro reprova:** a regra era não mais de 0,5 abaixo, com um segundo par se o primeiro falhasse e os dois contando. Deu 0,65. Pode ser
  ruído, mas a conta estava fixada antes.
- **Hipótese, não medida:** o tiro não pede as interrupções do som, a emulação não espera cada linha, e a fatia curta só faz a thread do som
  interromper as outras. A segunda forma, abaixo, partiu dela.
- **No PC:** cinco jogos por 3000 campos e doze discos iguais em imagem, som e RAM; nenhuma função sem perfil; o pacote dá o mesmo código de
  máquina do core medido.
- **Risco:** um kernel que recuse o pedido deixa tudo como era e escreve uma linha no log. Antes do Linux 6.12 o pedido não faz nada.
- **No R36S não vale medir:** o YabaSanshiro roda o som no relógio dele (`scsp_main_mode = 1`) e, pelo código, a emulação não espera o som a
  cada linha. A fatia atacaria uma espera que lá não existe.

**Segunda forma, também recusada (`refused-short-turns.patch`):** a fatia só enquanto o jogo pede as interrupções do som (`mcieb`), que é
quando a emulação espera cada linha. Liga na hora e desliga depois de cerca de 1 s sem o pedido. No PC, tudo igual outra vez; luta e corrida
ligam uma vez e não desligam, os outros jogos e discos nunca ligam, e no console foi assim também. GA36, perfil treinado de novo:

| Cena | Core da imagem | Segunda forma | Regra | |
|---|---|---|---|---|
| Luta, dois pares | 81,2 e 82,1% (81,65) | 83,0 e 81,1% (82,05) | mais de 0,5 acima | **reprova: 0,4** |
| Corrida, um par | 91,1% | 90,2% | não mais de 0,5 abaixo | **reprova: 0,9** |
| Tiro 3D, dois pares | 92,5 e 92,7% (92,6) | 92,3 e 92,4% (92,35) | não mais de 0,5 abaixo | passa |

- **Era a última tentativa, com a regra fixada antes.** O core da imagem fica como está.
- **O ganho da luta é incerto:** nas duas formas, com o core final, a fatia ganhou quatro de seis pares.
- **O limite do método:** na luta, o mesmo core varia uns 2 pontos entre rodadas. Dois pares não decidem diferenças de 1 ponto.

## Plano: esperar menos pela thread do som (GA36, 2026-12-30, só no papel)

Só vale para jogos que pedem as interrupções do som (`mcieb`): dos cinco, luta e corrida. Os outros já trocam recados a cada 8 linhas.

**Hoje:** a thread do som é acordada a cada 2 linhas, e a interrupção chega ao jogo sempre 2 linhas depois de acontecer. Por isso a emulação
espera, a cada linha, o recado de 2 linhas antes.

**Ganho máximo, pelos dois rastros da luta com o core da imagem** (uma linha dura uns 77 µs a 82% de velocidade):

| | Tempo que some, no máximo | Pontos de velocidade, no máximo |
|---|---|---|
| Interrupção 2 linhas mais tarde (4 no total) | 3,5 e 4,7% | 3,0 e 4,1 |
| Interrupção 6 linhas mais tarde (8 no total) | 4,9 e 6,0% | 4,2 e 5,2 |
| Nenhuma espera | 10,7 e 10,6% | 9,8 |

- A conta supõe que todo sono da thread principal é espera pelo som. Há outros (vídeo, disco), então o valor real é menor.
- **Acordar metade das vezes** soma no máximo 1,6 ponto: o patch `0022`, que tirou o dobro de acordadas, deu uns 3 na luta.
- **O que esperar de verdade: 1 a 3 pontos**, uma estimativa. A fatia curta tirou 2,8% do tempo de espera e o ganho não se confirmou.
- Corrida: sem rastro, ganho desconhecido.

**Dois caminhos, nesta ordem:**

1. **Esperar acordado por mais tempo, sem mudar resultado nenhum.** A thread principal já olha 200 vezes antes de dormir. Metade dos sonos dura menos
   de 38 a 50 µs, e ela passa 4,4% do tempo pronta, sem núcleo, depois de acordar. Olhar por até uns 50 µs evitaria parte disso.
   Teto: ~~esses 4,4%, uns 3,8 pontos~~ **1,3 ponto, ver a correção no fim.** Risco: calor, porque é CPU gasta à toa, e a luta já roda a 66 a 70 °C.
2. **Interrupção em 4 linhas, acordando a cada 4.** Só se o primeiro não bastar. 8 linhas só se 4 não bastarem, e com nova decisão.

**O que o caminho 2 muda na máquina emulada:** a interrupção chega 0,25 ms depois de acontecer, em vez de 0,13 ms. O atraso é fixo e não acumula. Número e
ordem não mudam no processador de som, mas o jogo reage mais tarde e a sequência seguinte deixa de ser igual à de hoje.

**Prova no PC:**

- **Caminho 1:** a de sempre, cinco jogos e doze discos iguais em imagem, som e RAM.
- **Caminho 2:** a igualdade não serve. Em vez dela:
  - cada interrupção com o número, a linha em que aconteceu e a em que chegou: nenhuma perdida, trocada ou com atraso diferente de 4;
  - com e sem threads, iguais entre si;
  - luta e corrida por 5 minutos: mesma duração da música, sem desvio que cresça, e sem travar;
  - save states feitos hoje abrem e seguem; estados novos abrem no core de hoje;
  - filme, tiro e 2D iguais aos de hoje, porque não pedem as interrupções.
- **Falta um disco de teste.** Os doze nunca pedem essas interrupções: contei zero em todos. Eles não provam nada aqui. Fazer um que use o
  temporizador do som para interromper o processador principal e escreva na tela quando cada uma chegou (`tests/yabause/make_disc.py`).
- **Antes de tudo,** contar em quais discos do acervo de teste o jogo pede as interrupções, para escolher mais dois ou três para a prova.

**Método com menos ruído:**

- **O de hoje não serve para 1 ponto.** As seis rodadas do core da imagem na luta, nesta noite, foram de 78,5 a 82,1%: desvio de 1,5 ponto.
  Para separar 1 ponto seriam umas 18 rodadas de cada core.
- **Tempo de CPU por quadro não mede isto:** a espera é tempo fora do núcleo, e o caminho 1 até aumenta a CPU. Fica como medida de apoio.
- **Proposta: o tempo para emular um trecho fixo.** Do save state, sem botões, o jogo emulado é sempre o mesmo. O core marca a hora no campo 120 e
  no campo 1320 depois do state; os mesmos 1200 campos em todas as rodadas. A janela de 20 s de hoje começa e acaba em pontos diferentes da
  luta, e o registro de 5 em 5 s às vezes pega o carregamento.
- **Provar o método antes de usar:** quatro rodadas do mesmo core. Só serve se o desvio ficar em 0,5 ponto ou menos. Uns 7 minutos no GA36.

**Ordem e custo (tempo de máquina):**

1. PC: marca de tempo por campos nos dois cores e contagem dos discos que pedem as interrupções. Uns 20 min.
2. GA36: prova do método, 7 min. Se o desvio passar de 0,5, parar aqui.
3. PC: caminho 1, treino e comparação, 30 min. GA36: luta e corrida, dois pares cada, 15 min, com a temperatura anotada.
4. Só com nova decisão: disco de teste e caminho 2.

**Regra proposta:** entra com média de 1 ponto ou mais na luta, corrida, filme, tiro e 2D não mais de 0,5 abaixo, e temperatura média da luta não mais
de 1 °C acima. Contam todas as rodadas.

**Decisão da coordenadora (2026-12-30):** só o caminho 1, e só depois que o GA36 tiver o cartão novo.

- Primeiro a prova do método, com os mesmos 1200 campos. Se o desvio passar de 0,5 ponto, parar.
- Junto com a velocidade, medir temperatura e clock ao longo de 5 minutos. **Se o clock cair por calor, não entra.**
- O caminho 2 fica no papel.

**Correção do teto do caminho 1 (2026-12-30, à tarde): 0,4 a 1,3 ponto, não 3,8. Parado antes do código.**

O erro: os 4,4% somavam também as vezes em que a thread principal perde o núcleo sem ter dormido. Voltar de um sono custa só 2,2 a 2,7%. E mais de
metade disso não se ganha olhando por mais tempo. Os mesmos dois rastros da luta, por onde estava a thread do som quando a principal dormiu:

| Thread do som | Sonos por segundo | Dormindo | Voltando | Olhar por mais tempo ajuda? |
|---|---|---|---|---|
| Rodando em outro núcleo | 392 e 371 | 0,8 e 0,7% | 0,8 e 0,7% | sim: 0,4 a 1,3 ponto, conforme o limite |
| Pronta, no mesmo núcleo da principal | 433 e 254 | 1,4 e 0,8% | 1,6 e 0,9% | **não, atrapalha:** a principal segura o núcleo de que o som precisa |
| Pronta, na fila de outro núcleo | 59 e 66 | 5,7 e 6,4% | 0,3 e 0,6% | não: metade dura mais de 330 µs, e 10% mais de 2 ms |

- **A perda grande é a última linha,** umas 60 vezes por segundo: o som espera a vez atrás de outra thread. É o que a sessão `gpu-driver` mediu,
  e o que a fatia curta atacava. Olhar por mais tempo não toca nisso.
- **Como não piorar a espera do som, se um dia for feito:** olhar só enquanto a conta de comandos da thread do som anda, sinal de que ela roda em
  outro núcleo, e dormir se ela parar por uns 30 µs.
- A corrida não tem rastro. O tiro, o filme e o 2D não esperam linha a linha.
- **Regra da coordenadora: teto abaixo de 2 pontos, parar.** Para ver 1 ponto seriam precisas muitas rodadas, por um ganho que mal se nota.

## Estudo: fluidez na luta (GA36, 2026-12-30, sem código no core)

A luta mostra 7 a 10 imagens novas por segundo. Cada uma custa uns 140 ms de CPU, em duas threads, e leva 86 ms do começo ao fim. As duas já
dividem o trabalho por camada e por faixa, e usam 81% do tempo em que uma imagem está aberta: quase todo o ganho possível está em gastar menos,
não em dividir mais.

**De onde vêm os números:** a parte de cada etapa é o perfil do console, de 2026-12-29. As contagens são do PC, numa cópia do core com
contadores e o SH-2 interpretado, uma imagem a cada 6 campos, numa partida e na demonstração. Tempos do PC só comparam etapas entre si.

| Etapa | Parte | Por imagem | O que se contou |
|---|---|---|---|
| Fundos (VDP2), com os pontos que gravam um a um | 48% | uns 68 ms | dois dos três fundos vão **inteiros** pelo caminho lento |
| Mistura das camadas | 20% | uns 28 ms | sem transparência nesta cena: já é a mistura simples |
| Polígonos (VDP1) e limpeza | 14% | uns 19 ms | 5.400 a 7.000 linhas, **todas** pelo caminho antigo |
| Camada dos polígonos e janela | 7% | uns 9 ms | cobre 5 a 14% da tela |
| Fundo girado | 4% | uns 6 ms | sem os pontos, que estão na primeira linha |
| Limpar memória e resto | 7% | uns 10 ms | |

- **Por que é lento:** a luta usa 704 x 448, a resolução alta do Saturn. O jogo encolhe os dois fundos maiores (0,87 e uns 0,52), e o caminho rápido só aceita
  o tamanho normal. E o quadro dos polígonos tem 8 bits por ponto, enquanto o caminho rápido das linhas só aceita 16.
- **Desenhado e coberto depois:** um fundo cobre a tela inteira e só 24 a 29% dele aparece. Do outro, de 62 a 68%, aparece um terço à metade.
- **Repetido:** na partida, 83 a 96% dos pontos da imagem são iguais aos de 6 campos antes; na demonstração, com a câmera andando, 35 a 48%.

**Três propostas, todas gerais.** O teto supõe que o desenho é o único limite das imagens.

| | Proposta | Teto por imagem | Imagens novas | Risco à imagem | Tamanho |
|---|---|---|---|---|---|
| 1 | Caminho rápido para fundos com zoom, célula por célula | uns 45 ms dos 140 | até 1,5 vez | nenhum: tem de dar os mesmos pontos | médio, um patch no `vidsoft.c` |
| 2 | Caminho rápido das linhas também com 8 bits por ponto | uns 11 ms | 1,1 vez | o mesmo | pequeno a médio, estende o `0012` |
| 3 | Mistura simples por linha, e não ponto a ponto por camada | menos que 28 ms, **não medido** | a medir | o mesmo | médio, no `titan.c` |

- **De onde vem o teto da 1:** o mesmo fundo, nos mesmos campos, pelos dois caminhos: o rápido gasta 3,6 a 4,4 vezes menos no PC quando o fundo enche a
  tela, com imagem, som e RAM iguais em 8000 campos. Aplicado aos uns 61 ms dos dois fundos. Com zoom o ganho deve ser menor, e no console a razão pode ser outra.
- **O teto da 2** vem do `0012`: a thread dos polígonos gastou de 5 a 6 vezes menos noutro jogo, com 16 bits. Aqui, sobre os 14 ms das linhas.
- **1 e 2 juntas:** 140 para uns 84 ms, no máximo 1,7 vez as imagens. Uma estimativa prudente é 1,3 vez.
- **Calor:** o desenho começa outra imagem assim que acaba a anterior. O ganho vira mais imagens, com CPU parecida. Medir mesmo assim.
- **Quem mais ganha:** todo jogo com fundo ampliado ou reduzido, ou em resolução alta. Corrida, tiro, filme e 2D já usam o caminho rápido, e não devem
  mudar: a prova deles é não piorar.
- **Fora, por enquanto:** pular o que fica coberto (a proposta 1 já tira a maior parte desse custo) e uma terceira thread de desenho (calor).

**Prova de cada uma:** cinco jogos e doze discos iguais em imagem, som e RAM; linhas sorteadas pelos dois caminhos, ponto a ponto, como no `0012`; e no GA36,
imagens novas e velocidade nos mesmos campos. **Falta um roteiro:** o de 3000 campos da luta no PC só chega ao título. O da prova tem de entrar na partida.

**A thread de vídeo do RetroArch na luta:** 23% de um núcleo, uns 23 ms por imagem nova, e ela **redesenha imagem repetida**.

- Quando o core não manda imagem, `video_thread_wrapper.c` acorda a thread do mesmo jeito e entrega a imagem guardada. Ela é mandada de novo à GPU.
- São uns 49 envios por segundo para 10 imagens novas: uns 80% são repetidos.
- Uns 70% do tempo da thread estão num trecho só do driver, de 1 KB. Parece a cópia da imagem para a textura; falta o nome da função.
- **Teto:** não reenviar a repetida tiraria uns 13% de um núcleo, da thread que mais segura o som.
- O driver `gl` já aceita "sem imagem" e pula o envio; só a thread nunca o avisa.
- **Risco:** os filtros que misturam o quadro anterior contam com a repetida para avançar. A mudança vale para todos os sistemas, e é da coordenadora.

## Afinidade das threads na luta (GA36, 2026-12-30, plano da medida)

Quem segura o som é, na maior parte, a thread de vídeo do RetroArch: 3,2 e 3,9% do tempo. As duas de vídeo do Saturn somam 1,3 e 0,9%.

| Arranjo | Teto na luta | Preço |
|---|---|---|
| **X:** principal e som nos núcleos 2 e 3; vídeo do RetroArch nos 0 e 1; o resto solto | 3,1 e 4,1 pontos | pequeno |
| **Y:** principal e som nos núcleos 2 e 3; todo o resto nos 0 e 1 | 5,8 e 7,2 pontos | em 32 a 34% do tempo o resto quer mais de dois núcleos |

- **Medida nova:** o tempo dos mesmos 1200 campos depois do save state, e as imagens começadas neles, lidos de fora na memória do core instalado.
  Nada muda no core.
- **Regra, fixada antes:** primeiro duas rodadas iguais. Se diferirem mais de 1 ponto, parar.

### Resultado da afinidade (GA36, 2026-12-30, 13h44 a 13h59, core instalado, 1200 MHz)

| Arranjo | Rodadas | Velocidade | Imagens novas por s | Trechos de silêncio por s |
|---|---|---|---|---|
| Hoje | 4 | 80,7 a 81,1% | 9,76 a 9,85 | 13,6 a 14,0 |
| X | 2 | 73,9 e 73,9% | 8,16 e 8,16 | 18,0 e 18,1 |
| **Y** | 2 | **88,1 e 88,2%** | 9,59 e 9,64 | **9,1 e 9,1** |

- As rodadas de hoje variam 0,4 ponto: o método distingue. No fim de cada uma, todas as threads estavam nos núcleos certos.
- **X recusado:** pior em tudo. As duas threads de desenho soltas disputam os núcleos 2 e 3 com a emulação, que não pode mais sair deles.
- **Y ganha 7 pontos na luta**, com 2% menos imagens novas. É um jogo só: falta saber se perde quem tem mais threads de desenho pesadas.
- **Próxima visita:** hoje contra Y nos cinco jogos, com o core novo em RAM. Critério da coordenadora: 2 pontos ou mais na luta, nenhum outro perde mais de 1
  ponto nem ganha falhas de som, e as imagens novas não caem mais de 3%.

## Desenho da luta mais barato: patches 0023 a 0025 (2026-12-30, provado só no PC)

| Patch | O que faz | O que fica no caminho antigo |
|---|---|---|
| `0023` | conserta dois pontos do `0018` | |
| `0024` | camadas com zoom, zoom por linha ou mosaico, célula por célula | só as de "bad cycle" (nomes de padrão atrasados) |
| `0025` | linhas rápidas do VDP1 com 8 bits por ponto e no quadro entrelaçado | o modo de cor 7 e as contas raras de 16 bits |

- **Os defeitos do `0018`**, achados pelo teste sorteado: com deslocamento por linha, até 7 pontos vinham da célula errada onde a camada recomeça; e uma
  célula escondida por janela podia mudar a prioridade das linhas seguintes. Os cinco jogos dão a mesma imagem com e sem o conserto.
- **Prova sorteada:** `tests/yabause/layers.py`, 16.000 camadas com registros sorteados, e `lines.py`, 3.000.000 de linhas: os mesmos pontos.
- **Prova nos jogos:** os cinco e uma partida da luta, 37.700 campos, com a mesma imagem, som e RAM do core instalado. Nenhuma linha dessas cenas cai no caminho antigo.

Tempo de CPU de uma imagem no PC, as duas cópias lado a lado, duas vezes (parte do que custava antes):

| Cena | Imagem inteira | Fundos |
|---|---|---|
| **Partida da luta** | **0,47** | 0,29 |
| Demonstração da luta | 0,92 e 1,00 | 0,87 e 0,96 |
| Filme | 0,90 e 0,92 | 0,77 e 0,81 |
| Corrida | 0,96 e 0,98 | 0,93 e 1,00 |
| Tiro | 1,00 e 1,02 | 0,98 e 1,03 |
| 2D leve | 1,01 e 1,02 | 1,03 e 1,03 |

- **O que quase deu errado:** a primeira forma do conserto testava a janela em todos os pontos, e a camada da corrida custava o dobro. Agora os pontos
  abertos de uma janela retangular ficam guardados de uma linha para a outra.
- **O 2D leve** não tem janela, zoom nem deslocamento, e o caminho dele é compilado à parte, sem os testes novos. O resto, 0,97 a 1,03 conforme o build,
  é do tamanho da variação entre rodadas. Quem decide é o GA36, com o perfil novo.
- **O R36S não ganha:** o emulador de lá desenha pela GPU (OpenGL ES) e não usa o `vidsoft.c`.

**A proposta 3 (mistura por linha), medida num teste à parte:** com a mesma imagem, 1,0 vez sem instruções vetoriais e 1,5 vez com elas, no PC. Dos 28 ms do
console sairiam uns 9 no melhor caso, e ali a memória deve limitar mais. **Não vale agora.** O teste para o GA36 está pronto e leva segundos.

**Item 4, pular os pontos cobertos (só a conta):** dá para fazer sem mudar o resultado apenas quando a mistura é a simples: sem transparência, sombra, prioridade por
ponto nem tela de linha. Aí o ponto de cima decide sozinho.

- **Teto:** depois do `0024` os fundos são 40% do custo da imagem no PC. Uns 60% dos pontos deles ficam cobertos, então seriam no máximo uns 20% da imagem.
- **Preço:** o fundo de trás teria de esperar o da frente. Hoje as duas threads os desenham ao mesmo tempo, e essa espera come boa parte do ganho.
- **Leitura:** deixar para depois de medir o `0024` e o `0025` no console.

**Medido no GA36 (2026-12-30, 16h00 a 17h23; tabela em `docs/tuning/ga36.md`):** só o core novo dá 27% mais imagens novas na luta (9,5 para 12,1 por segundo), na mesma
velocidade. Com o RetroArch 0038 junto, 14,0 por segundo e 85,6% da velocidade. O teto previsto para os patches 0024 e 0025 era 1,7 vez e a estimativa prudente, 1,3.

- **O perfil precisou de uma partida:** o treino só com a demonstração quase não tinha camada com zoom. O do `pkgrel 7` a inclui.
- **O core novo esperou:** o som do 2D leve piorou em duas visitas (de 4,7 a 5,7 para 5,8 a 6,2 trechos de silêncio por segundo). O silêncio somado é igual, em mais pedaços. Ele
  ficou fora até a decisão do usuário (abaixo).
- **Afinidade Y:** ganha 3,5 pontos na luta sobre B, mas passa do limite de imagens novas no tiro e no 2D. Ligada sempre, não entra.

**O som do 2D leve, por dentro (GA36, 2026-12-30, 18h21 a 18h51):** quatro cores em três rodadas cada. A é o instalado e N o novo; P tem o desenho antigo e o resto com o perfil novo; Q tem o desenho novo
e o resto com o perfil antigo.

| | A | P | Q | N |
|---|---|---|---|---|
| Trechos de silêncio por segundo, no contador | 5,7 / 5,3 / 5,1 | 5,4 / 5,7 / 5,1 | 5,7 / 5,8 / 5,7 | 6,0 / 5,8 / 6,0 |
| Sem o acaso do começo da medida (simulado) | 5,67 | 5,50 | 5,97 | 6,04 |

- **A diferença vem do desenho** (`vidsoft.c`), não do perfil dos outros arquivos. O desenho novo tira parte dos campos muito longos e dos muito curtos, e o mesmo silêncio sai em mais pedaços, menores.
- **O som real,** copiado do que foi para a placa em 25 s da mesma cena: A 5,4 pedaços e 33,1 ms de silêncio por segundo; N 6,1 pedaços e 32,3 ms. Acima de 8 ms, A 0,76 e N 0,48 por segundo.
- **Escuta às cegas:** o usuário ouviu os dois trechos, no mesmo volume e sem saber qual era qual, e respondeu que são iguais. É uma pessoa, uma cena e uma escuta.
- **Decisão do usuário (2026-12-30, dada à sessão coordenadora):** o core novo entra no GA36. Pelo critério numérico, fixado antes da medida, ele estava reprovado: as três rodadas de N ficaram acima das
  três de A. O usuário o aceitou assim mesmo depois da escuta às cegas sem diferença. P e Q eram só de teste e não entram.
- **A falha de fundo é a velocidade:** os dois cores fazem 96,5% nessa cena, e o que falta vira silêncio. O conserto é chegar a 100%.

**O que segura o 2D europeu em 96,5% (2026-12-30):** em 29 rodadas com quatro cores o ritmo é sempre 48,2 campos por segundo, e o erro não se acumula: algo o regula.

- **Não é a tela (refutado no GA36, 19h45 a 19h57):** com o RetroArch sem esperar a tela, o que o log confirma, a velocidade foi 96,44, 96,39 e 96,57% contra 96,34, 96,33 e 96,37%, com o mesmo som. Que
  48,24 fosse 7/8 da tela era coincidência.
- **É a regra que pula imagens (patches 0017 e 0020):** o core soma o atraso e esquece 1/16 dele por campo. Refeita a conta nos rastros, as decisões batem: com mais de 20 ms de atraso, 5% dos campos têm
  imagem e o campo seguinte leva 11 ms; com menos de 3 ms, 95% têm imagem e ele leva 29 ms. O atraso para em uns 12 ms, e 1/16 disso são os 0,75 ms por campo que faltam para os 100%.
- **Consequência:** num jogo com folga, código mais rápido vira imagem, nunca velocidade.
- **Decisão (patch 0026):** esquecer 1/128 enquanto o atraso é menor que um campo e meio, e 1/16 acima disso. O modelo sorteia campos dos rastros e simula a fila do som. No 2D ele acerta
  a regra de hoje (96,4%, 31,8 imagens e 6,0 silêncios por segundo).

| Jogo | Velocidade prevista, antes e depois | Medida no GA36, antes e depois |
|---|---|---|
| 2D europeu | 96,4 e 99,7% | 96,6 e 99,7% |
| Tiro | 92,9 e 95,8% | 92,8 e 96,3% |
| Filme | 89,6 e 90,2% | 91,0 e 91,9% |
| Luta | 80,8 e 80,9% | 85,4 e 85,7% |
| Corrida | sem previsão | 93,1 e 96,2% |

A previsão partiu dos rastros do core anterior; a medida é com os patches 0023 a 0025 e o RetroArch r143. As imagens novas ficam a menos de 2% das de antes (`docs/tuning/ga36.md`).

- **Corrida:** o modelo erra a regra de hoje (87% contra 90% medidos no mesmo trecho). Para ela só valeu o console.
- **Recusado no modelo:** esquecer menos em qualquer atraso. O filme cairia de 25,6 para 17,7 imagens por segundo ou menos, sem ganhar velocidade.

**O segundo SH-2 procurava seus blocos na gaveta errada (patch 0027, 2026-12-30):** um salto para endereço que só se conhece na hora procura o bloco traduzido numa tabela. O `get_addr`,
em C, escolhe a gaveta com um ou-exclusivo das duas metades do endereço; a parte em assembly do ARM somava o bit que marca o segundo SH-2. Com o bit 16 do endereço ligado a soma vai um, e metade da RAM
era procurada na gaveta errada. O jogo não errava: a busca falhava e percorria a lista de blocos da página.

Contado no PC, por campo, na janela com mais buscas de cada jogo:

| Jogo | Buscas perdidas, antes e depois | Passos na lista, antes e depois |
|---|---|---|
| Tiro | 588 e 0 | 156.721 e 4 |
| Luta | 461 e 0 | 40.096 e 43 |
| Corrida | 107 e 0 | 7.741 e 12 |
| Filme | 11 e 1 | 2.345 e 67 |
| 2D europeu | 3 e 3 | 143 e 143 |

- **Depende da cena:** em boa parte da mesma partida da luta quase não há busca perdida.
- **Igual ao core da imagem** em imagem, som e RAM, campo a campo: cinco jogos, a partida de 8000 campos e doze discos com e sem threads. O perfil de compilação não muda, porque nenhuma função em C mudou.
- **No GA36 (2026-12-31):** a luta vai de 85,1 para 91,9% de velocidade, com menos silêncios no som; o tiro fica na mesma velocidade com 11 pontos a menos de um núcleo (`docs/tuning/ga36.md`).

**Recusado: conferir a espera com menos registradores (0028, 2026-12-31).** Num laço de espera conhecido, só os registradores que ele usa eram copiados e comparados. Igual ao core da imagem no PC em
tudo, com o perfil treinado de novo, mas no GA36 não somou nada ao 0027 na luta: 92,0 contra 92,3% na comparação direta, e o critério era 1 ponto.
O patch está em `refused-cheaper-wait.patch`, para aplicar sobre o 0027.

**Recusado: menos trabalho por fatia (0030, 2026-12-31).** Um campo tem 2630 fatias, e em cada uma o core chamava temporizadores, DMA, CD e SMPC mesmo sem nada a vencer, e copiava 88 valores de rolagem por
linha para usar 2. O patch confere antes de chamar e copia só o que a linha usa. No PC é igual ao core da imagem em imagem, som e RAM. No GA36 o filme ganha 1,2 ponto e a luta 0,6; o tiro ficou 0,27 abaixo,
com duas rodadas de cada. Regra fixada antes da repetição: na média de seis rodadas de cada lado, entra se o tiro ficar no máximo 0,15 ponto abaixo e os silêncios não subirem mais de 0,2 por segundo.
Com as seis, o tiro ficou 0,21 abaixo e os silêncios subiram 0,23: passou dos dois limites. O patch está em `refused-less-work-per-slice.patch`, para aplicar sobre o 0027.

**Por que o tiro não ganha com menos trabalho (GA36, 2026-12-31, 10h33 a 10h51, dois cores com um contador nas esperas, 2+2 rodadas).** Tempo da emulação nas threads do VDP2, últimos ~25 s de cada rodada:

| | Imagem | Com o 0030 |
|---|---|---|
| Tiro, dormindo | 12,2 e 12,3% | 14,4 e 14,5% |
| Tiro, ajudando a desenhar | 4,0 e 4,1% | 4,6 e 4,7% |
| Luta, dormindo | 0,1 e 0,0% | 0,7 e 0,6% |

- O número de esperas quase não muda; o que cresce é a duração, de ~5,7 para ~6,7 ms por imagem nova. A emulação chega mais cedo e o desenho ainda não acabou. Pelo VDP1 não se espera nada.
- Isso explica o tiro não ganhar, mas não os 0,2 ponto que ele perde.
- **Três lugares esperam o desenho:** o fim da imagem (`VIDSoftVdp2DrawEnd`), que segue adiante se o jogo está mais de um terço de campo atrasado; o começo de uma lista do VDP1 no buffer que a imagem ainda lê
  (`VidsoftStartList`); e quem precisa do buffer pronto (`VidsoftNeedFrameBuffer`). Os dois últimos esperam sempre. O contador não separa os três.
- **Antes de qualquer regra nova, contar por lugar.** O teto é pequeno: o tiro está a 96%, então faltam 4 pontos, e com o jogo em dia parte da espera só troca de lugar com a espera do som.

**Proposta, só no papel (2026-12-31): esperar a imagem no fim do intervalo vertical, não no começo.**

1. **O que a emulação pode mudar enquanto o desenho lê.** Do VDP2, nada: a imagem já é feita de uma cópia, tirada no começo do campo (`VidsoftTakeFrame`).

   | Dado | Hoje |
   |---|---|
   | VRAM do VDP2, 512 KB | cópia só das páginas de 4 KB escritas |
   | CRAM, 4 KB, e a paleta pronta | cópia inteira por imagem |
   | Registros, um conjunto por linha (270) | cópia inteira por imagem, ~78 KB |
   | Lista e VRAM do VDP1 | cópia por lista, só das páginas escritas |
   | **Buffer do VDP1 que a imagem mostra** | **sem cópia: quem for desenhar ou escrever nele espera** |

   A cópia é uma só. A imagem seguinte só pode começar quando a anterior acabou; esse é o limite de verdade, e ele cai no começo do campo seguinte (`Vdp2VBlankOUT`).
2. **A mudança.** O desenho começa no início do campo e a espera vem no `Vdp2VBlankIN`, umas 39 das 263 linhas antes de a cópia fazer falta. Sem essa primeira espera, a emulação segue pelo intervalo vertical, e a
   conferência que já existe no `Vdp2VBlankOUT` entrega a imagem. O atraso da imagem é de no máximo esse intervalo, ~2,5 ms. A chamada do frontend termina logo depois do `Vdp2VBlankOUT` (`yabause.c`,
   `oneframeexec`), então a imagem sai na mesma chamada de hoje: nenhum campo de atraso pela mudança. "Só quando já estiver atrasado" é a regra de hoje: atrasado, o jogo já não espera. A espera medida é a do jogo em dia, e é essa que a proposta muda.
3. **Preço em L2:** nenhuma cópia nova. Um terceiro buffer do VDP1 (256 KB) só entraria se a contagem mostrar que a espera vem da lista do VDP1; aí ele disputa a L2 com o resto e precisa de medida própria.
4. **Com a 0030:** se a principal deixar de parar, o tempo que ela poupa vira emulação, e o tiro pode deixar de perder. É só expectativa: medir r15, a proposta e a proposta com a 0030, nos cinco trechos.
5. **Riscos:** movimento menos regular, se a regra do atraso passar a pular outros campos; e o VDP1 que troca o buffer no intervalo vertical continua esperando. Prova no PC antes: imagem, som e RAM iguais ao
   core da imagem sem pulo de quadros, com e sem threads, campo a campo.
6. **Limites do ensaio (coordenadora, 2026-12-31):** quem acabou a tempo aparece no mesmo campo de hoje; nunca mais de um campo de atraso, nenhuma imagem perdida ou fora de ordem; o relatório traz os campos atrasados por
   segundo e os intervalos entre imagens novas nos cinco trechos. Para entrar: ganho fora do ruído no tiro e nenhum trecho pior em velocidade, som ou regularidade.
7. **Contado por lugar no GA36 (2026-12-31, 10h59 a 11h05, 2 rodadas do tiro):** a emulação dorme 8,5 e 8,7% do tempo no `Vdp2VBlankIN`, 3,9 e 3,5% no `Vdp2VBlankOUT`, e nada pela lista do VDP1 ou por quem precisa do
   buffer. Passa da metade combinada, então segue; o terceiro buffer fica descartado.
8. **Teto:** são ~15 esperas por segundo no começo do intervalo, de ~5,7 ms, e o intervalo tem ~2,5 ms: no máximo ~3,7% do tempo da principal. O resto só muda para o fim do intervalo, e a principal deixa de ajudar no
   desenho enquanto espera ali (~2,6%), o que o faz acabar um pouco depois.
9. **Medido no tiro (2026-12-31, 4+4):** 96,07 → 97,98%, silêncios 4,3 → 2,4 por segundo, imagens novas 21,6 → 23,8, intervalo mais regular (tabela em `docs/tuning/ga36.md`). Faltam corrida, filme, luta (incompleta) e 2D;
   depois, treinar o perfil de novo e só então medir com a 0030. O ganho cabe no teto de ~3,7%, mas é umas duas vezes o esperado depois dos descontos. Hipótese não provada: com mais folga a regra do atraso pula menos
   campos (há mais imagens novas, em intervalos mais curtos). Na luta não se espera ganho, porque ali a principal quase não espera o desenho.

**De que é feito o filme (2026-12-30, contado no PC na sequência que o GA36 mede):** é um vídeo pré-gravado em Cinepak com som ADPCM, pela biblioteca CPK 1.20 da SEGA, lido do disco durante a cena a ~150
setores por segundo. O segundo SH-2 só espera. Tempo do SH-2 principal, em tempo do Saturn e não do GA36:

| Parte | Do tempo |
|---|---|
| Biblioteca de CD e arquivos | 29% |
| Perguntas de estado ao leitor de CD | 22% |
| Descompressão do vídeo | 19% |
| Descompressão do som | 14% |
| Resto das bibliotecas do filme | 8% |
| Outros | 8% |

- **Trocar o Cinepak por código nosso não foi feito:** só serviria aos vídeos dessa biblioteca, e reconhecer a rotina errada estraga imagem ou RAM. O ganho em ms no GA36 não foi medido.

**Recusado: pular também os laços de espera com limite de voltas (2026-12-31).** O patch 0016 recusa um laço que compara o contador com um limite, e a ideia era pular as voltas até o limite. O código deu
imagem, som e RAM iguais nos cinco jogos, na partida da luta, nos doze discos e em sete discos novos de laços assim (`make_disc.py --waits`), com o limite estourando ~130 mil vezes. Não entrou porque quase
não há o que pular: ~10 vezes por campo na partida da luta e menos de 5 nos outros jogos e no filme. As perguntas ao leitor de CD no filme não são espera: ele já responde na primeira.

## Imagem repetida: os adversários que mudam de faixa aos saltos (GA36, 2027-01-01)

Relato do usuário: na corrida 3D, os adversários viram ou mudam de faixa rápido demais. Três causas possíveis, medidas no PC numa corrida jogada, sempre com as mesmas teclas:

| Causa | Medida | Resultado |
|---|---|---|
| Ritmo: o jogo daria mais passos de lógica do que no console | trocas de imagem do VDP1 com o fim do desenho avisado na hora, como hoje, e depois de um tempo estimado | iguais: uma a cada 3 campos, 20 por segundo. Análises e resenhas dão ~20 ao original; não é medição |
| Conta: o recompilador ou o segundo SH-2 mudaria a lógica | posição dos 39 rivais na RAM, 601 passos (30 s), recompilador contra interpretador | diferença zero |
| Imagem: o pulo de quadros | registros do GA36 de 2026-12-31, 4 rodadas | **o core desenha ~22,9 imagens por segundo e só 17,6 a 18,6 são diferentes** |

- **O core perde de 4 a 9% das imagens do jogo,** ~1 por segundo: aí tudo anda dois passos de uma vez. Cada imagem fica de 54 a 57 ms na tela, desvio de 13 a 21. Também redesenha imagens que o jogo não trocou.
  A primeira leitura, de que as repetidas tomavam o lugar das novas, **estava errada**: ver o resultado no GA36, abaixo.
- **Parte é do jogo:** um rival muda de rumo num passo só, até uns 9 graus, também no interpretador. Isso não se mexe.
- **Não foi testado** um core sem nenhum patch do Lume. Os patches que mexem na conta (0016, 0021 e 0027) só existem no recompilador, e a comparação acima os cobre.

**A regra testada e recusada** (`refused-skip-repeated-pictures.patch`): atrasado, o core não redesenha uma imagem que o jogo ainda não trocou; espera a próxima. Vale para jogos que trocam a cada 2, 3 ou 4 campos. Com a emulação em dia, ou num jogo que troca a cada
campo, nada muda. Risco: um fundo do VDP2 que ande mais vezes que os sprites passa a andar junto com eles enquanto o core está atrasado. A medida certa é a de imagens **diferentes** por segundo; "imagens novas"
conta as repetidas e vai cair.

**Prova no PC (2027-01-02), core de hoje contra a regra:**

- Pulo desligado: imagem, som e RAM iguais nos seis trechos (23.000 campos).
- Pulo ligado, com o tempo da emulação simulado: som e RAM iguais em 4.897 campos da corrida e em 3.000 de cada um dos outros quatro jogos.
- Imagens diferentes por segundo: corrida (~20 do jogo) 19,5 → 19,8; tiro (~23) 23,0 → 23,0; luta (~57), 2D europeu (50) e filme (~58) sem mudança.
- Jogo de 30 por segundo: não há um inteiro entre os trechos, mas o tiro troca a cada 2 campos em ~900 imagens. Ali nenhuma se perde, antes nem depois, e o core desenha de 2 a 4% menos imagens repetidas.
- A simulação não reproduz os saltos da corrida nem com o core de hoje. Ela mostra que a regra não piora; o ganho só o GA36 mostra.

**O número que decide, escrito antes da medida no GA36:** passos duplos por minuto na corrida, isto é, quantas vezes a tela passa de uma imagem do jogo para outra que não é a seguinte. Contados, não estimados: uma
segunda sonda lê o framebuffer da frente, que troca a cada imagem do jogo. Na conta entram 1.200 campos por rodada, 4 rodadas de cada lado. A regra só entra na imagem se:

1. a média de passos duplos cair pelo menos 25%, **e** a pior rodada da regra ficar abaixo da média de hoje;
2. a velocidade não ficar mais de 0,15 ponto abaixo, os silêncios não subirem mais de 0,2/s e o segundo mais lento não piorar mais de 1 ponto;
3. a luta (2+2) ficar dentro dos mesmos limites da linha 2 e sem mais passos duplos.

**Resultado no GA36 (2027-01-02): recusada.** Core em RAM, mesmo save state, A,B,B,A,A,B,B,A, 1200 MHz:

| Corrida, 4+4 | hoje (r15) | com a regra |
|---|---|---|
| passos duplos por minuto | 56,4 (60,9 63,5 49,0 52,1) | 58,5 (48,9 66,5 66,4 52,2) |
| imagens diferentes por segundo | 18,33 | 18,28 |
| velocidade | 96,51% | 96,43% |
| silêncios por segundo | 13,1 a 13,4 | 13,0 a 13,4 |
| segundo mais lento | 83,4% | 85,1% |

- A condição 1 não foi cumprida: os passos duplos não caíram. A luta ficou em 1+1 por falta de tempo e não dá veredito.
- **De onde vêm as perdas:** das 159 imagens perdidas nas 8 rodadas, 157 vêm logo depois de uma imagem desenhada **uma vez só e tarde**, quase sempre no último campo dela. A troca seguinte chega antes de o desenho
  acabar. As repetidas (~80 por rodada) ficam longe das perdas, e a regra quase não muda o número delas.
- **Por que começam tarde** (4 rodadas do core de hoje, 1.592 imagens do jogo; conta de atraso refeita no PC com os instantes dos campos, que contradiz 107 dos 1.848 campos desenhados):
  - o core tem dois motivos para deixar um campo sem imagem: o desenho anterior ainda está aberto (`VIDSoftPictureIsLate`) ou a emulação está mais de um campo atrasada (`since <= late / OneFrameTime`);
  - antes da primeira imagem de cada troca, o desenho aberto responde por ~853 campos pulados, e o atraso, por ~495. O atraso médio é de 1,1 campo e passa de um campo em 52% do tempo;
  - **73 das 78 perdas** têm a mesma forma: a imagem anterior só começa no último campo dela, o primeiro campo da nova é pulado pelo atraso ou pelo desenho aberto, e o desenho anterior segue aberto até a
    troca seguinte. São 2 a 3 campos abertos, quando o trabalho das duas threads do VDP2 soma ~33 ms por imagem, ou seja, cerca de um campo em cada uma.
- **O que os dados não dizem:** qual espera mantém o desenho aberto. Os registros não têm os instantes das threads. Hipótese, lida em `VidsoftStartFrame`: quando a lista do VDP1 ainda não foi desenhada, ela vira o
  primeiro serviço da imagem, e as camadas e a mistura esperam por ela. Outra: as threads esperam um núcleo.
- **Caminhos que sobram, nenhum testado:** começar cada imagem no primeiro campo dela (hoje ~38%) ou encurtar o tempo em que o desenho fica aberto.

**Fim do VDP1 avisado na hora, para outra change:** `Vdp1Draw` marca o desenho como pronto e manda a interrupção na mesma instrução em que começa; o core do R36S também não conta o tempo do VDP1. Nesta corrida não muda
nada: a lista leva de 0,2 a 0,65 campo pela estimativa e o jogo espera 3 campos de qualquer forma. Um jogo que só espera o fim do desenho poderia andar rápido demais. Nenhum outro jogo foi testado, e a correção
mexe no tempo de todos.
