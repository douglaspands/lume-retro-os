# Design

## Context

A motivação está no `proposal.md` (Why). Os requisitos estão nas specs `lume-benchmark`,
`gpu-driver`, `system-performance` e no delta de `device-support`. Aqui fica o estado atual que
molda a abordagem:

- **Mesa hoje.** O `aports/mesa` (Mesa 26.1.6, base `main/mesa` do Alpine 3.24) é só da `vm`
  (x86_64, `llvmpipe` e `virgl`, com LLVM). Os consoles usam o Mesa do Alpine
  (`mesa-dri-gallium`, `-egl`, `-gles`, `-gbm` em `rootfs/packages.txt`), que traz o LLVM junto:
  26,5 MB de RSS do `libLLVM` no `lume-ui` sem uso pelo `lima` nem pelo `panfrost` (P-59). Não há
  Vulkan na imagem. A base glibc da `psp-n64-portmaster` (D4 dela) já compila o Mesa nosso, na
  versão do `aports/mesa`, só com `lima` (armhf) ou `panfrost` (arm64) e `kmsro`, sem LLVM; o
  PanVK no R36S aparece lá como nós 2.14 e 2.15 e no P-136.
- **Kernel.** 6.18.62 mainline (`src/lume_tool/kernel.py`), patches numerados. O `panfrost` expõe
  a ocupação da GPU por cliente no `fdinfo`; no GA36 o `lima` ganhou o `fdinfo` pelo patch 0035, e
  o patch 0036 acrescenta o `drm-page-flips` (quadros entregues).
- **GA36.** Mali-400 MP2; a fábrica valida a GPU a 408 MHz e 1,10 V, o nosso DTB vai até 384 MHz
  sem regulador declarado e com `CONFIG_DEVFREQ_THERMAL` desligado
  (`docs/referencia/ga36-emuelec/gpu.md`). CPU até 1200 MHz a 1,32 V; a fábrica declara 1344 MHz
  e usa até 1200 MHz. Medido: shader de GBA a 26,7 FPS no `lima` contra 60 na fábrica, GPU presa
  no máximo (P-89); só 42-47 (hoje 54-55) das ~55,7 trocas por segundo chegam ao painel (P-93).
  DRAM fixa perto do máximo, sem devfreq no mainline (P-23).
- **R36S.** Mali-G31 (Bifrost), CPU até 1296 MHz (topo do `px30.dtsi` e da fábrica, P-130). A
  linha de base dos cores está em `docs/tuning/r36s.md` (N64 entre 54% e 82% da velocidade, CPU
  em 1296 MHz).
- **Métricas que já existem.** O `logd` grava `fps` (contador do `GET_STATUS`, patch 0004 do
  RetroArch), `fps_nominal`, CPU por núcleo, `gpu_mhz`, temperatura e bateria; o `lume-powerctl`
  (`controller=auto`) lê `drm-engine-*` e `drm-page-flips` do `fdinfo` e publica o gargalo em
  `/run/lume/powerctl.state` (`docs/LOGS.md`). O `docs/tuning/<console>.md` já mede A/B com o ruído
  de duas execuções iguais (A,A) e a regra de aceite do `core-tuning`.
- **Restrições do projeto.** Upstream fixado e intacto, mudanças em patches numerados; projeto
  autônomo (outros projetos citados ou copiados com crédito, nunca como dependência); nada novo
  no caminho do boot; nesta change a energia é medida e registrada mas não bloqueia (decisão do
  usuário de 2026-12-06: a `lume-gpu` é a referência de uso máximo do hardware; a diferença de
  bateria fica para a P-137); um cartão para os dois consoles, testados um por vez;
  com o console fora do cabo, a `vm` só vale para a lógica (ferramentas, formatos, relatório),
  nunca para desempenho.

## Goals / Non-Goals

**Goals:**

- Um placar reprodutível do Lume contra o próprio Lume (linha de base e antes/depois de cada
  mudança), que serve de régua única para as duas frentes (driver de vídeo e CPU/sistema).
- Um Mesa do projeto nos consoles, sem LLVM, com Vulkan no R36S, sobre o qual os patches `lume-gpu`
  se acumulam com portão.
- Um ciclo de otimização do compilador de shader guiado por dados (corpus real, saída do compilador
  da ARM, shader-db), que roda quase todo no PC sem aparelho.
