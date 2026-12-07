# Proposal: lume-gpu

## Why

O usuário comparou o Lume com o sistema original de cada console e o original ganhou: no R36S, o
ArkOS (kernel 4.4 da Rockchip com o `libmali` da ARM) roda o PSP pesado e processa os shaders
melhor que o Lume (`panfrost`/PanVK do Mesa); no GA36, um shader de GBA roda a 26,7 FPS no `lima`
contra 60 no EmuELEC de fábrica (`libMali.so`, kernel 3.4; P-89). A regra do produto passa a ser
**o Lume mais rápido que o sistema original de cada console, nem que seja por pouco**, com driver
de vídeo aberto, mais eficiente, e Vulkan onde o hardware permite.

A meta é o desempenho geral, não só o da GPU (ampliação do usuário, 2026-12-03): os jogos pesados
de arcade, PSP e N64 são limitados pela CPU tanto quanto pela GPU (no GA36 o PSP pesado ocupa um
núcleo inteiro a 1200 MHz; os arcades pesados usam um dos quatro núcleos). Por isso a CPU e o
sistema (cores compilados para o processador, libc, threads, clocks, kernel e carga de fundo)
entram como frente de primeira classe, com a mesma régua e o mesmo portão do driver de vídeo.
A energia é medida e registrada em toda mudança, mas não bloqueia (decisão do usuário,
2026-12-06): a `lume-gpu` é a referência de uso máximo do hardware, e um ganho de desempenho
entra mesmo gastando mais bateria; a diferença de bateria fica para a P-137. Pela mesma decisão,
os quatro núcleos dos dois consoles passam a ser usados de propósito (D16).

## What Changes

- **Placar contra o sistema original.** Medição de linha de base do sistema de fábrica de cada
  console (EmuELEC no GA36, ArkOS no R36S) e do Lume, no mesmo conjunto de jogos de teste e no
  mesmo trecho de cada jogo, com tempo de quadro (média e percentil 99), carga de CPU e GPU e
  energia. **Critério de aceite (decisão do usuário, opção b):** por console, a média geométrica
  da razão original/Lume do tempo de quadro de cada **classe de sistema** (2D, 32X/Sega CD, PS1,
  arcade, N64, PSP, ports 3D, shaders) MUST ficar acima de 1, além do ruído medido entre duas
  execuções iguais; um jogo isolado pode perder se a média da classe ganha. Jogos que os dois
  sistemas rodam no teto do painel desempatam pela energia e depois pela carga. Comparação justa: os dois
  sistemas com a configuração de fábrica deles, e quadro rasgado (sem V-Sync) não conta como ganho.
- **Driver aberto otimizado (`lume-gpu`).** Patches numerados sobre o `aports/mesa` (upstream
  intacto e fixado), começando pelo R36S: compilador de shader da Bifrost (comum ao GLES e ao
  Vulkan), PanVK (Vulkan) e o uso da memória pela GPU; depois o `lima` do GA36 (compilador de
  fragmento `ppir`, GLES 2; o GA36 não tem hardware para Vulkan).
- **Aprender com o driver da ARM pela saída, não pelo código.** Um corpus de shaders reais (cores,
  PPSSPP, ports, interface do Lume) compilado pelos dois compiladores (o do Mesa, pelo shader-db,
  e o da ARM, pelo compilador offline ou por binários capturados no sistema de fábrica e
  desmontados com o disassembler do Mesa); uma LLM compara o código gerado e propõe passos de
  compilador. Nada do código da ARM é descompilado, copiado ou distribuído; o blob não entra na
  imagem nem no git.
- **Portão de qualidade de cada patch:** ganho no shader-db, conformidade (dEQP para GLES, CTS
  para Vulkan) sem regressão, e então a medição no aparelho (ganho acima do ruído; a energia é
  registrada, não bloqueia).
