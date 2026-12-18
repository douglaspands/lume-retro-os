# Proposta

## Por quê

O usuário viu um pouco mais de desempenho no PSP e no N64 no sistema de fábrica do R36S (ArkOS) e pediu, em 2026-12-15, duas coisas: um modo overclock com os clocks da fábrica, e ver como a fábrica configura os emuladores, para ajustar os nossos. Uma leitura do cartão de fábrica do R36S, só para leitura, já mostrou de onde vem a diferença:
- a tabela da GPU vai até 520 MHz, e a nossa para em 480;
- a configuração do PPSSPP é mais agressiva: limite de 30 fps, leitura da tela pela CPU pulada e arquivos por jogo prontos;
- o N64 usa outro emulador por padrão;
- a fábrica usa o driver fechado da ARM.

Os dados da fábrica do GA36 em `docs/referencia/ga36-emuelec/` mostram a CPU indo até 1344 MHz, e a nossa para em 1200.

Decisões do usuário em 2026-12-15:
- comparar pelas **configurações e versões** da fábrica, testadas no Lume, nunca bootando o sistema de fábrica;
- o overclock vem **desligado de fábrica e sem confirmação**.

Isso reverte a decisão de 2026-12-07, que tirou o overclock (P-130) da `lume-gpu`, e refina a regra de 2026-12-12 contra comparar com a fábrica: as imagens de fábrica podem ser lidas, e só o Lume é medido.

## O que muda

- **Modo overclock.** Uma linha nova "Overclock" em Configurações > Energia, desligada de fábrica e sem confirmação. Ligada, os jogos ganham os clocks da fábrica:
  - no R36S, a GPU até 520 MHz, com os 1,15 V da tabela da fábrica, como ponto novo no patch do device tree do R36S;
  - no GA36, a CPU até 1344 MHz, com a tensão da tabela DVFS de fábrica lida da imagem do GA36.

  O launcher e o menu ficam nos clocks de hoje. Os limites térmicos do kernel continuam valendo. Desligar vale a partir do próximo jogo.
- **Overclock por jogo** (pedido do usuário, 2026-12-15). A linha da Energia é o padrão de todos os jogos, e as Configurações de cada jogo ganham uma linha "Overclock" com Padrão (segue a Energia), Ligado e Desligado. Assim, o usuário pode ligar o modo só nos jogos que precisam, sem deixar tudo com overclock.
- **Pontos de teste de 1416 e 1512 MHz da CPU no R36S** (pedido do usuário, 2026-12-17). Eles ficam acima da tabela de fábrica, que para em 1296 MHz, e por isso só entram num kernel de experimento (`kernel/variants/r36s/`), que nunca é a imagem: o `lume push` comum volta ao kernel normal. A tensão de cada ponto vem de um projeto da comunidade que já o usa no RK3326, com crédito, e só se couber no regulador da CPU. A prova mede a estabilidade, a temperatura e o ganho no PSP e no N64, e diz se algum ponto merece entrar no modo overclock, o que pede uma nova decisão do usuário.
- **Modo desempenho** (pedido do usuário, 2026-12-17): Ligado ou Desligado, em três níveis.
  - **global:** a linha "Modo desempenho" na tela Energia;
  - **por sistema:** vale para todos os jogos de um console da lista, como PSP ou N64;
  - **por jogo:** nas Configurações do jogo, com Padrão, Ligado e Desligado.

  O jogo vale acima do sistema, que vale acima da Energia. Ligado, a CPU roda no governor `performance`, travada no topo permitido: 1296 MHz no R36S, e no GA36 1200 MHz, ou 1344 MHz com o overclock. Desligado é o comportamento de hoje. O padrão é desligado (bateria primeiro), e a tela explica o custo em calor e bateria.
- **As imagens de fábrica como referência, só para leitura.** Do cartão ArkOS do R36S e da imagem EmuELEC do GA36 (`/mnt/backup/PC/R36S/backup/ga36`):
  - as versões e configurações de cada emulador (o ini e os arquivos por jogo do PPSSPP, o emulador e o plugin de vídeo do N64, as opções dos cores do RetroArch, a prioridade dos processos);
  - as tabelas de clock e os governors.

  Tudo anotado em `docs/referencia/`, sem nome de jogo.
- **A/B no Lume das configurações de fábrica promissoras**, sempre conferindo a imagem, e nunca só o fps. Por exemplo: o limite de 30 fps e a leitura da tela pulada do PPSSPP, o pulo de quadros e a resolução dos efeitos; o emulador e o plugin de N64 da fábrica como alternativa; a prioridade do processo do emulador. O que ganhar entra por sistema, ou por jogo pelo arquivo por jogo do PPSSPP, e o que perder fica registrado como recusado.
- **PPSSPP 2.0** (o pacote de teste `aports/ppsspp-standalone-next`, já começado): o mesmo A/B contra o 1.20.4 da imagem, no OpenGL e no Vulkan, com as configurações de fábrica e com valores customizados.

## Capacidades

### Novas capacidades

Nenhuma. O comportamento pertence à `power-profiles` e à `core-tuning`.

### Capacidades modificadas

- `power-profiles`:
  - muda o requisito dos limites do hardware, porque os perfis passam a poder usar pontos de operação das tabelas validadas pela fábrica, e não só os do device tree mainline;
  - um requisito novo traz o modo overclock e a linha dele na tela Energia;
  - um requisito novo traz o overclock por jogo.
- `game-launcher`: as Configurações do jogo ganham a linha Overclock (requisito "Menu do jogo").
- `core-tuning`:
  - o requisito das frequências do GA36 deixa de proibir clocks acima de 1200 MHz: 1344 MHz passa a valer só no modo overclock;
  - um requisito novo torna as configurações de emulador da fábrica candidatas ao portão do A/B, com a imagem conferida e adoção por jogo permitida.

## Impacto

- **Kernel e device trees:**
  - um ponto novo de GPU a 520 MHz no patch do device tree do R36S;
  - um ponto novo de CPU a 1344 MHz no device tree do GA36, com a tensão e a faixa do regulador conferidas;
  - builds do kernel dos dois consoles.
- **`lume-power` e `lume-powerctl`:** uma chave de overclock no `power.conf` e no `power.state` (a mesma gramática do `charge` e do `shutdown`), e perfis de jogo cujas faixas só alcançam os pontos novos com a chave ligada.
- **`lume-core`:** `powerconf` e `powerstate` (um ajuste novo). **`lume-ui`:** a linha nova na tela Energia e a linha Overclock nas Configurações do jogo, com os textos em en, pt e es; a atualização do protótipo com o teste de régua.
- **Configuração dos emuladores:**
  - `aports/lume-games` (o ini de fábrica e os arquivos por jogo do PPSSPP, o runner);
  - `aports/lume-retroarch-cfg` (opções dos cores);
  - talvez o runner do N64, se o emulador da fábrica ganhar.
- **Pacote de teste:** `aports/ppsspp-standalone-next` (PPSSPP 2.0, com o SDL3 junto, fora da imagem).
- **Documentação:** `docs/referencia/` (a referência da fábrica do R36S e os acréscimos do GA36), `docs/tuning/<console>.md` e `docs/PENDENCIAS.md` (a P-130 passa para esta change).
- **Aparelhos:** provas nos dois consoles, com testes longos de estabilidade nos pontos de clock novos. O usuário confere a imagem de toda configuração gráfica.