- A frente de CPU e sistema com a mesma régua, sem duplicar o `lume-powerctl` nem a `core-tuning`.

**Non-Goals:**

- **O blob da ARM na imagem** (`libmali`, `libMali.so`, `mali.ko`): fecha o driver, prende o
  kernel a versões de fabricante (3.4 e 4.4) e a licença (a EULA da ARM ou a da Rockchip, por
  pacote) só permite redistribuir o binário com condições e proíbe a engenharia reversa
  (correção de 2026-12-17: antes dizia "não permite distribuir"; a comparação só para teste é o
  P-143).
- **Um módulo de kernel novo em Rust (clone do `mali_kbase`)**: o desempenho mora no compilador de
  shader do espaço do usuário e no driver Gallium/Vulkan; o módulo de kernel só submete trabalho e
  gerencia memória, e trocá-lo não muda o FPS. O `panfrost` e o `lima` mainline ficam.
- **Trocar a distro**: os desafios medidos são do Mesa mainline e do hardware, não do Alpine; os
  binários glibc já são cobertos pela base glibc da `psp-n64-portmaster`.
- **Comparar com o sistema de fábrica** (EmuELEC, ArkOS): decisão do usuário de 2026-12-12; o
  placar mede só o Lume (spec `lume-benchmark`), e os cartões de fábrica não são usados.
- Medir desempenho na `vm`.

## Decisions

### D1. R36S primeiro
O trabalho de driver começa pelo R36S: o compilador da Bifrost é o mesmo para o GLES (`panfrost`) e
o Vulkan (PanVK), então um passo de compilador rende nas duas APIs; a G31 tem o Mali Offline
Compiler da ARM com suporte atual (D6); e as classes pesadas (PSP, N64, ports 3D) estão no R36S. O
`lima` do GA36 (compilador de fragmento `ppir`, GLES 2) vem depois, começando pelo P-89.
*Alternativa:* GA36 primeiro, por ser onde a perda é maior (26,7 contra 60 FPS); descartada porque
o `ppir` só serve ao GA36 e a ferramenta da ARM para a Utgard é incerta, então o ciclo de D7 nasce
mais barato no R36S e é reaproveitado no GA36.

### D2. O `aports/mesa` passa a servir os consoles, sem LLVM
O mesmo aport ganha as arquiteturas `armv7` e `aarch64`, com os drivers por arquitetura: `lima` e
`kmsro` no armv7; `panfrost`, `kmsro` e o PanVK (`-Dvulkan-drivers=panfrost`) no aarch64; sem
LLVM nos dois (resolve o P-59 de passagem). A `vm` mantém o conjunto dela (`llvmpipe`, `virgl`). O
fonte é o tarball do Mesa com o checksum fixado; os patches do projeto entram como
`lume-gpu-NNNN-<assunto>.patch` em ordem. O `pkgrel` alto faz o repositório local vencer o Alpine,
e a base glibc compila a mesma árvore com os mesmos patches.
**Atualização (2026-12-04, tarefa 3.1):** o Mesa 26 não compila o `panfrost` nem o PanVK sem o
compilador de kernels CLC, que exige o LLVM. No aarch64 o aport faz então duas etapas dentro do
container podman do build: a primeira, com o LLVM, gera só as ferramentas `mesa_clc`,
`vtn_bindgen2` e `panfrost_compile` (a partir da mesma árvore com os patches, porque um patch do
compilador da Bifrost muda o que o `panfrost_compile` produz); a segunda compila o Mesa empacotado
com `-Dllvm=disabled` usando essas ferramentas. O LLVM fica só no container do build, nunca na
imagem nem no PC; o armv7 não usa o LLVM em nada. Decisão do usuário: no build, a ferramenta que
garantir a melhor performance, sempre pelo podman.
*Alternativas:* um aport separado (`mesa-lume`), descartado por conflito de nomes de pacote e de
arquivos com o Mesa do Alpine; um fork git do Mesa, descartado pela regra das mudanças como
patches; continuar no Mesa do Alpine, descartado porque não aceita patches nem tira o LLVM.

