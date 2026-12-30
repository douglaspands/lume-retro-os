# Design

## Context

Mesa 26.3.1 em `aports/mesa`, com a série `lume-gpu`. R36S: Mali-G31, `panfrost` (GLES) e PanVK. GA36: Mali-400, `lima` (GLES 2). A GPU não tem memória própria: tudo sai da RAM do console (926 MB no R36S), e não há limite fixo por programa.

As demandas dos emuladores estão em `demandas.md`, com um ID (G1, G2...) que o resto da change usa.

## Goals / Non-Goals

**Goals:** menos tempo de CPU no driver, em todos os sistemas; tirar dos emuladores os contornos que o driver puder resolver; cada ganho provado no aparelho.

**Non-Goals:** driver fechado da ARM (P-143, adiado pelo usuário); clock e piso da GPU (o de 480 MHz já travou o R36S duas vezes, e a decisão é do usuário); versão nova do Mesa; enviar patches ao upstream; tirar os contornos já aceitos do PPSSPP nesta change.

## Decisions

**D1. Os blocos guardados continuam ligados, com teto de 32 MB por programa (G1).** Enquanto um bloco está ligado, o kernel não consegue retomar a RAM dele; sem teto, o driver poderia segurar memória que o resto do sistema precisa. Acima do teto vale o comportamento de antes. Os blocos parados continuam devolvidos pela regra de tempo que o driver já tem. *Alternativas:* sem teto (risco de falta de memória); mudar cada emulador para não trocar de buffer (não vale para todos, e o Saturn não melhorou assim).

**D2. Medir com nomes antes de propor (G3, G4).** Um Mesa com símbolos, montado por cima do instalado só durante o teste, diz em que funções estão os 25%. Só depois a demanda vira proposta de patch, ou volta para o emulador.

**D3. Imitar antes de escrever.** Quando der, a correção é imitada de fora (uma biblioteca carregada antes do driver) e medida. Foi o que mostrou o valor do G1 em uma tarde. Sem ganho na imitação, não há patch.

**D4. Comparar sempre a partir do mesmo save state**, alternando com e sem o patch, com o console a até 58 °C no início. A diferença entre rodadas do mesmo programa é de 1 a 2 pontos.

**D5. Sessão própria, em `out/worktrees/gpu-driver-tuning`, branch `wt/gpu-driver-tuning`.** A coordenadora reúne as demandas de todas as sessões em `demandas.md`, o único a editar esse arquivo; a sessão do driver investiga, responde e pede os consoles, o build e o merge à coordenadora. As sessões dos emuladores não mexem em `aports/mesa`.

**D6. Uma série só para os dois consoles e para a base glibc.** Um patch do R36S compila também no GA36; ele só pode mudar a pasta do próprio driver, para o outro console não ser afetado.

**D7. O lima tem trilha própria, com a mesma ordem: medir, propor, corrigir.** Os itens L1 a L9 de `demandas.md` saíram da leitura do código. Todo emulador do RetroArch no GA36 envia a imagem à GPU a cada quadro, então o L1 e o L2 podem servir a todos; L4 e L5 só pesam em quem desenha muito (PSP, N64). O lima não está na lista de pastas em que o Mesa proíbe código feito com IA, mas a regra geral do Mesa também vale aqui: patch marcado e nunca enviado.

**D8. "Garantia" é uma medida que se repete, não uma promessa.** Nenhum driver garante que a GPU ganhe sempre: em tarefa pequena, só enviar os dados e esperar já custa mais que fazer na CPU. O mapa mede cada operação em vários tamanhos e diz a partir de onde a GPU ganha. As que ganham dos dois lados (tempo e CPU gasta) formam a lista que os programas podem usar sem pensar. O teste roda de novo a cada driver novo, e uma perda barra a entrada. *Alternativa recusada:* uma biblioteca própria que escolhe entre GPU e CPU; antes do mapa não se sabe se ela teria o que escolher.

**D9. O que o mapa mede.** Limpar a tela; copiar; ampliar com e sem suavização; converter cor (15 e 16 bits para 32) e aplicar paleta; misturar camadas com transparência; triângulos com textura, poucos grandes e muitos pequenos; transformar vértices; enviar uma textura; ler a imagem de volta; no R36S, também compute. Tamanhos: 160x144, 320x240, 640x480 e, para os triângulos, por quantidade. Lado da CPU: um núcleo, com NEON. Clocks fixos e os do uso normal, porque a GPU parada em clock baixo muda o resultado.

**D10. A lume-gpu é uma GPU conhecida com recursos garantidos (usuário, 2026-12-28).** O usuário quer que a GPU do Lume seja como a de um console: a mesma GPU de sempre, com otimizações e funções próprias, muito eficiente, e com uma lista de recursos garantidos que saem mais baratos que na CPU. Na prática: os patches `lume-gpu` são as otimizações; o mapa (D8, D9) prova a lista e a mantém a cada driver novo. Um recurso só entra na lista com a medida do console; função exclusiva que o OpenGL ES e o Vulkan não têm é proposta à parte, depois do mapa.

