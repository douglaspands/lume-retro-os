# Design

## Contexto

O motivo está na proposta. O estado de hoje, que molda a solução:

- **R36S (RK3326):**
  - a GPU usa a tabela do `px30.dtsi` mainline, com teto de 480 MHz;
  - o cartão de fábrica (ArkOS, kernel 4.4 da Rockchip) tem `opp-520000000` com 1,15 V (`opp-microvolt-L0`) na tabela da Mali;
  - a CPU tem o mesmo teto nos dois, 1296 MHz;
  - o driver de clock da RAM (`rockchip,px30-dmc`) está `disabled` também na fábrica: a RAM fica no clock do bootloader nos dois sistemas.
- **GA36 (A33):**
  - a tabela do `sun8i-a33-ga36-mb-v1.2.dtsi` vai até 1200 MHz a 1,32 V (requisito "Frequências de 1104 e 1200 MHz no GA36");
  - a GPU já tem o ponto de 408 MHz da fábrica (lume-gpu 5.7);
  - a fábrica (EmuELEC) chega a 1344 MHz de `cpuinfo_max_freq` (`docs/referencia/ga36-emuelec/README.md`), e a tensão desse ponto ainda não foi lida: ela está no FEX/`script.bin` da imagem de fábrica.
- **`lume-power` e `lume-powerctl`:**
  - os perfis têm `min`/`max` da CPU e `gpu_min`/`gpu_max` da GPU, e só aceitam pontos da tabela (`docs/LOGS.md`, "Energia");
  - o `power.conf` já tem chaves de console como `charge` e `battery shutdown=`, publicadas no `power.state` e lidas pela tela Energia (battery-tracking 6.5).
- **PPSSPP:**
  - a fábrica do R36S usa o 1.17.1 em OpenGL, com `ForceMaxEmulatedFPS = 30`, `SkipGPUReadbackMode = 1`, `FrameSkip = 1` automático e `BloomHack = 3`, mais 19 arquivos por jogo no `EASYROMS`;
  - o Lume usa o 1.20.4 em Vulkan, sem limite de fps e sem pular a leitura.
- **N64:** na fábrica do R36S, o padrão é o mupen64plus standalone com o plugin Rice; no Lume, é o `parallel_n64` do RetroArch.
- **Processos:** a fábrica roda os emuladores com `nice -n -19` depois do `perfmax`.

## Objetivos e não objetivos

**Objetivos:**
- O modo overclock usa só pontos com a tensão de uma tabela validada pela fábrica, nunca uma tensão inventada. Os pontos de teste da D8 seguem a mesma regra, com a tensão de um projeto da comunidade que já usa o ponto no mesmo SoC.
- Toda configuração de fábrica entra no Lume só por A/B medido no Lume, e as gráficas só com a imagem conferida pelo usuário.

**Não objetivos:**
- O driver fechado da ARM (`libmali`). Ele exige o kernel 4.4 e é fechado, contra o projeto autocontido e aberto. A diferença de driver fica para o compilador aberto da `lume-gpu` (4.4 e 4.7).
- Bootar os sistemas de fábrica ou medir neles (decisão do usuário).
- Overclock acima das tabelas de fábrica na imagem, ou da RAM. O DMC está desligado na fábrica também, então não há tabela validada em uso. A exceção são os pontos de teste da D8, só num kernel de experimento.

## Decisões

### D1. Os pontos novos ficam na tabela do kernel, e o teto vem do serviço

O `opp-520000000` do R36S e o `opp-1344000000` do GA36 entram no device tree, numa série numerada do projeto, com a tensão da fábrica. Sem o modo overclock, o `lume-power` limita o teto:
- na GPU, pelo `max_freq` do devfreq;
- na CPU, pelo `scaling_max_freq`.

O limite vale em todo cenário, inclusive no boot. O serviço já é quem escreve esses limites a cada troca de cenário.

**Alternativa recusada:** dois device trees, com e sem overclock, escolhidos no boot. Seria mais seguro, porque o kernel nunca veria o ponto, mas exigiria reiniciar para trocar, e o pedido é uma linha na tela que vale no próximo jogo.

**Janela do boot:** até o `lume-power` subir, o governor do kernel poderia usar o ponto novo. O teto passa a ser aplicado na primeira coisa que o serviço faz, e um teste do serviço prova isso.

### D2. A chave `overclock on|off` no `power.conf`