### D3. Shader-db no PC pelo `drm-shim`
Um build x86_64 do mesmo Mesa com `-Dtools=drm-shim` e só `lima` e `panfrost` gera os shims
`noop` dos dois drivers, que fingem a GPU de destino. O shader-db do Mesa (`run`) compila o corpus
no PC com o shim pré-carregado; os dois drivers publicam as estatísticas por shader pelo
`GL_KHR_debug`, que o `run` imprime (nenhuma variável de debug é necessária). A GPU fingida é
escolhida pelo identificador do shim: `PAN_GPU_ID=7093` dá a G31 do R36S; o shim do `lima` é uma
Mali-450 fixa, com estatísticas iguais às da Mali-400 (o compilador não lê o modelo). Para os
pipelines Vulkan, o corpus capturado pelo Fossilize (4.11) é reexecutado pelo `fossilize-replay`
sobre o PanVK com o mesmo shim (a v7 pede `PAN_I_WANT_A_BROKEN_VULKAN_DRIVER=1`); se o PanVK não
subir no shim, os SPIR-V viram GLSL (SPIRV-Cross) e passam pelo `panfrost` do Gallium, aceitando o
lowering diferente: o `bifrost_compiler` do Mesa 26.1 só desmonta, não compila SPIR-V. Tudo num
container do `lume_tool`, sem aparelho (correção de 2026-12-05, achados da 4.1).
*Alternativas:* compilar no próprio R36S (lento, ocupa o recurso `R36S`, esquenta); só o
compilador em linha de comando para todo o corpus (perde o caminho real do driver Gallium, que
acrescenta variantes e lowering).

### D4. Corpus de shaders reais
Capturado no Lume, no aparelho, durante as sessões do placar: o GLES pela captura de shaders do
Mesa (`MESA_SHADER_CAPTURE_PATH`, um arquivo por programa), o Vulkan pela camada do Fossilize. As
origens: cores do RetroArch (com e sem os shaders de vídeo), PPSSPP, ports e a interface do Lume.
Cada shader é nomeado pelo hash e anotado com origem e classe; o corpus fica em `var/lume-gpu/`
(fora do git), e o repositório guarda o método e um manifesto de hashes. O peso de cada shader no
ciclo (D7) vem da classe que ele afeta no placar.
*Alternativa:* corpus sintético ou o corpus público do shader-db; descartados como base porque não
mostram os shaders que pesam nos jogos medidos (servem só de teste de regressão extra).

### D5. A régua do placar: trecho, repetições e ruído
- **Trecho:** um trecho determinístico por jogo, o mesmo antes e depois de cada mudança: a
  demonstração do próprio jogo, uma cena fixa sem entrada, ou um save state. A seleção e os
  trechos ficam no conjunto por classe em `var/`, fora do git.
- **Execução:** 10 s de aquecimento descartados e 60 s medidos; três execuções iguais por lado e
  por trecho, na mesma sessão. Partida igual nos dois lados: temperatura do SoC perto da de
  repouso, bateria entre 40% e 90% e descarregando, mesmo nível de brilho.
- **Ruído:** por jogo, a razão entre a maior e a menor média de tempo de quadro das execuções
  iguais, no lado com a maior; por classe, a média geométrica dessas razões. O mesmo cálculo vale
  para a energia e a carga. A classe ganha quando a média geométrica de antes/depois passa do
  ruído da classe (spec `lume-benchmark`). Se o ruído de uma classe passar de 3%, ela ganha mais
  duas execuções antes do veredito. Sem medição do sistema de fábrica (usuário, 2026-12-12).
- **Percentil 99:** registrado e relatado (engasgo), fora do critério de aceite, como pediu o
  usuário (opção b).
*Alternativas:* duas execuções (como o `docs/tuning/`), pouco para estimar o ruído por classe;
média aritmética das razões, que deixa um jogo muito rápido mascarar perdas.

### D6. De onde vem a saída do compilador da ARM
- **(a) Mali Offline Compiler (`malioc`) da ARM, no PC (preferido).** Roda no x86_64, aceita GLSL
  ES e SPIR-V e tem a G31 entre os alvos; devolve estatísticas por shader (ciclos por unidade,
  registradores, *spilling*, uso de textura e load/store), não o assembly. O suporte à Utgard
  (Mali-400) só existe em versões antigas, a conferir. O usuário baixa e aceita a licença; o
  binário fica fora do git, no `cache/` ou no `var/`.
- **(b) Binários capturados no sistema de fábrica:** descartado em 2026-12-12 (o usuário não quer
  usar o sistema de fábrica); a referência da ARM vem só do caminho (a).
- Só a saída é comparada; nada do código da ARM é descompilado, copiado ou distribuído, e nenhuma
  saída da ARM entra no git.