- **CPU e sistema (frente de primeira classe, mesma régua e mesmo portão).** Cada ganho é medido
  no aparelho e entra acima do ruído; a energia é medida e registrada, e o que gastar mais vai
  para a P-137:
  - cores e emuladores com flags por CPU (`-mcpu=cortex-a7 -mfpu=neon-vfpv4` no GA36,
    `-mcpu=cortex-a35` no R36S), depois LTO e PGO, nos builds `_lume` medidos contra o upstream
    (P-10, P-114), incluindo o PPSSPP standalone, e o dynarec/JIT conferido em cada core pesado;
  - libc: `mimalloc` contra o `malloc` da musl (A/B barato por `LD_PRELOAD`) e o `memcpy` da musl
    no ARM;
  - threads e escalonamento: arcade em várias threads (P-131), threads dos cores e do PPSSPP,
    afinidade da thread do emulador e dos IRQs, serviços de fundo fora do núcleo do jogo, `uclamp`
    e `schedutil`, integrados ao `lume-powerctl` e à `game-governor`, sem um segundo controlador;
  - clocks: DRAM (DMC do RK3326, P-23 no A33), sem tensão fora da tabela validada; a CPU no
    máximo seguro de hoje (o overclock, P-130, saiu da change em 2026-12-07 e fica pendente);
  - kernel: modo de preempção, `HZ`, custo do zram e mitigações, sempre como patch ou fragmento
    de configuração numerado, nada novo no caminho do boot;
  - carga de fundo: o custo do `logd` e dos serviços durante o jogo;
  - todos os núcleos (D16): vídeo, áudio e IO fora da thread do emulador, as opções de thread que
    os cores já têm, a CPU e a GPU emuladas em threads separadas (como no Dolphin), núcleos
    ociosos em sono profundo para dar folga ao núcleo ocupado e núcleos sobrando para a latência;
  - libc dos cores pesados (rotinas otimizadas da ARM ou a base glibc) e o ritmo de quadros e a
    latência por sistema (P-93).
- **As frentes restantes do placar entram quando a medição apontar para elas,** cada uma pela sua
  pendência: troca de quadro (P-93) e Vulkan no RetroArch e no PPSSPP do R36S (P-136).
- **Clocks do original no placar.** O placar registra o clock máximo de CPU, GPU e DRAM que o
  ArkOS e o EmuELEC usam; um clock maior do original aparece como fator explicado, e um clock do
  Lume acima do original não conta para o critério de aceite.
- **Fora do escopo:** usar o `libmali`/`libMali.so` na imagem, um módulo de kernel novo (o clone
  do `mali_kbase` em Rust foi avaliado e descartado: o desempenho mora no compilador do espaço do
  usuário, e o módulo não muda o FPS), trocar a distro (os desafios medidos são do mainline e do
  hardware, não do Alpine; a base glibc da `psp-n64-portmaster` cobre os binários glibc).

## Capabilities

### New Capabilities

- `factory-benchmark`: o placar do Lume contra o sistema original de cada console: o conjunto de
  teste por classe, o trecho e a métrica de cada jogo, a medição justa nos dois sistemas, o
  critério de aceite por média de classe e o relatório agregado sem nomes de jogos.
- `gpu-driver`: o driver de vídeo aberto do Lume: a pilha do Mesa com os patches `lume-gpu` por
  console, o Vulkan do R36S, o corpus de shaders e a comparação com o compilador da ARM, e o
  portão de qualidade (shader-db, conformidade, aparelho) de cada patch.
- `system-performance`: a frente de CPU e sistema: builds dos cores e emuladores para o
  processador (flags, LTO, PGO), libc, threads e escalonamento integrados ao controlador de
  energia, clocks, configuração do kernel, carga de fundo e o uso de todos os núcleos, cada
  mudança com o mesmo portão medido no aparelho (ganho acima do ruído, energia registrada).

### Modified Capabilities

- `device-support`: o requisito "Vídeo no painel interno" passa a incluir o Vulkan pelo PanVK no
  R36S e o Mesa com os patches do `lume-gpu`, mantendo os drivers mainline (`lima`, `panfrost`).

## Impact

- `aports/mesa` (patches numerados, PanVK no build do R36S) e a base glibc da `psp-n64-portmaster`
  (mesmo Mesa, mesma versão).
- Ferramentas do PC em `src/lume_tool/` para o corpus, o shader-db, a conformidade e o placar.
- Frente de CPU e sistema: os `aports/` dos cores `_lume` e do PPSSPP standalone (flags, LTO,
  PGO), um aport do `mimalloc` se o A/B aprovar, o `lume-powerctl` e os perfis de energia
  (afinidade, `uclamp`), os patches e fragmentos de configuração do kernel 6.18 e o `logd`.
- Medição no aparelho (`logd`, `fdinfo`, `docs/tuning/`) e um coletor leve por SSH no sistema
  de fábrica, sem instalar nada nele.
- Precisa dos cartões originais dos dois consoles (ArkOS e EmuELEC) para a linha de base e para os
  binários de shader da ARM; janelas de aparelho com o usuário.
- Conjunto de teste: validado com ROMs de teste do usuário; a seleção por classe fica fora do git,
  e os artefatos trazem só resultados agregados por classe.
- Relaciona-se com P-89, P-93, P-136, P-23, P-10, P-59, P-114, P-130, P-131 e P-137.