**D11. A conversa com o kernel entra, nos dois drivers (usuário, 2026-12-28).** Primeiro contar as chamadas ao kernel por quadro e o tempo delas, depois mudar. A preferência é mudar só o Mesa; um patch do kernel, ainda mais um que mude a interface entre os dois, só quando o Mesa sozinho não resolver, porque os dois passam a depender da mesma versão e a base glibc também.

**D12. Patch pronto e não provado fica em `patches/` desta change, não na série.** O usuário pediu em 2026-12-28 que os patches fossem criados, e isso autorizou escrever o código antes da medida. O portão da spec continua: o patch só vai para `aports/mesa` depois da conformidade, do ganho no console e da mesma imagem. O número segue a série; se um não passar, os seguintes são renumerados.

**D13. O sistema inteiro entra (usuário, 2026-12-28).** "Quero que crie patch para o sistema como um todo, para ajudar os
emuladores a extrair o máximo de performance." Leitura desta sessão, a corrigir se o usuário disser outra coisa:
- Entram o kernel, a musl, o Mesa, o ALSA e os serviços do Lume. No SDL, primeiro variável de
  ambiente ou configuração; um patch só com ganho medido que não venha de outro jeito, apresentado ao usuário antes, e só
  no Lume, porque o projeto SDL recusa código feito por IA (regra aceita pelo usuário em 2026-12-28). Mudança no kernel ou em serviço do Lume passa pela coordenadora antes do merge. O código dos emuladores e dos cores continua com a
  sessão de cada um; o achado que for deles vai por mensagem.
- O pedido autoriza escrever e testar os patches. Instalar continua pedindo o OK dele, e pergunto antes de escrever o que
  pode deixar o console sem ligar ou diminuir a segurança do sistema.
- Vale o portão de sempre: motivo medido, A/B em jogos diferentes, sem ganho não entra. Nada que gaste mais bateria sem
  ganho de velocidade medido.
- **Meta do usuário (2026-12-28): o GA36 pronto até as 7h de 2026-12-29.** Até lá, o GA36 passa na frente do R36S.
- O GA36 vem primeiro quando a ordem estiver livre; todos os sistemas entram, o PSP sempre.

## Risks / Trade-offs

- [Um erro no driver quebra a imagem de tudo, ou trava a GPU] → conformidade, comparação de imagem, 30 minutos de jogo, e a imagem anterior guardada para voltar.
- [Memória presa sob pressão] → teto do D1, conferido em 30 minutos de jogo.
- [O mapa medir um caso que nenhum emulador tem] → as operações e os tamanhos vêm dos emuladores da imagem, e cada linha diz quem a usa.
- [Provocar uma GPU travada trava o console] → só com o usuário por perto para reiniciar, depois de copiar os saves.
- [Um bloco reusado com dados velhos aparece na tela] → o driver já reusava os mesmos blocos; a comparação de imagem cobre.
- [Mesa novo muda o arquivo do patch] → patch pequeno; na troca de versão ele é refeito ou sai.
- [O ganho real menor que o da imitação] → o número que vale é o do driver compilado.
- [Base glibc desatualizada em relação à imagem] → tarefa própria; a spec exige a mesma série.

## Leitura do PanVK (tarefa 2.3, 2026-12-28)

Leitura do Mesa 26.3.1 e do kernel 7.3.9. Nada aqui foi medido, a não ser os números dos contornos do PPSSPP, que
vêm de `docs/tuning/codigo-emuladores.md`. O tamanho dos patches é estimativa.

**G5, constantes relidas (P-147): não fazer no driver.**
- O GLES copia as constantes na CPU ao montar o desenho, e o shader as lê de registradores (`bi_opt_push_ubo`; a G31
  não usa o compilador novo, então não é o `pan_nir_opt_push_ubo`). Ele pode, porque o conteúdo já é final.
- No Vulkan, o programa pode mudar o buffer até o envio, e a própria GPU pode escrevê-lo antes do desenho. Copiar na
  gravação do comando daria imagem errada. Sobram uma cópia pela GPU antes de cada desenho, um trabalho em série a
  mais (o defeito do G7), ou uma cópia pela CPU no envio, que só vale para buffers que a GPU não escreve e exige o
  outro caminho como reserva, porque o shader é compilado antes de se conhecer o buffer.
- O passo também supõe que nada foi reservado antes dele (`reserved == 0`), e o PanVK sempre reserva os valores dele.
- Tamanho: mais de 300 linhas, no compilador e nos comandos. Risco alto. O PPSSPP já manda as matrizes por push
  constants (0007: 13,3 → 15,3 num jogo, nada no outro), o jeito que o Vulkan oferece para isso, e é o único programa
  da imagem que se sabe usar o PanVK. Ganho esperado a mais: perto de zero.