A gramática é a mesma do `charge` e do `shutdown`: a linha da imagem (`off`), a do cartão por cima, e o `power.state` publica `overclock on|off`, mais os pontos que o modo libera neste console. A tela Energia lê e grava pelo `PowerConf::set`, como as outras linhas, e manda `reload`.

Os perfis de jogo da imagem ganham faixas que só valem com a chave ligada: `gpu_max_oc` no R36S, `max_oc` no GA36. Quando a chave está desligada, o perfil é cortado para o maior ponto mainline, com uma linha no log (cenário do requisito). Assim, o perfil continua sendo um só arquivo por console.

### D3. A tensão do 1344 MHz do GA36 vem da imagem de fábrica

A tarefa de análise lê o `script.bin`/FEX da imagem do GA36 (montagem por loop só para leitura), na tabela `dvfs_table` da CPU. O ponto entra com essa tensão, e só se ela couber no `reg_dcdc3` do device tree e na faixa do AXP223. Se não couber, o ponto não entra, e o modo no GA36 fica sem efeito na CPU, registrado na tarefa.

### D4. As configurações de fábrica testadas no Lume

O A/B usa as ferramentas que já existem:
- `ppsspp_bench --set` para o PSP;
- `tuning_ab` para os cores do RetroArch;
- um plano novo para o N64 standalone, se ele entrar como runner de teste.

Toda opção gráfica tem a imagem conferida pelo usuário durante a medida, ou por uma captura lida e apagada em seguida (lição de 2026-12-14: o `SkipBufferEffects` apagou a imagem e deu "30 fps").

Os candidatos, nesta ordem:
1. `ForceMaxEmulatedFPS = 30` (PSP, por sistema ou por jogo);
2. `SkipGPUReadbackMode = 1`;
3. `FrameSkip = 1` automático contra o 2 de hoje;
4. `BloomHack`, só onde a resolução interna passar de 1x;
5. OpenGL contra Vulkan com essas opções;
6. o mupen64plus standalone com o Rice no N64, como alternativa por jogo, nunca no lugar do padrão sem o olho do usuário;
7. a prioridade do processo do emulador (`nice`), conferida contra o `lume-powerctl` 5.4, que já fixa a afinidade e o `uclamp`.

### D5. Ajuste por jogo pelo arquivo do próprio emulador

O PPSSPP lê `PSP/SYSTEM/<código>_ppsspp.ini`. O mecanismo é o que foi testado e revertido em 2026-12-14, desta vez com cada entrada conferida pela imagem:
- uma lista de fábrica `per-game.conf` com o código do jogo e as chaves;
- o `ppsspp-run` cria o arquivo só quando ele não existe, a partir do ini do usuário, e corrige o backend de vídeo também nos arquivos por jogo.

Os códigos da lista não são nomes de jogo e não vêm do conjunto de teste privado: são os da imagem de fábrica e da comunidade.

### D6. PPSSPP 2.0 no mesmo A/B

O pacote de teste `ppsspp-standalone-next` vai para `/run/ppsspp-builds/next/` com os assets e o SDL3 dele, e o `ppsspp_bench --builds` alterna as versões. O 2.0 só entra na imagem, no lugar do 1.20.4, se ganhar nos três jogos sem perder a imagem, os controles e o save state do Lume. Isso exige portar a persona do `lume-input` e o patch 0002 para o SDL3, já feito no pacote de teste.

### D7. Overclock por jogo

Pedido do usuário em 2026-12-15. Ele decidiu ter os dois: a linha da Energia e a do jogo.
- **Formato:** a linha `overclock_game <chave> on|off` no `power.conf` do cartão. A `<chave>` é a `power::game_key` da ROM (D18 da `game-governor`), nunca o nome. O nome da linha é próprio porque o `pw_rec overclock` do serviço não separa uma linha `overclock <chave>` da linha global. "Padrão" é a ausência da linha: escolher Padrão apaga a linha do jogo pelo `PowerConf`.
- **Serviço:** o `lume-run` já manda a chave no evento `game` (`PW_GAMEKEY`). No `pw_resolve` do cenário jogo, o `lume-power` usa a linha do jogo quando ela existe e, senão, a global. Fora do cenário jogo, nada muda: o launcher e o menu ficam no teto mainline. A linha de log do perfil diz de onde veio a escolha (`overclock game on|off` ou `overclock global on|off`).
- **Tela:** a linha Overclock fica nas Configurações do jogo, depois de Emulador, Aspecto e Shader. Ela aparece com qualquer emulador, também nos standalone como o PPSSPP, e só quando o `power.state` publica `overclock_points`. Grava pelo `PowerConf::set` e manda `reload`, como a linha da Energia, sem confirmação.

