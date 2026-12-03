# Proposal: lume-gpu

## Why

O usuário comparou o Lume com o sistema original de cada console e o original ganhou: no R36S, o
ArkOS (kernel 4.4 da Rockchip com o `libmali` da ARM) roda o PSP pesado e processa os shaders
melhor que o Lume (`panfrost`/PanVK do Mesa); no GA36, um shader de GBA roda a 26,7 FPS no `lima`
contra 60 no EmuELEC de fábrica (`libMali.so`, kernel 3.4; P-89). A regra do produto passa a ser
**o Lume mais rápido que o sistema original de cada console, nem que seja por pouco**, com driver
de vídeo aberto, mais eficiente, e Vulkan onde o hardware permite.

## What Changes

- **Placar contra o sistema original.** Medição de linha de base do sistema de fábrica de cada
  console (EmuELEC no GA36, ArkOS no R36S) e do Lume, no mesmo conjunto de jogos de teste e no
  mesmo trecho de cada jogo, com tempo de quadro (média e percentil 99), carga de CPU e GPU e
  energia. **Critério de aceite (decisão do usuário, opção b):** por console, a média geométrica
  da razão original/Lume do tempo de quadro de cada **classe de sistema** (2D, 32X/Sega CD, PS1,
  arcade, N64, PSP, ports 3D, shaders) MUST ficar acima de 1, além do ruído medido entre duas
  execuções iguais; um jogo isolado pode perder se a média da classe ganha. Jogos que os dois
  sistemas rodam no teto do painel desempatam pela carga e pela energia. Comparação justa: os dois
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
  para Vulkan) sem regressão, e então a medição no aparelho.
- **As outras frentes do placar entram quando a medição apontar para elas,** cada uma pela sua
  pendência: clocks de GPU e DRAM (DMC do RK3326, P-23 no A33), troca de quadro (P-93), Vulkan no
  RetroArch e no PPSSPP do R36S (P-136), flags dos cores (P-10).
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

### Modified Capabilities

- `device-support`: o requisito "Vídeo no painel interno" passa a incluir o Vulkan pelo PanVK no
  R36S e o Mesa com os patches do `lume-gpu`, mantendo os drivers mainline (`lima`, `panfrost`).

## Impact

- `aports/mesa` (patches numerados, PanVK no build do R36S) e a base glibc da `psp-n64-portmaster`
  (mesmo Mesa, mesma versão).
- Ferramentas do PC em `src/lume_tool/` para o corpus, o shader-db, a conformidade e o placar.
- Medição no aparelho (`logd`, `fdinfo`, `docs/tuning/`) e um coletor leve por SSH no sistema
  de fábrica, sem instalar nada nele.
- Precisa dos cartões originais dos dois consoles (ArkOS e EmuELEC) para a linha de base e para os
  binários de shader da ARM; janelas de aparelho com o usuário.
- Conjunto de teste: validado com ROMs de teste do usuário; a seleção por classe fica fora do git,
  e os artefatos trazem só resultados agregados por classe.
- Relaciona-se com P-89, P-93, P-136, P-23, P-10 e P-59.
