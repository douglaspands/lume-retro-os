# Design

## Context

A motivação está no `proposal.md` (Why). Os requisitos estão nas specs `factory-benchmark`,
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

- Um placar reprodutível do Lume contra o original, que serve de régua única para as duas frentes
  (driver de vídeo e CPU/sistema).
- Um Mesa do projeto nos consoles, sem LLVM, com Vulkan no R36S, sobre o qual os patches `lume-gpu`
  se acumulam com portão.
- Um ciclo de otimização do compilador de shader guiado por dados (corpus real, saída do compilador
  da ARM, shader-db), que roda quase todo no PC sem aparelho.
- A frente de CPU e sistema com a mesma régua, sem duplicar o `lume-powerctl` nem a `core-tuning`.

**Non-Goals:**

- **O blob da ARM na imagem** (`libmali`, `libMali.so`, `mali.ko`): fecha o driver, prende o
  kernel a versões de fabricante (3.4 e 4.4) e a licença não permite distribuir. O blob só é
  medido no próprio cartão de fábrica.
- **Um módulo de kernel novo em Rust (clone do `mali_kbase`)**: o desempenho mora no compilador de
  shader do espaço do usuário e no driver Gallium/Vulkan; o módulo de kernel só submete trabalho e
  gerencia memória, e trocá-lo não muda o FPS. O `panfrost` e o `lima` mainline ficam.
- **Trocar a distro**: os desafios medidos são do Mesa mainline e do hardware, não do Alpine; os
  binários glibc já são cobertos pela base glibc da `psp-n64-portmaster`.
- Mudar o sistema de fábrica ou instalar algo nele (spec `factory-benchmark`).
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
- **Trecho:** um trecho determinístico por jogo, o mesmo nos dois sistemas: a demonstração do
  próprio jogo, uma cena fixa sem entrada, ou um save state quando as duas versões do emulador o
  carregam. A seleção e os trechos ficam no conjunto por classe em `var/`, fora do git.
- **Execução:** 10 s de aquecimento descartados e 60 s medidos; três execuções iguais por sistema
  e por trecho (A,A,A), na mesma sessão. Partida igual nos dois sistemas: temperatura do SoC
  perto da de repouso, bateria entre 40% e 90% e descarregando, mesmo nível de brilho.
- **Ruído:** por jogo, a razão entre a maior e a menor média de tempo de quadro das execuções
  iguais, no sistema com a maior; por classe, a média geométrica dessas razões. O mesmo cálculo
  vale para a energia e a carga. A classe ganha quando a média geométrica de original/Lume passa
  do ruído da classe (spec `factory-benchmark`). Se o ruído de uma classe passar de 3%, ela ganha
  mais duas execuções antes do veredito.
- **Percentil 99:** registrado e relatado (engasgo), fora do critério de aceite, como pediu o
  usuário (opção b).
*Alternativas:* duas execuções (como o `docs/tuning/`), pouco para estimar o ruído de três
sistemas por classe; média aritmética das razões, que deixa um jogo muito rápido mascarar perdas.

### D6. De onde vem a saída do compilador da ARM
- **(a) Mali Offline Compiler (`malioc`) da ARM, no PC (preferido).** Roda no x86_64, aceita GLSL
  ES e SPIR-V e tem a G31 entre os alvos; devolve estatísticas por shader (ciclos por unidade,
  registradores, *spilling*, uso de textura e load/store), não o assembly. O suporte à Utgard
  (Mali-400) só existe em versões antigas, a conferir. O usuário baixa e aceita a licença; o
  binário fica fora do git, no `cache/` ou no `var/`.
- **(b) Binários capturados no sistema de fábrica**, desmontados com o disassembler do Mesa
  (Bifrost ou `lima`). Dá o assembly, mas exige capturar o binário no ArkOS ou no EmuELEC sem
  instalar nada (a forma é questão em aberto) e extrair o código do contêiner do binário.
- Os dois caminhos comparam só a saída; nada do código da ARM é descompilado, copiado ou
  distribuído, e nenhuma saída da ARM entra no git.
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
3. Placar no aparelho (spec `factory-benchmark`): ganho acima do ruído. A energia é medida e
   registrada com o resultado; desde 2026-12-06 ela não bloqueia (decisão do usuário), e o que
   gastar mais vai para a P-137.
*Alternativa:* só o placar; descartada porque um patch de compilador errado pode gerar imagem
errada sem mudar o FPS.

### D9. Medição do tempo de quadro nos dois sistemas
- **Lume:** o `logd` e o `fdinfo` (`drm-page-flips`, `drm-engine-*`) dão quadros e carga por
  segundo; para o tempo de quadro de cada quadro (média e percentil 99) usa-se o carimbo de tempo
  de cada troca de quadro pelo evento de vblank do DRM no tracefs, só durante o trecho.