**G6, vértice que espera os pontos do quadro anterior: medir o teto antes de propor.**
- Confirmado: todo envio espera o `queue->sync` do anterior. Mas tirar essa espera não basta. O kernel trata cada
  bloco da lista de um envio como escrita (`panfrost_acquire_object_fences`) e põe em fila quem divide um bloco. Todos
  os envios com geometria listam o mesmo `tiler_heap`, e todos listam o `sample_positions`.
- O `tiler_heap` é dependência real: a pintura lê dele a lista de polígonos que o vértice seguinte sobrescreveria.
  Seriam precisos dois, alternados, mais o rastreio de texturas e buffers, que hoje não entram na lista.
- **O driver GLES tem a mesma fila**, pelos mesmos dois blocos (`pan_jm.c`). Uma correção ali serviria a todos os
  sistemas em que a GPU é o limite; Saturn e N64, limitados pela CPU, ganhariam pouco.
- A geometria e a pintura dividem os mesmos núcleos da GPU, então o ganho é menor que a soma dos tempos. O teto sai
  do rastro do kernel: tempo de geometria e de pintura por quadro, e quanto uma espera a outra (tarefa 2.2).
- Tamanho: 200 a 400 linhas no PanVK. Risco alto: um erro aparece como imagem quebrada de vez em quando.

**G7, desenho com índices sempre indireto: não fazer agora.**
- O driver precisa do menor e do maior índice para reservar a saída dos vértices, e o conteúdo dos índices só é final
  no envio. Por isso são três trabalhos a mais, em série: grava um valor, procura os limites, corrige o desenho.
- Procurar na CPU no envio só vale para buffer que a GPU não escreve, e lê memória talvez sem cache (o G8 do GA36).
- Tamanho: 150 a 300 linhas. Risco médio. O PPSSPP já desenha sem índices (0004). Só volta se outro programa em Vulkan
  entrar na imagem.

**G12, a lista de blocos do command buffer inteiro em cada lote: o melhor candidato do Vulkan.**
- Cada lote lista todos os blocos de descritores, saídas de vértice e pilha do command buffer, e tira os repetidos
  comparando todos com todos. O custo cresce com o quadrado do tamanho do quadro.
- O kernel usa a lista para a fila e para segurar a memória até o fim. No PanVK a fila já vem do `queue->sync`, então
  listar só os blocos usados pelo lote não perde ordem. Falta conferir a vida dos blocos quando o command buffer é
  reiniciado.
- Tamanho: 10 a 60 linhas. Risco baixo a médio. Dá para imitar de fora, encurtando a lista no `ioctl` (D3).
- Ganho: o contorno 0008 rendeu 8,1 → 10,5 num jogo. A imitação deve ser medida com ele desligado, para saber se o
  driver o substitui, e ligado, para saber o que ainda sobra.

**Ordem para a 3.1:** G12, depois G6 se o teto medido compensar. G5 e G7 ficam no emulador.

## Patches do lima escritos (2026-12-28)

Só mudam `src/gallium/drivers/lima`. No PC, a biblioteca do lima compila com os dois juntos, sem aviso nos arquivos
mudados. **Nada foi executado ainda**, nem no PC nem no GA36: o ganho e a imagem não foram medidos.

**`lume-gpu-0004`, textura nova sem esperar a GPU (L1).**
- Motivo, por leitura: ao receber uma textura, o lima manda à GPU o que estava pendente e espera sem limite. Um
  emulador que envia a imagem a cada quadro pode ficar parado ali.
- O que muda: se a textura inteira é trocada e o bloco dela está em uso, o driver pega outro bloco e segue. O antigo
  volta ao estoque quando a GPU termina; o kernel o mantém no endereço até lá (`lima_vm_bo_add` no envio).
- Fica como antes: troca de só uma parte, textura com vários tamanhos (mipmap) ou com MSAA, bloco dividido com a tela
  ou com outro programa, e buffers que não são textura.
- Um trabalho pendente que desenha na textura é enviado antes da troca, porque o endereço dele só é escrito no envio.
- Ganho esperado: menos tempo parado onde a espera existe; nenhum onde a GPU já terminou. Tamanho a medir (6.1).
- Risco: médio. Mais um ou dois blocos por textura enviada, e um erro apareceria como imagem velha ou trocada.
- **Resultado (2026-12-28): sem ganho, não entra.** N64, SNES e Game Boy no GA36, A,B,B,A: mesma velocidade, e a espera
  não apareceu nem no driver de hoje (`docs/tuning/ga36.md`). Só volta com um jogo em que a espera seja medida.