- **Licença (risco, não é consultoria jurídica):** a EULA do `libmali` e a do `malioc` costumam
  proibir engenharia reversa, salvo o que a lei permite para interoperabilidade. Comparar só a
  saída de um compilador sobre shaders nossos, sem olhar o código dele, é o caminho escolhido por
  ser o mais distante disso.
*Alternativa:* só o shader-db do Mesa, sem referência externa; descartada porque não diz onde o
nosso código perde nem quanto falta.

### D7. O ciclo com a LLM
Corpus (D4) → os dois compiladores (D3, D6) → diff por shader (instruções, ciclos estimados,
registradores, *spills*, texturas, load/store; e o assembly quando houver), ordenado pelo peso da
classe no placar → hipótese de passo de compilador (agendamento, alocação de registradores,
*lowering*, dobra de constantes, empacotamento de *varyings*, uso de instruções fundidas) escrita
pela LLM sobre o código do Mesa → patch `lume-gpu` → portão (D8). A LLM só vê o código do Mesa e a
saída dos compiladores. Cada volta registra a hipótese e o resultado (spec `gpu-driver`), aceito ou
não, para não repetir hipóteses.
*Alternativa:* otimização manual guiada só por perfil no aparelho; mais lenta e presa às janelas
de aparelho.

### D8. Portão de cada patch
1. Shader-db no PC: ganho no corpus e nenhum shader pior além da tolerância registrada.
2. Conformidade no aparelho, pelo `deqp-runner`: dEQP-GLES2/3 no R36S, dEQP-GLES2 no GA36 e
   dEQP-VK no R36S, contra o Mesa sem o patch na mesma versão e no mesmo aparelho; as listas de
   falhas esperadas do CI do Mesa para a Bifrost e a Utgard servem de referência. Por patch, uma
   fração da suíte mais os grupos que o passo afeta; a suíte inteira a cada série que vai para a
   imagem.
3. Placar no aparelho (spec `lume-benchmark`): ganho acima do ruído contra o Lume sem o patch. A energia é medida e
   registrada com o resultado; desde 2026-12-06 ela não bloqueia (decisão do usuário), e o que
   gastar mais vai para a P-137.
*Alternativa:* só o placar; descartada porque um patch de compilador errado pode gerar imagem
errada sem mudar o FPS.

### D9. Medição do tempo de quadro no Lume
- O `logd` e o `fdinfo` (`drm-page-flips`, `drm-engine-*`) dão quadros e carga por segundo; para o
  tempo de quadro de cada quadro (média e percentil 99) usa-se o carimbo de tempo de cada troca de
  quadro pelo evento de vblank do DRM no tracefs (1.7), só durante o trecho. A energia vem do
  `power_supply` da bateria.
- Desde 2026-12-12 não há medição do sistema de fábrica (decisão do usuário): o coletor e o
  inventário do original (1.3) saem do uso (1.8).

### D10. Ordem das frentes
Sem linha de base separada (decisão do usuário, 2026-12-14: cada teste já valida o desempenho nos jogos; a referência é o lado "antes" de cada A/B, e a prioridade sai das medidas já feitas em `docs/tuning/<console>.md`). Duas
trilhas paralelas (código no PC; provas nas janelas de aparelho): **driver** (D1 a D8) e **CPU e
sistema** (D11). As frentes restantes do placar (troca de quadro do P-93; Vulkan no RetroArch e no
PPSSPP do P-136) entram quando o placar e o gargalo publicado pelo `lume-powerctl` (`gpu`, `cpu`,
`sync`) apontarem para elas: uma classe lenta com gargalo `sync` vai para o P-93, não para o
compilador.

### D11. Frente de CPU e sistema
Ordem, da mais barata e larga para a mais arriscada, cada passo pelo portão da spec
`system-performance`:
1. **Recompilador dinâmico:** conferir no aparelho que cada core pesado e o PPSSPP rodam no
   dynarec/JIT (log do core, opção, símbolo no binário).
2. **Builds `_lume` com flags do processador** (`-mcpu=cortex-a7 -mfpu=neon-vfpv4` no armv7,
   `-mcpu=cortex-a35` no aarch64), incluindo o PPSSPP standalone, contra o upstream (P-10, P-114);
   depois LTO; depois PGO com o perfil gravado nos trechos do placar.