- **Original (kernel 4.4 e 3.4):** pode não haver `fdinfo` de DRM. Opções, em ordem de preferência
  por medir igual ao Lume: (1) os eventos de vblank e troca de quadro do DRM no tracefs, se o
  kernel de fábrica os tiver; (2) a contagem de vblank e de *flips* pelo `/proc/interrupts` e pelo
  debugfs do driver de vídeo (só por segundo, sem percentil); (3) o contador de quadros do
  RetroArch pela porta 55355 (o `GET_STATUS` do upstream não traz o contador; o nosso patch 0004
  traz, então só serve se a versão de fábrica tiver comando equivalente) ou o FPS que o RetroArch e
  o PPSSPP escrevem no log com a opção do menu; (4) o *overlay* de FPS do próprio emulador lido por
  captura de tela, só como último recurso.
- A carga da GPU no original vem do devfreq ou do debugfs do `mali` quando existirem, senão fica
  ausente (a spec aceita). A energia vem do `power_supply` da bateria nos dois sistemas.
- A escolha final por console é feita no primeiro inventário só de leitura de cada cartão de
  fábrica (questão em aberto); o placar anota o método usado em cada lado.

### D10. Ordem das frentes
Antes de qualquer otimização, a linha de base do placar nos dois sistemas de cada console. Daí, duas
trilhas paralelas (código no PC; provas nas janelas de aparelho): **driver** (D1 a D8) e **CPU e
sistema** (D11). As frentes restantes do placar (troca de quadro do P-93; Vulkan no RetroArch e no
PPSSPP do P-136) entram quando o placar e o gargalo publicado pelo `lume-powerctl` (`gpu`, `cpu`,
`sync`) apontarem para elas: uma classe que perde com gargalo `sync` vai para o P-93, não para o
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
7. **Clocks:** DRAM (DMC do RK3326; P-23 no A33) e a GPU do GA36 no ponto da fábrica, só com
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

### D12. Clocks justos no placar
O inventário só de leitura de cada sistema de fábrica registra os clocks máximos de CPU (cpufreq),
GPU (devfreq ou parâmetros do `mali`) e DRAM (devfreq de DRAM ou `clk_summary`). O placar oficial
roda o Lume com cada recurso no máximo dele ou no do original, o que for menor; um ponto do Lume
acima do original (P-130) é medido em outra linha. Um recurso em que o original é mais rápido (a
GPU do GA36 a 408 MHz) aparece como fator explicado, e o mesmo ponto vira candidato da frente de
clocks, já que a fábrica o validou.

### D13. Ferramentas no PC
Comandos do `lume_tool` para: o coletor (no Lume, pelo `logd` e tracefs; no original, um script
de shell enviado pela SSH que só lê `sysfs`, `procfs` e tracefs e devolve tudo pela própria
conexão ou por um arquivo em `tmpfs`, apagado ao fim), o relatório do placar (agregado, sem
nomes), o corpus e o shader-db, e a conformidade. Formatos dos resultados congelados com testes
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
- [A classe de ports 3D ainda não tem jogo escolhido] → a classe fica "sem comparação" até o
  usuário escolher; não bloqueia o veredito das outras.
- [O painel do GA36 roda a ~55,7 Hz no Lume; se a fábrica usa outra taxa, o teto do painel difere]
  → o inventário registra a taxa de cada lado; a diferença aparece como fator explicado e aponta
  para o P-93.
- [Coleta por SSH com o cabo ligado altera a energia (carga pelo cabo, rede)] → energia medida
  descarregando; se a rede exigir o cabo, o coletor grava em `tmpfs` e entrega depois do trecho.
- [Licença da ARM: EULA do `libmali`/`malioc` contra engenharia reversa] → só a saída do compilador,
  nada da ARM no git nem na imagem, nenhum código da ARM lido ou descompilado; não é consultoria
  jurídica, e o usuário decide se aceita a licença do `malioc`.
- [O `malioc` atual não suporta a Utgard] → caminho (b) de D6 para o GA36, ou o GA36 só com o
  shader-db do Mesa e o perfil no aparelho.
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

- Método de tempo de quadro e de carga da GPU no ArkOS (4.4) e no EmuELEC (3.4): decidido no
  primeiro inventário só de leitura de cada cartão de fábrica (D9).
- Transporte da coleta no sistema de fábrica: rede disponível em cada um (Wi-Fi ou USB) e se ela
  carrega a bateria; define só se o coletor entrega ao vivo ou pelo `tmpfs`.
- Forma de capturar binários de shader no sistema de fábrica sem instalar nada (caminho (b) de D6),
  e se ela é necessária no R36S ou só no GA36.
- Versão do `malioc` com suporte à Utgard, se houver.
- Identificador da GPU fingida no `drm-shim` para a G31 e se o PanVK sobe sobre o shim (D3).
- Se o PanVK da versão fixada pede variável de driver experimental para a Bifrost v7.
- Jogo da classe de ports 3D (escolha do usuário).
- Nome final da change (o usuário vai decidir um nome mais geral que `lume-gpu`).