**Alternativa recusada:** um perfil inteiro por jogo (`game <chave> <perfil>`) com as faixas de overclock. O usuário teria de escolher um perfil, e o perfil e o modo são coisas separadas.

### D8. Pontos de teste de 1416 e 1512 MHz da CPU no R36S (pedido do usuário, 2026-12-17)

A tabela da fábrica do R36S para em 1296 MHz, o mesmo teto do Lume (`docs/referencia/r36s-arkos/README.md`). Outros sistemas para o mesmo aparelho chegam a 1416 e 1512 MHz. O usuário pediu esses pontos para teste.
- **Onde:** só num kernel de experimento, `kernel/variants/r36s/cpu-oc-test` (um trecho do device tree com os dois pontos), construído com `lume build kernel --console r36s --variant cpu-oc-test` e enviado com `lume push --build <id>`. Esse build nunca é o `latest`, e um `lume push` comum devolve o kernel normal. A imagem e o modo overclock não mudam.
- **Tensão:** a de um projeto da comunidade que já usa o ponto no RK3326 (dArkOS, ROCKNIX ou outro), lida do código dele com crédito e anotada em `docs/referencia/`. O valor só entra se couber na faixa do regulador da CPU (RK817) e no `rockchip,max-volt` do device tree. Se precisar passar do 1,35 V da fábrica, o valor e a fonte vão para o usuário antes do build. Sem fonte, o ponto não entra.
- **Como medir:** com o clock fixo pelo `lume-power set` (um perfil de teste no `power.conf` do cartão, `min` e `max` no ponto), a GPU fixa em 480 MHz, e a ordem 1296, 1416, 1512 MHz. A 7.2 confere se o modo manual deixa a CPU passar do teto mainline; se não deixar, o teste usa o `scaling_max_freq` direto, só durante a medida.
- **Ordem da prova:** primeiro o estresse da CPU sem jogo aberto e com a `ROMS` quieta, 30 min em cada ponto, olhando a temperatura e a queda de clock pelo kernel. Só depois os jogos de PSP e N64.
- **Volta:** `lume push`, e o perfil de teste sai do cartão.
- **Decisão:** a prova diz se algum ponto é estável e ganha. Entrar no modo overclock é outra decisão do usuário, com uma tarefa nova que muda a imagem e a spec.

### D9. Modo desempenho: global, por sistema e por jogo (pedido do usuário, 2026-12-17)

O usuário perguntou se os jogos ficam no `ondemand` ou no `performance`. Hoje a CPU do R36S só fica no `performance` no PSP e no N64; nos outros sistemas roda no `schedutil`. No GA36, todo jogo passa pelo `lume-powerctl` (`controller=auto`). O usuário pediu poder deixar sempre no desempenho, por console e por jogo, só com Ligado e Desligado.

- **Formato,** no molde do D2 e do D7, no `power.conf` do cartão:
  - `performance on|off`, global;
  - `performance_system <sistema> on|off`, por sistema da lista;
  - `performance_game <chave> on|off`, por jogo, pela `power::game_key` e nunca pelo nome.

  "Padrão" é a ausência da linha. A imagem traz `performance off`.
- **Precedência:** o jogo vale acima do sistema, que vale acima da linha global. Fora do cenário jogo, nada muda: o launcher e o menu continuam no `schedutil`.
- **O que "ligado" faz no `lume-power`:**
  - o perfil do jogo passa a usar o governor `performance` com o mínimo e o máximo no topo permitido: o topo mainline, ou o ponto de overclock quando o modo overclock vale para aquele jogo;
  - o `lume-powerctl` não sobe nesse jogo;
  - a GPU continua sem piso, no `simple_ondemand`, porque um piso de GPU já travou o R36S;
  - as proteções térmicas do kernel continuam.

  "Desligado" é o perfil de hoje. A linha de log do perfil diz de onde veio a escolha: `performance game|system|global on|off`.
- **Telas:** primeiro o protótipo, que o usuário aprova.
  - **Energia:** a linha "Modo desempenho", depois de "Overclock", com a nota de custo ("mais calor e menos bateria").
  - **Jogo:** a linha "Desempenho" nas Configurações do jogo, com Padrão, Ligado e Desligado, depois de "Overclock".
  - **Sistema:** o lugar da escolha sai do protótipo; por exemplo, uma lista de sistemas dentro da linha da Energia.