**`lume-gpu-0005`, teto para os blocos guardados (L7).**
- Motivo: a spec exige um teto, e o lima só devolve um bloco depois de mais de 6 s parado. O 0004 faz girar mais blocos.
- O que muda: até 32 MB guardados por programa, como no panfrost. Acima disso, saem os mais antigos.
- Ganho esperado: nenhum em velocidade; é proteção de memória.
- Risco: baixo. Um jogo que gire mais de 32 MB pediria blocos ao kernel com mais frequência; a 6.1 mede isso.
- **Parado desde 2026-12-28.** No GA36 sobram cerca de 300 MB de RAM com um jogo aberto (`docs/tuning/ga36.md`). Só volta
  se o driver de teste mostrar mais que poucos MB guardados. O teto vale só para a memória guardada: limitar o total
  faria a criação de texturas falhar.

## Conversa com o kernel (leitura, 2026-12-28)

O que cada driver pede ao kernel, pelo código. Quantas vezes por quadro, e quanto custa, é a tarefa 7.1.

| Driver | O que acontece | Caminho possível | Onde |
|---|---|---|---|
| panfrost | Cada bloco que entra no estoque ou sai dele faz uma chamada (`MADVISE`); o 0003 já tira a do nome do bloco | não avisar o kernel dentro do teto de 32 MB | Mesa |
| panfrost | O kernel trata todo bloco da lista como escrita e põe em fila trabalhos que só leem (G6) | marcar o que é só leitura | kernel e Mesa, interface nova |
| lima | Bloco novo custa criar, perguntar o endereço, ligar à memória e preencher as páginas | reusar mais (L3, 0004) | Mesa |
| lima | Cada busca no estoque pergunta ao kernel se o bloco está livre (L3) | lembrar o último envio que usou o bloco | Mesa |
| lima | Cada imagem são dois envios, geometria e pontos, e cada um confere a lista de blocos inteira | um envio só com os dois | kernel e Mesa, interface nova |
| lima | Cada `flush` com cerca exporta um arquivo de sincronização | exportar só quando alguém o usa | Mesa |

O lima já diz ao kernel o que é leitura e o que é escrita; o panfrost não consegue.

## Memória do RetroArch e OpenGL ES (2026-12-28)

**L10, os 62 MB do RetroArch no GA36: são do menu, não do driver.** Um jogo de SNES, blocos listados pelo próprio driver
(`LIMA_DEBUG=bocache`), uma rodada por menu, sem os 2 x 16 MB que o driver reserva e quase não ocupa:

| `menu_driver` | Em uso | Blocos de 256 KiB | Guardados pelo driver |
|---|---|---|---|
| `ozone` | 63,3 MB | 198 | nenhum |
| `rgui` | 11,8 MB | 19 | nenhum |
| `null` | 10,6 MB | 18 | nenhum |

**Decisão do usuário (2026-12-28): `rgui`, com as cores do Lume.** O tema e a troca nos cartões são da coordenadora.

Ao abrir um jogo, o RetroArch carrega todos os ícones do Ozone (`ozone_context_reset`). O ajuste é no RetroArch e fica com
a coordenadora. O driver não guardou nada nesse caso, o que reforça o 0005 parado.

**Decisões do usuário:** o RetroArch deve consumir o mínimo; se a interface mudar, usa as cores do Lume se possível; as
melhorias de OpenGL ES 2 abaixo estão aprovadas; elas e os recursos novos valem para as duas GPUs; o G12 está aprovado,
com a imitação antes. Um patch por vez, cada um com o seu A/B, e sem ganho medido não entra.

| Melhoria | De quem |
|---|---|
| L1 (0004), L2, L3, L4 e L5, depois G9 | driver |
| Avisar que a profundidade não será mais usada | emuladores, com a coordenadora |

**Recursos novos.** Só o que um programa da imagem usaria:
- **Ler a cor e a profundidade da tela no shader (`framebuffer fetch`).** O panfrost já oferece a cor. No lima, a instrução
  aparece no desmontador (`fb_color`, `fb_depth`), mas o compilador não a gera. O GLideN64 tem um caminho para ela em
  OpenGL ES 2. O PPSSPP só a usa em OpenGL ES 3 e precisaria de um patch próprio. Ganho a medir.

## O sistema como um todo: candidatos (leitura do GA36, 2026-12-28)

Lido no console, imagem `20261228-200946`, kernel 7.3.9. Nenhum foi medido; a ordem é um palpite, e o perfil da 8.1 decide.