3. **Libc:** `mimalloc` contra o `malloc` da musl por `LD_PRELOAD` no runner, sem mudar a imagem;
   se aprovado, um aport do `mimalloc` e o pré-carregamento só nos programas medidos. O `memcpy` da
   musl medido por perfil (`perf`) nos cores de vídeo e de PSP; um patch numerado na musl só se o
   perfil mostrar peso.
4. **Carga de fundo:** custo de CPU e energia do `logd` e dos serviços durante o jogo.
5. **Escalonamento:** afinidade da thread do emulador e dos IRQs, serviços de fundo fora do núcleo
   do jogo, `uclamp` e ajustes do `schedutil`, como novos campos dos perfis aplicados pelo
   `lume-powerctl`, que já troca o perfil por cenário e controla o clock; nenhum serviço novo.
6. **Kernel:** modo de preempção, `HZ`, zram (algoritmo e tamanho) e mitigações, como fragmentos
   de configuração e patches numerados, com o tempo de boot medido junto.
7. **Clocks:** DRAM (DMC do RK3326; P-23 no A33) e a GPU do GA36 no ponto validado (D12), só com
   tensões da tabela validada e 30 minutos de carga contínua, sob demanda pelo controlador. A CPU
   fica no máximo seguro (1200 MHz no GA36, 1296 MHz no R36S): o overclock (P-130) saiu da change
   em 2026-12-07, por decisão do usuário, e volta numa change própria.
8. **Emulação em várias threads** (P-131 no arcade; threads do PPSSPP), conferida pelo replay de
   entrada do `lume-evrec`; o uso de todos os núcleos está em D16.
9. **Libc dos cores pesados (5.12):** as rotinas otimizadas da ARM (`optimized-routines`, MIT/Apache)
   ligadas estaticamente numa variante `_lume`, contra o core sobre a base glibc (`lume-glibc`);
   soma ao `mimalloc` do passo 3, que só cobre o `malloc`.
10. **Ritmo de quadros e latência (5.13, P-93):** tamanho da swapchain, hard GPU sync, frame delay
   automático, vídeo em thread, resampler de áudio mais leve que o `sinc` e latência de áudio,
   por sistema no `lume-retroarch-cfg`, só para as classes com gargalo `sync` da 2.6.
*Alternativa:* deixar a CPU só para quando o placar apontar (texto original da proposta);
substituída pela ampliação do usuário de 2026-12-03.

### D12. Clocks no placar
O placar roda o Lume no máximo seguro de cada recurso e registra os clocks de CPU, GPU e DRAM em
uso. O ponto de 408 MHz a 1,10 V da GPU do GA36, que a fábrica valida e o nosso DTB não usa (até
384 MHz), é candidato da frente de clocks (5.7) com os dados já gravados em
`docs/referencia/ga36-emuelec/gpu.md`; nenhuma leitura nova do cartão de fábrica (decisão do
usuário, 2026-12-12). Acima do máximo seguro (overclock, P-130) fica fora da change.

### D13. Ferramentas no PC
Comandos do `lume_tool` para: o coletor (pelo `logd` e tracefs), o relatório do placar (agregado,
antes/depois, sem nomes), o corpus e o shader-db, e a conformidade. Formatos dos resultados congelados com testes
de leitura e escrita antes dos consumidores. A lógica é testada no PC e na `vm`; os números só
valem do aparelho.

### D14. Cache de shaders persistente e pré-compilação
Pedido do usuário em 2026-12-06, no espírito do Steam Deck. O Mesa já é compilado com
`-Dshader-cache=enabled`, mas o cache padrão (`$HOME/.cache`, em `/root`) cai no overlay da raiz
e não sobrevive ao boot. Duas camadas:
- **Cache no cartão (4.12):** `MESA_SHADER_CACHE_DIR` numa pasta do cartão (`/storage/.cache/mesa`)
  e `MESA_SHADER_CACHE_MAX_SIZE` com teto, no ambiente comum de todo processo gráfico (interface,
  RetroArch, PPSSPP, ports), sem nada novo no caminho do boot. O Mesa invalida as entradas sozinho
  quando o build do driver muda (identificador do build na chave). Os caches próprios dos
  emuladores (o do PPSSPP) ficam no cartão e sobrevivem às atualizações.