- **Cuidado:** ligar fixa o clock mais alto. Isso vai contra a regra "bateria primeiro" e serve só a quem prefere desempenho. O padrão continua desligado, e a tela não recomenda ligar.

### D10. Overclock por sistema, ligado de fábrica no PSP e no N64 (pedido do usuário, 2026-12-19)

O usuário: "Ative o overclock apenas no psp e n64 nos 2 consoles. Já foi validado isso."

- **Formato:** `overclock_system <sistema> on|off`, nas duas camadas, no molde do `performance_system` (D9). A imagem dos dois consoles traz `overclock off`, `overclock_system n64 on` e `overclock_system psp on`.
- **Precedência:** jogo, sistema, global. A linha do sistema no cartão cobre a da imagem. Um cartão que já tem `overclock off` continua com o overclock ligado no PSP e no N64, porque a linha do sistema é mais específica.
- **Tela:** as opções do console ganham a linha Overclock, antes da Desempenho, com os mesmos textos da linha do jogo. É por ela que o usuário desliga um sistema. "Padrão" mostra o valor da imagem para aquele sistema ou, sem linha, o da Energia.
- **O que as medidas dizem:** no GA36, o N64 ganha ~14% e esquenta ~10 °C; o PSP não ganha nos dois consoles nas cenas medidas (limite da GPU no GA36; 28,6 contra 28,3 a 28,9 quadros por segundo no R36S). A decisão de ligar também no PSP é do usuário.

## Riscos e compromissos

- **[Ponto de teste instável trava o R36S ou corrompe o cartão]** → só num kernel de experimento; o estresse vem antes de abrir qualquer jogo, com a `ROMS` quieta; um travamento volta pelo `lume push` ou, sem boot, pelo cartão no leitor do PC.
- **[Tensão acima da fábrica]** O `rockchip,max-volt` da fábrica é 1,35 V → um valor acima dele só com a fonte da comunidade e o aceite do usuário antes do build (D8).
- **[Calor nos pontos de teste]** → as zonas térmicas mainline continuam; a prova registra a temperatura e o tempo em cada degrau, e um ganho que some pelo calor fica registrado como perda.

- **[GPU a 520 MHz trava o R36S]** (um piso de GPU já causou "failed to get ack on domain 'gpu'" nos boots 311 e 312) → o ponto entra só no teto, nunca como piso; teste de 30 min num jogo limitado pela GPU, com o modo ligado, antes do merge; se travar, o ponto sai e o modo fica sem efeito no R36S.
- **[Tensão da GPU compartilhada]** O `vdd_logic` do RK3326 alimenta a GPU e outros blocos → o 1,15 V vem da tabela da fábrica, que roda o mesmo hardware; o kernel ajusta a tensão pela tabela, sem valor fixo.
- **[GA36 a 1344 MHz esquenta]** A fábrica cai para 1104 MHz acima de ~56 °C → as zonas térmicas mainline continuam; o A/B mede a temperatura e registra se o ganho some pelo calor.
- **[Configuração que apaga a imagem]** → a imagem é conferida em toda opção gráfica, antes de qualquer pacote; a memória do projeto registra a regra.
- **[Limite de 30 fps em jogos de 60]** O jogo fica com metade dos quadros → nunca como padrão do sistema sem o usuário aprovar; candidato por jogo.
- **[Bateria]** O modo overclock gasta mais → desligado de fábrica, e o `energy` do fim de cada jogo mostra o custo.

## Plano de migração

Fora do PSP e do N64 (D10), os padrões não mudam para quem não liga o modo. Sem a linha `overclock` no cartão, vale o `off` da imagem. Desligar o modo devolve o teto de hoje no jogo seguinte. Os arquivos por jogo do PPSSPP só são criados se não existirem, e um arquivo do usuário nunca é tocado.

## Perguntas abertas

- ~~A tensão exata do ponto de 1344 MHz do GA36, que sai da leitura do FEX (D3).~~ Resolvida na 1.2: 1,46 V (`LV2` da `dvfs_table`). Ela passa do máximo recomendado de 1,40 V do A33, e o usuário decidiu em 2026-12-15 que o modo funciona igual à imagem original: o ponto entra com 1,46 V e o `reg_dcdc3` sobe para 1,46 V.
- Se o 2.0 do PPSSPP com o SDL3 lê a persona do `lume-input` como o SDL2 (D6). Isso se resolve na prova do pacote de teste.