| Id | O que se viu | O que tentar | Risco |
|---|---|---|---|
| S1 | Todas as interrupções de aparelho (GPU, tela, DMA do som, cartão, USB) são atendidas no núcleo 0 | Levá-las para um núcleo que não seja o da thread de emulação; o `lume-power` já tem as chaves (`game_cpus`, `irq=`, `background_cpus`), sem uso e sem A/B: o usuário cancelou a medição em 2026-12-20 | baixo |
| S2 | 1,5 a 1,8 milhão de avisos entre núcleos ("function call") por núcleo em 2 h 09 min, contando o menu | Descobrir quem os manda durante um jogo; pode ser só thread acordando thread | só medir |
| S3 | O `memcpy` da musl no armv7 já é em assembly, sem NEON; o `memset` está por confirmar. `memcpy` NEON dentro dos cores não ganhou no N64; no SNES a comparação não foi justa | Só se o perfil mostrar a musl pesando no GA36 (no N64 do R36S são 3,6%) | médio |
| S4 | No N64 do R36S o kernel é 20,5% da CPU do emulador | Separar faltas de página, chamadas do driver e som; no GA36 não há medida | só medir |
| S5 | O kernel limpa toda variável local e vigia a pilha em cada função (`INIT_STACK_ALL_ZERO`, `STACKPROTECTOR_STRONG`), e troca domínios a cada acesso à memória do programa (`CPU_SW_DOMAIN_PAN`) | Medir o custo com um jogo; a variante de kernel `40-no-mitigations` (`kernel/variants/`) já existe para outra parte das proteções, sem resultado de jogo registrado. Tirar diminui a segurança: a escolha é do usuário | segurança |

Páginas grandes (2 MB) não são opção no GA36 de hoje: o kernel usa a tabela de páginas curta (sem `ARM_LPAE`).

### O que o linux-zen tem para os consoles (pergunta do usuário, 2026-12-28)

Lido o patch `v7.3.9-zen1`, da mesma versão do nosso kernel. Quase tudo é para PC (x86, AMD, Intel, rede, disco virtual). O próprio texto dele diz que troca vazão e energia por resposta rápida.

| Peça | Nos consoles | Destino |
|---|---|---|
| Fatia de CPU de 0,4 ms por base (a nossa é 0,7), troca de núcleo de 0,3 ms (0,5), 8 threads por rebalanceamento (32) | Ajustável com o kernel de hoje, em `/sys/kernel/debug/sched` | R36S, A,B,B,A, 2026-12-28: N64 94,4/94,9/93,9/94,1%, sem diferença; SNES com a mesma velocidade e 8,43/8,02 ms (nosso) contra 7,77/7,82 ms (zen) por quadro, dentro da variação entre rodadas. Falta o GA36 |
| `evdev`: fechar um controle sem esperar o kernel inteiro (`call_rcu`) | O nosso espera (`synchronize_rcu`) | Medir a espera ao abrir e fechar um jogo; patch pequeno se pesar |
| Kernel com `-O3` | Usamos `-O2` | Depois: o kernel é 9,3% da thread de emulação no N64 e 2,6% no SNES |
| Preempção total e HZ alto | R36S: total e 250 Hz; GA36: `VOLUNTARY` e 100 Hz | As variantes `11-preempt-full`, `20-hz-250` e `21-hz-1000` existem, sem medida |
| Swap sem leitura adiantada | Já é assim nos dois | Nada |
| Escalonador PDS/BMQ | Troca o escalonador inteiro por um fora do kernel oficial. O `uclamp` vira função vazia (o `lume-power` tem as chaves, hoje nenhum perfil as usa) e saem `SCHED_CACHE` e o agrupamento automático | Não proposto |
| BBR3, `vhba`, x86, AMD, trava de barramento | Sem uso | Nada |

### Kernel de baixa latência no GA36 (pergunta do usuário, 2026-12-30): plano do A/B

**O que se compara.** O R36S já usa preempção total e 250 Hz. As três variantes ficam em `kernel/variants/ga36/`:

| Nome | Preempção | Relógio | Opções que mudam no `.config` |
|---|---|---|---|
| hoje | `VOLUNTARY` | 100 Hz | nenhuma |
| `11-preempt-full` | total | 100 Hz | 15 (a preempção, o RCU preemptível, a contagem e as travas que deixam de ser embutidas) |
| `20-hz-250` | `VOLUNTARY` | 250 Hz | 3 |
| `15-preempt-full-hz-250` (nova) | total | 250 Hz | as 18 juntas |

Conferido em 2026-12-30 só com o configurador do kernel 7.3.9, sem compilar: as três resolvem, nenhuma opção pedida se perde, e a configuração "hoje" sai igual à do último build.

**O que esperar, lido no código (hipótese, não medida).**

- **250 Hz pode importar aqui.** O kernel só encerra a vez de uma thread num tique, a menos que tenha `HRTICK` ligado. Ele vem ligado só com `HRTIMER_REARM_DEFERRED`, que a configuração do GA36 não tem. Com 100 Hz, uma thread que divide o núcleo pode segurar a outra por até 10 ms, mais de meio quadro; com 250 Hz, 4 ms.
- **Preempção total deve mudar pouco.** Uma thread que acorda já tira a outra do núcleo nos dois modelos, quando esta roda código do programa. A diferença só existe quando ela está dentro do kernel, e o kernel é perto de um décimo da thread de emulação no N64.
- **Nenhuma das duas dá mais CPU.** Um jogo preso numa thread só não acelera. O ganho possível é em som e em quadros atrasados.