- **Pré-compilação (4.13):** reexecutar no aparelho o corpus da 4.2 (GLES) e os pipelines do
  Fossilize da 4.11 (Vulkan, R36S) pelo driver real, para encher o cache antes do jogo. Roda sob
  demanda, depois de trocar o Mesa ou o core e nunca no boot (P-58); com barra de progresso e
  cancelável. O corpus vem só do que o próprio usuário capturou, sem base coletiva. A camada do
  Fossilize e o reexecutor ficam fora da imagem até o placar mostrar ganho.
Medida: tempo até o primeiro quadro e percentil 99 do tempo de quadro no primeiro minuto, cache
frio contra quente, pelo placar; gravações no cartão contadas.

**Adendo da 4.13 (2026-12-14, código sem aparelho):**
- **Reexecutores, fora da imagem:** GLES pelo `gles-shader-replay` (aport novo de um arquivo C,
  armv7 e aarch64, `_lume_test_only=1`): EGL sem superfície (nó de render, a interface fica com a
  tela), um contexto OpenGL ES da menor versão que o `GLSL ES` do arquivo pede, compila e liga
  cada `.shader_test` do corpus e desmonta o display antes de sair (o Mesa esvazia a fila do
  cache em disco ali; nada fica meio gravado). O shader-db `run` foi descartado: desliga o cache
  e imprime estatísticas, não é o caminho do jogo. O `panfrost` compila a variante padrão já na
  ligação (`st_program.c`, `pan_shader.c`); o `lima` só com `LIMA_DEBUG=precompile`
  (`lima_program.c`), que o job exporta no GA36. Vulkan (R36S) pelo `fossilize-replay` do pacote
  da 4.11, que já fica no cartão; o banco vai com o `apiVersion` limitado ao do PanVK
  (`gpu_foz.cap_api_version`) e o replay cria o dispositivo com os recursos que o jogo gravou.
  As variantes que dependem do estado do desenho continuam sendo compiladas no jogo.
- **Disparo no PC, por SSH (`lume gpu precompile plan|install|run|status|cancel`):** a entrada
  no menu do sistema poria o reexecutor e uma tela nova na imagem antes de o placar mostrar
  ganho; fica para quando ele mostrar. O `run` checa o console numa só ida e volta, manda a
  parte do corpus escolhida (`--class`, `--core`, `--origin`) para
  `/storage/.lume-gpu/precompile/corpus-<console>` e um job gerado (sh do busybox), e o solta
  com `nohup`; o PC só lê o progresso. Dois modos: `demand` (o usuário pediu: recusa só com jogo
  aberto ou outro job rodando) e `idle` (a condição que um serviço futuro no console vai checar:
  bateria carregando ou cheia, 10 min desde o boot e o carimbo velho: o Mesa do console ou o
  corpus escolhido mudou desde a última execução completa). Nada no console dispara o job
  sozinho: nunca no boot (P-58). Trocar o core não muda as chaves do Mesa; os shaders novos de
  um core chegam com a captura nova, que muda o hash do corpus e o carimbo.
- **O job:** o ambiente do cache é lido do `lume-session` (nunca uma segunda cópia), com
  prioridade baixa (`nice 10`), em passos pequenos: 16 arquivos GLES por processo, ou 16
  pipelines de um banco (`--graphics-pipeline-range`/`--compute-pipeline-range`, fim excluído).
  Entre dois passos: o pedido de cancelamento (`/run/lume/gpu-precompile/cancel`) encerra como
  `cancelled` sem matar um reexecutor no meio de uma gravação do cache; um jogo aberto
  (`pidof lume-run`) encerra como `interrupted`, o jogo fica com a GPU; o progresso vai para
  `/run/lume/gpu-precompile/status` (estado, feitos, total, passos com erro). Ctrl-C no
  `run --wait` pede o cancelamento. O carimbo (`stamp-<console>`: versão do Mesa e hash do
  corpus) só é gravado numa execução completa. Repetir não tem custo grande: o que já está no
  cache é acerto.
- **Medida:** `tests/device/shader_cache_ttff.py --precompile --window 60 --hold 75` faz pares
  frio contra pré-compilado (cache vazio, depois o job, antes do jogo) e lê o tempo até o
  primeiro quadro e o percentil 99 do intervalo entre passadas no primeiro minuto; o placar
  (1.5) confirma o percentil 99 do tempo de quadro. Prova de que as chaves batem: depois da
  pré-compilação, abrir o jogo não pode fazer o `mesa_cache.db` crescer.