**Antes de instalar:** cartão novo no GA36, o OK do usuário para o kernel e o usuário por perto (o GA36 já ficou desligado uma vez ao reiniciar). Os quatro kernels saem do mesmo código, com a mesma imagem de sistema; só mudam o kernel e os módulos.

**Ordem.** Cada troca de kernel pede uma gravação e um reinício, então os quatro entram numa sequência espelhada: hoje, 11, 20, 15, 15, 20, 11, hoje. São 8 partidas de cerca de 20 minutos, perto de 2h40 (estimativa). Com pouco tempo: hoje, 15, 15, hoje (1h20); só se a 15 ganhar vale separar as duas.

**Em cada partida,** com a CPU no perfil normal de cada sistema, começando a 58 °C ou menos, na mesma cena salva:

| Cena | Por quê | Ferramenta |
|---|---|---|
| Saturn, luta | a mais sensível a threads que se esperam | `saturn_ab.py`, plano `saturn-ga36` |
| Saturn, filme | som e leitura do disco contínuos | a mesma |
| N64 pesado | emulador e thread do GL ao mesmo tempo | `driver_ab.py` |
| PSP, futebol | a cena que o usuário pediu | o roteiro da sessão psp |
| Um sistema leve | não pode piorar nem gastar mais | `driver_ab.py` |
| Launcher parado, 3 minutos | CPU e trocas de contexto sem jogo | `/proc/stat` |

**O que se mede:** velocidade, segundos lentos, quadros atrasados, falhas de som, CPU por quadro de cada thread, clock médio e temperatura. O atraso do acordar vem do rastreio `sched_waking` e `sched_switch` do próprio kernel, numa janela separada de 10 s, porque o rastreio tem custo: mediana, 99% e o pior, das threads de emulação, de som e do GL. A bateria é medida só entre "hoje" e a melhor, fora do carregador, 20 minutos de cada no sistema leve.

**Critério.** Entra a variante que diminui segundos lentos, quadros atrasados ou falhas de som além da diferença entre as duas rodadas de "hoje", sem piorar nenhuma cena, o launcher parado nem a bateria. Na luta do Saturn o mesmo core varia cerca de 2 pontos entre rodadas: diferença até aí é empate. Menos atraso ao acordar, sozinho, não basta. Empate fica com o kernel de hoje.

**Riscos e volta.**

| Variante | Risco |
|---|---|
| `20-hz-250` | Baixo. Mais interrupções com a CPU ocupada (parada, ela continua sem tique), e o clock pode reagir mais cedo e gastar mais |
| `11-preempt-full` | Médio. Um defeito de corrida num driver, hoje escondido, pode aparecer: painel, controle, lima e os nossos patches nunca rodaram assim no GA36. Um pouco mais lento nas travas |
| `15-preempt-full-hz-250` | Os dois juntos |

- As três trocam o kernel e os módulos. A 11 e a 15 mudam a base de todos os drivers, então pedem também 30 minutos de jogo, suspender e acordar com o usuário, som, USB e Wi-Fi.
- **Volta com o console ligando:** `lume push --console ga36` devolve o kernel de hoje, porque `latest` não muda.
- **Volta com o console sem ligar:** só com o cartão no PC, repondo o kernel e os módulos de hoje. Guardar antes uma cópia da partição `BOOT`.

**`PREEMPT_RT` fica fora.** Ele transforma quase todas as travas do kernel em travas que dormem e as interrupções em threads: o pior atraso cai, mas cada chamada ao kernel fica mais cara, e aqui falta CPU. O som do Lume trabalha com folga de milissegundos, não de microssegundos, e nenhum driver do GA36 foi provado nesse modo.

## Open Questions

Nenhuma que mude a primeira onda. Os patches de G3 a G9 dependem do que a investigação mostrar e da aprovação do usuário.

**Demanda do N64, muitos desenhos de poucos vértices (2026-12-28, só leitura): o lugar é o emulador.**

- O rastro de uma imagem tem 256 desenhos: 211 de 6 vértices, 44 de 12 e um de 36. Entre um e o seguinte, em **250 deles só mudou um uniforme** (uma cor, um degrau por faixa); a textura trocou em 6. O pedido dizia que só a textura mudava.
- No lima, um desenho com uniforme novo precisa de outro bloco de uniformes, de outro estado de pintura (`lima_pack_render_state`, que guarda o endereço dos uniformes e dos varyings) e de outros comandos de vértice. O descritor da textura já não é refeito quando ela não muda.
- **Teto no driver:** as funções do lima que rodam por desenho somam perto de 3,5% da thread no perfil do N64. Um caminho curto guardaria só uma parte disso.
- **No emulador** a cor pode ir em cada vértice: os desenhos com a mesma textura e o mesmo estado viram um só, e somem também o trabalho do Mesa, do `glDrawArrays` e do próprio core. Sem patch de driver, a menos que o resultado do n64 mostre outra coisa.

**Quem aprova patch novo de driver (usuário, 2026-12-29, na sessão desta change):** "a coordenadora pode aprovar os patches de driver também". A proposta vai a ela com o plano, o motivo medido, o risco e como desfazer; a decisão fica em `decisions.md` e no resumo ao usuário, que pode mudar qualquer uma. Continua só com o usuário: o que pode impedir o console de ligar, o que diminui uma proteção e qualquer publicação. Os patches seguem só no Lume, marcados como feitos por IA.

## Propostas da 3.1, por ganho esperado (2026-12-29)

**Decisão da coordenadora, 2026-12-29:** A e C aprovadas para escrever e medir; B só depois de a A ganhar, com proposta nova; D só medida. A A pode entrar na imagem da manhã se passar no portão (ganho, atraso do controle igual, 30 minutos sem travar, menu por cima, volta ao launcher, fotos iguais também com a variável desligada). A C fica só como medida.

**De onde sai o ganho.** N64 pesado no GA36: 17,9 ms por quadro na thread de emulação, que usa 98% de um núcleo; para 100% bastam uns 16,4. Nela, o driver gasta **3,20 ms** e o kernel **1,74 ms** (`cache/tmp/gpu-driver/groups.py` sobre o perfil C de 2026-12-28). No R36S, 22,2% e 10,2% de 17,8 ms: 3,95 e 1,8 ms.

| Trabalho do driver, GA36 | ms por quadro |
|---|---|
| Texturas e filtros (estado do GL) | 0,75 |
| Desenho e estado do GL | 0,67 |
| Montar o desenho no lima | 0,67 |
| Blocos e envios no lima | 0,43 |
| Vértices | 0,24 |
| Programas e uniformes | 0,22 |
| Outros | 0,22 |

Nenhuma função passa de 0,2 ms: **um patch pontual não paga** (0004, 0006 e 0007 já mostraram). Serve o que mexe no conjunto.

| # | Proposta | Teto medido | Esperado (estimativa) | Risco | Desfazer |
|---|---|---|---|---|---|
| A | **lima: o driver do N64 em outra thread** (`glthread` do Mesa) | 4,9 ms | 1,5 a 3,5 ms | médio | tirar a variável `mesa_glthread` do emulador |
| B | O mesmo no panfrost, só se o A ganhar | 5,8 ms | 1,5 a 4 ms | médio | o mesmo |
| C | **Compilar o driver para o processador do console**: `-mcpu`, LTO e depois PGO | 3,2 ms (GA36), 3,95 (R36S) | 0,2 a 0,6 ms | baixo | voltar o pacote |
| D | Sem conferência de erros do GL (`MESA_NO_ERROR=1`) | não medido | até 0,2 ms | médio: erro de GL do programa vira falha | tirar a variável |

**A. O driver em outra thread.** O programa só anota as chamadas, e uma segunda thread as executa; há núcleos parados. O Mesa traz isso pronto e o recusa no lima porque o driver não declara `map_unsynchronized_thread_safe`.
- *Já descartado antes, sem ter sido testado:* o A/B com LÖVE de 2026-11-20 ("sem ganho") e a nota do `codigo-emuladores.md`. A variável não tinha efeito, porque nenhum driver **nosso** declara o recurso (iris, radeonsi, zink e asahi declaram).
- *Patch:* só na pasta do lima, umas 20 linhas. O bloco pedido pela outra thread não usa a reserva de memória do contexto, a ligação do bloco à memória passa a ser feita uma vez só com duas threads, e o recurso é declarado. A lista de blocos guardados já tem trava.
- *O que pode comer o ganho:* cada textura enviada, leitura da tela e troca de contexto espera a outra thread. Falta contar isso no Glide64. O 0018 do n64, que junta desenhos, também reduz o que há para tirar.
- *Onde não ajuda:* PSP (já desenha em thread própria, e quem limita é a outra), sistemas 2D (a imagem já vai pela thread de vídeo) e o Saturn do GA36 (desenho em software).
- *Prova:* ligado só no emulador testado. N64 pesado e leve, imagem igual, menu do Lume por cima, volta ao launcher, 30 minutos.

**B.** O Mesa pede que o código das pastas do panfrost não seja feito por IA. Como o 0003, ficaria só no Lume, marcado e nunca enviado; o aviso vale de novo aqui.