### D15. CPU e GPU dividindo o trabalho pela memória unificada
Pedido do usuário em 2026-12-06. Nos dois consoles a GPU usa a mesma DRAM da CPU, mas a memória
que a GPU usa não passa pelo cache da CPU: escrever da CPU para a GPU é barato, ler de volta é
caro. A emulação da CPU do console antigo fica na CPU (sequencial e cheia de desvios); a GPU só
recebe trabalho paralelo de dados.
- **Quadro sem cópia (4.14):** os cores que desenham em software copiam cada quadro para uma
  textura (com tiling na CPU no `lima`). Alternativas: a camada do controlador de tela com escala
  em hardware (sem GPU, para os cores 2D) e o buffer compartilhado com a GPU. Primeiro se mede o
  custo de hoje; sem custo relevante, a tarefa fecha só com a medição.
- **Compute no R36S (4.15):** a Mali-G31 tem compute e Vulkan; o GA36 não (Utgard: GLES 2, pixel
  em fp16, sem compute). Valem as opções que os próprios emuladores já têm (PPSSPP, parallel-RDP),
  medidas pelo placar; nada de compute escrito pelo projeto antes de uma medição mostrar ganho.

**Adendo da 4.14 (2026-12-14).** A medição mostrou o envio em outro núcleo (GA36 ~2 ms, R36S
~3,4–3,9 ms de CPU por quadro) e, no R36S, duas passadas de fragmento por quadro. A segunda é do
driver, não do RetroArch: o `panfrost` guarda a textura do quadro em AFBC e, como o RetroArch
reescreve só o retângulo do core numa textura maior, cada envio passa por um staging linear e
uma cópia na GPU (a troca para linear do driver só acontece com a textura inteira reescrita).
Decisões:
- **(a) camada do controlador de tela fica fora desta change.** No R36S só o plano primário do VOP
  tem escala (overlay e cursor não), e o `lume-menu` usa os outros dois; o driver de camada do
  RetroArch (`drm`) só usa overlay, não tem widgets nem shaders e mostra o menu pelo RGUI. Vira
  change própria só se (b) provar que tirar o envio da GPU vale energia.
- **(b) entra como variante desligada:** patch `0023` do RetroArch, o quadro escrito direto num
  dma-buf linear importado como EGLImage (o caminho de EGLImage que o driver GL já tinha, agora no
  contexto `kms`), com uma fence por buffer; liga com `LUME_FRAME_DMABUF=1` pela chave de banco
  `frame-dmabuf`. Tira a cópia na GPU no R36S e o tiling na CPU no GA36.
- **Braço de diagnóstico e de comparação no R36S:** `PAN_MESA_DEBUG=noafbc` (chave `noafbc`),
  sem código, confirma a causa (uma passada por quadro) e mede o tiling na CPU contra (b).
- O que passar no portão (5.10) entra de fábrica por console; nada muda no padrão antes disso.

### D16. Usar todos os núcleos
Pedido do usuário em 2026-12-06. Os dois consoles têm quatro núcleos (Cortex-A7 no GA36, Cortex-A35
no R36S), e os jogos pesados usam um só: no GA36 o PSP pesado ocupa um núcleo inteiro a 1200 MHz, e
os arcades pesados usam um dos quatro. Em ordem, da mais barata para a mais arriscada:
- **Inventário primeiro (5.14):** `lume bench threads` mostra, durante o trecho, a carga por núcleo e
  por thread (`/proc/<pid>/task/*/stat`) e a lista de opções de thread que cada core pesado e o
  PPSSPP já têm (vídeo em thread, áudio em thread, threads de renderização e de decodificação).
- **Ligar o que já existe (5.15):** vídeo, áudio e IO fora da thread do emulador e as opções de
  thread dos cores, por sistema no `lume-retroarch-cfg` e nas opções dos cores, cada uma pelo
  portão; a afinidade da 5.4 separa a thread do emulador das outras.
- **CPU e GPU emuladas em threads separadas (5.16):** como o modo de dois núcleos do Dolphin, a
  emulação da GPU do console antigo numa thread própria, com fila de comandos, nos cores em que o
  upstream já tem o caminho ou em que um patch `_lume` pequeno o abre (PSP, N64); o resultado do
  jogo não muda (replay do `lume-evrec`, como na 5.9).
- **Núcleos ociosos em sono profundo (5.17):** com o jogo em um ou dois núcleos, os outros vão para
  o estado ocioso mais fundo (cpuidle) ou saem do ar (hotplug), para dar folga térmica e de
  energia ao núcleo ocupado manter o clock máximo seguro sem baixar por calor; pelo
  `lume-powerctl`, desfeito ao sair do jogo.
- **Núcleos sobrando para a latência:** a entrada e a troca de quadro num núcleo livre, junto da
  5.13.
*Alternativa:* deixar só o P-131 (arcade) e a 5.9; ampliada pelo pedido do usuário.

## Risks / Trade-offs

- [PanVK ainda novo na Bifrost v7 pode travar a GPU ou exigir uma variável de "driver
  experimental" na versão fixada] → Vulkan só no R36S, opt-in por programa (o GLES continua o
  padrão), 30 minutos sem travar antes de virar padrão de qualquer emulador, e o CTS no portão.
- [Patch de compilador errado gera imagem errada sem mudar o FPS] → conformidade no portão (D8),
  suíte inteira a cada série, e comparação visual dos trechos do placar contra o Mesa sem patch.
- [Manter os patches a cada versão do Mesa] → patches pequenos e por assunto, rebase a cada troca
  de versão com shader-db e conformidade refeitos; patch que o upstream absorver sai da série;
  enviar ao upstream o que for genérico.
- [O ganho pode vir só das frentes fora do driver (troca de quadro, DRAM, CPU)] → o placar mede
  por classe e o gargalo publicado separa GPU, CPU e `sync`; a trilha de CPU e sistema corre em
  paralelo desde o início.
- [A classe de ports 3D ainda não tem jogo escolhido] → a classe fica fora do placar até o
  usuário escolher; não bloqueia o veredito das outras.
- [Coleta por SSH com o cabo ligado altera a energia (carga pelo cabo, rede)] → energia medida
  descarregando; se a rede exigir o cabo, o coletor grava em `tmpfs` e entrega depois do trecho.
- [Licença da ARM: EULA do `libmali`/`malioc` contra engenharia reversa] → só a saída do compilador,
  nada da ARM no git nem na imagem, nenhum código da ARM lido ou descompilado; não é consultoria
  jurídica, e o usuário decide se aceita a licença do `malioc`.
- [O `malioc` atual não suporta a Utgard] → o GA36 fica só com o shader-db do Mesa e o perfil no
  aparelho (o caminho (b) de D6 foi descartado).
- [Flags, LTO e PGO mudam o comportamento de um core] → replay de entrada e a mesma régua; core
  com diferença visível ou de som não entra.
- [Escalonamento e `uclamp` brigam com o controlador por gargalo] → tudo pelo `lume-powerctl`; os
  novos campos entram no perfil e o controlador continua sendo o único a mudar clocks.
- [Ponto de clock novo instável ou desgaste do chip] → só tensões validadas, variante separada para
  o que for experimental, 30 minutos de carga, volta pelo `lume push`.
- [A energia sem bloquear deixa entrar ganhos que gastam mais bateria] → a energia é medida e
  registrada em toda mudança, e cada caso entra na P-137 para recuperar a bateria depois.
- [Mais threads mudam o resultado do jogo ou disputam o núcleo do emulador] → replay do
  `lume-evrec` sem diferença e afinidade pelo `lume-powerctl` (5.4).
- [Calor no PC durante builds do Mesa e dos cores] → fila única do recurso `CPU`, com a proteção
  de calor.

## Migration Plan

- O Mesa do projeto entra nos consoles primeiro sem nenhum patch `lume-gpu` (só a troca de origem e
  sem LLVM), medido pelo placar contra o Mesa do Alpine; só depois a série de patches.
- Volta: retirar o pacote do repositório local (o Alpine volta a vencer) ou empurrar o slot anterior
  pelo `lume push`. O mesmo vale para cada core `_lume`, para o `mimalloc` e para cada fragmento de
  kernel, que são independentes.
- A base glibc da `psp-n64-portmaster` acompanha cada série aprovada na mesma revisão.

## Open Questions

- Versão do `malioc` com suporte à Utgard, se houver.
- Identificador da GPU fingida no `drm-shim` para a G31 e se o PanVK sobe sobre o shim (D3).
- Se o PanVK da versão fixada pede variável de driver experimental para a Bifrost v7.
- Jogo da classe de ports 3D (escolha do usuário).
- Nome final da change (o usuário vai decidir um nome mais geral que `lume-gpu`).