**C.** O pacote usa as opções genéricas do Alpine, com LTO desligado, e nenhuma outra foi medida. Vale para todo programa que desenha: jogos, launcher e PSP. Um passo por vez: `-mcpu` e LTO, sem mudar código; o PGO treina no console, só se o primeiro ganhar.

**Fora da lista:** o envio à GPU (11 a 13 por imagem no N64 do GA36, 0,8 a 1,6 ms) é trabalho do kernel e entra no A, porque sai junto da thread. Falta saber quem pede tantos.

### A, prova no PC: ThreadSanitizer (2026-12-29)

`tools/gpu-driver-ab/glthread_race.c`, 200 imagens, com o Mesa em x86_64 e as conferências internas ligadas, sobre a GPU simulada do próprio Mesa (`drm-shim`).

| Driver | `mesa_glthread` | Conflitos na GPU simulada | No lima | No código comum do Mesa |
|---|---|---|---|---|
| Com o 0008 | desligado | 0 | 0 | 0 |
| Com o 0008 | ligado | 152 | **0** | 3 |
| Controle: só o recurso declarado, sem a correção da reserva | ligado | 228 | **a maioria dos outros 20** | o resto |

- O controle mostra que o teste enxerga o problema: ele acusa a reserva de memória do contexto (`slab_alloc` em `lima_transfer_map`), que o 0008 deixa de usar.
- Os 3 do Mesa são um `assert` que lê um contador sem trava (`bufferobj.h:150`). O pacote é compilado sem `assert` (`b_ndebug=true`).
- **O que esta prova não alcança:** a GPU de verdade (a simulada não desenha e responde na hora a toda espera), a ordem em que as escritas do processador chegam à memória da GPU no ARM, o RetroArch, o Glide64 e o `lume-menu` por cima. Isso fica para o GA36, onde o mesmo teste confere as cores (`CHECK=1`).

**Ordem das escritas no ARM, conferida no código (2026-12-29).** O programa escreve os vértices em memória sem cache (`map_wc`, `lima_gem.c:257`) e outra thread manda desenhar. As barreiras no caminho:

1. O programa entrega o lote pela fila do Mesa, sob uma trava (`u_queue.c`): soltar e pegar a trava ordena as escritas entre os dois núcleos.
2. A thread do driver chama o kernel, que entrega a tarefa ao agendador; ele a inicia em outra thread, que pode estar em outro núcleo. Isso já é assim hoje, sem o 0008: o núcleo que liga a GPU já podia ser diferente do que escreveu os vértices.
3. `lima_gp_task_run` liga a GPU com `writel`, que no ARM executa `dsb st` antes de cada escrita (`io.h:176` e `301`, `barrier.h:66`), depois de `lima_sched_run_job` esvaziar o cache L2 da GPU.

Pela leitura não falta barreira. É análise de código, não prova: no GA36 o `glthread_race` faz, em metade das imagens, 5 desenhos pequenos por célula com a cor certa só no último, e na outra metade manda também texturas pequenas; uma escrita atrasada deixa a cor velha. Com esses casos, o ThreadSanitizer repetido no PC segue com 0 conflitos no lima (57 na GPU simulada, 4 no mesmo `assert`).

### 0007 reaberto, sozinho (2026-12-29)

**Motivo medido:** num jogo de N64 do GA36 (perfil da sessão `n64`, quadros 1500 a 2100), 7,1% das amostras da thread de emulação caem no laço de `lima_job_add_bo` que procura o buffer na lista do envio: cerca de 1,6 ms por quadro. O endereço foi conferido no driver instalado. Na cena da primeira medida eram 0,8%, e por isso a recusa de 2026-12-28 não valia para todos os jogos.

- O patch não depende mais do 0006. A coordenadora aprovou medir de novo; entra sozinho se ganhar acima do ruído e der as mesmas fotos e velocidade no launcher, N64, SNES, PSP e Saturn, porque não tem variável que o desligue.
- A posição guardada é só uma dica: ela é comparada com o tamanho da lista antes da leitura, e o item lido tem de ser o próprio buffer. Se não for, vale a busca completa.
- **Prova no PC,** `tools/gpu-driver-ab/glshare_race.c`: duas threads, cada uma com o seu contexto e duas imagens abertas, desenham com os mesmos 64 buffers em ordens diferentes, mais buffers recém-criados. Numa versão de teste, cada resposta da dica é comparada com a busca completa.

| Versão | Resultado |
|---|---|
| Com o 0007 e o 0008, segunda thread desligada e ligada | 800 imagens em cada caso; nenhuma comparação falhou e nenhum aviso cita o lima |
| Estragada de propósito, sem conferir o buffer | barrada pela comparação |

- Os 22 avisos fora da GPU simulada são do código comum do Mesa, com os dois contextos; o driver sem o 0007 dá os mesmos tipos.
- **Não alcança:** a GPU de verdade e as cores. No GA36, o mesmo teste roda com `CHECK=1`.
