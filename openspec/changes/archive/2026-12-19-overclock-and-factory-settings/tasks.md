# Tasks

## Grafo de execução

**Recursos exclusivos:** CPU (um build pesado por vez, com a proteção de calor), ARCH:armv7,
ARCH:aarch64, GA36, R36S, USUARIO, MERGE. Outras changes ativas no mesmo branch
(`feature/launcher-adjustments`), que dividem esses recursos: `launcher-adjustments`,
`lume-gpu`, `battery-tracking` (a tela Energia, 6.5, é a casa da linha nova),
`psp-n64-portmaster` e `r36s-usb-proof` (a `lume-shaders` foi removida em 2026-12-16). Nenhum nó TREE.

| Nó | Depende de | Recursos | Executor | Modelo | Onda |
|---|---|---|---|---|---|
| 1.1 | — | — | PR | — | 1 |
| 1.2 | — | — | PR | — | 1 |
| 2.1 | — | — | AG | sonnet | 1 |
| 2.2 | — | — | AG | opus | 1 |
| 2.5 | — | USUARIO | AG | sonnet | 1 |
| 4.1 | — | CPU, ARCH:aarch64 | PR | — | 1 |
| 2.3 | 1.2 | — | AG | opus | 2 |
| 2.4 | 2.1 | — | AG | opus | 2 |
| 2.6 | 2.1, 2.5 | — | AG | sonnet | 2 |
| 3.4 | 1.1 | — | AG | opus | 2 |
| 2.10 | 2.4 | — | AG | opus | 2 |
| 2.7 | 2.2, 2.3, 2.4, 2.6, 2.10 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 3 |
| 3.1 | 1.1 | R36S, USUARIO | PR | — | 3 |
| 4.2 | 4.1 | R36S, USUARIO | PR | — | 3 |
| 3.3 | 3.1 | — | AG | sonnet | 4 |
| 2.8 | 2.7, 6.5 | R36S, USUARIO | PR | — | 4 |
| 3.5 | 1.1, 1.2 | R36S, GA36 | PR | — | 4 |
| 3.6 | 1.1 | R36S | PR | — | 4 |
| 2.9 | 2.7, 6.5 | GA36, USUARIO | PR | — | 5 |
| 3.2 | 1.2 | GA36, USUARIO | PR | — | 5 |
| 4.3 | 4.1 | CPU, ARCH:armv7 | PR | — | 3 |
| 4.4 | 4.3 | GA36, USUARIO | PR | — | 5 |
| 6.1 | — | USUARIO | AG | sonnet | 3 |
| 6.2 | — | — | AG | sonnet | 3 |
| 6.3 | 6.2 | — | AG | opus | 3 |
| 6.4 | 6.1, 6.2 | — | AG | sonnet | 3 |
| 6.5 | 6.3, 6.4 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 4 |
| 7.1 | 1.1 | — | AG | opus | 6 |
| 7.2 | 7.1 | — | AG | opus | 7 |
| 7.3 | 7.2 | CPU, ARCH:aarch64 | PR | — | 8 |
| 7.4 | 7.3 | R36S, USUARIO | PR | — | 9 |
| 8.1 | — | USUARIO | AG+PR | opus (a aprovar) | 10 |
| 8.2 | — | — | AG | opus (a aprovar) | 10 |
| 8.3 | 8.2 | — | AG | opus (a aprovar) | 11 |
| 8.4 | 8.1, 8.2 | — | AG | opus (a aprovar) | 11 |
| 8.5 | 8.3, 8.4 | CPU, ARCH:armv7, ARCH:aarch64 | PR | — | 12 |
| 8.6 | 8.5 | GA36, R36S, USUARIO | PR | — | 13 |
| 5.1 | 2.8, 2.9, 3.1 a 3.6, 4.2, 4.4, 7.4, 8.6 | — | PR | — | 14 |

Modelos aprovados pelo usuário em 2026-12-15 (as ondas 1 e 2 em paralelo, a pedido dele).
O grupo 7 entrou em 2026-12-17, a pedido do usuário, com o opus proposto para 7.1 (tensões da comunidade, caminho incerto) e 7.2 (device tree do kernel de experimento); a aprovação dos modelos vem antes da onda 6.
- opus: 2.2 (device tree do R36S), 2.3 (device tree do GA36, tensão da fábrica), 2.4 (`lume-power`: o teto de clock desde o boot), 3.4 (runner de teste do N64 standalone), 6.3 (`lume-power`: a escolha por jogo);
- sonnet: 2.1 (formato `overclock` no Rust e no validador), 2.5 (protótipo), 2.6 (linha na tela Energia), 3.3 (ajuste por jogo do PPSSPP), 6.1 (protótipo da linha do jogo), 6.2 (formato `overclock_game`), 6.4 (linha nas Configurações do jogo). Os nós 6.x foram aprovados em 2026-12-15, junto com o grupo 6.

```
análise     1.1 (R36S, ArkOS) ──┬── 3.1 (PSP no R36S) ── 3.3 (por jogo) ──┐
                                ├── 3.4 (N64 standalone, código) ── 3.5 ──┤
                                └── 3.6 (prioridade) ─────────────────────┤
            1.2 (GA36, EmuELEC) ─┬── 2.3 (1344 MHz) ──┐                  │
                                 └── 3.2 (PSP no GA36) ┼──────────────────┤
overclock   2.1 (formato) ──┬── 2.4 (lume-power) ─────┤                  │
                            └── 2.6 (tela) ───────────┼── 2.7 (builds) ── 2.8 (R36S), 2.9 (GA36) ── 5.1
            2.5 (protótipo, usuário) ─────────────────┘                  │
            2.2 (520 MHz) ────────────────────────────┘                  │
ppsspp 2.0  4.1 (pacote) ── 4.2 (A/B no R36S) ───────────────────────────┘
por jogo    6.1 (protótipo, usuário) ──┐
            6.2 (formato) ──┬── 6.3 ───┼── 6.5 (builds) ── 2.8, 2.9
                            └── 6.4 ───┘
teste CPU   7.1 (tensões) ── 7.2 (variante) ── 7.3 (build) ── 7.4 (R36S, usuário) ── 5.1
caminho crítico: 6.1 → 6.4 → 6.5 → 2.8 → 5.1; e 7.1 → 7.4 → 5.1
```

**Ondas:**
- 1: 1.1, 1.2, 2.1, 2.2, 2.5 e o pacote 4.1;
- 2: 2.3, 2.4, 2.6 e 3.4;
- 3: o build 2.7, mais as provas 3.1 e 4.2 no R36S; o overclock por jogo (6.1 a 6.4);
- 4: os builds 6.5, 3.3, a prova 2.8 e as provas 3.5 e 3.6;
- 5: o GA36, com 2.9 e 3.2;
- 6: 7.1;
- 7: 7.2;
- 8: o build da variante, 7.3;
- 9: a prova 7.4 no R36S;
- 10: 5.1.

**Janelas de aparelho:**
- **J1, R36S no cabo, com o usuário olhando a tela:** 3.1 (opções do PSP), 4.2 (PPSSPP 2.0), 2.8 (overclock da GPU), 3.5 e 3.6 do R36S.
- **J2, GA36 no cabo, com o usuário:** 3.2 (PSP no GA36), 2.9 (overclock da CPU) e 3.5 do GA36.
- **J3, R36S no cabo, com o usuário perto:** 7.4 (os pontos de teste da CPU). Ela pode juntar-se à J1.

## 1. As imagens de fábrica (só leitura)

- [x] 1.1 Referência da fábrica do R36S em `docs/referencia/r36s-arkos/README.md`, a partir do cartão de fábrica montado só para leitura (`udisksctl mount -o ro`). Conteúdo:
  - versão e caminho de cada emulador (PPSSPP 1.17.1 em OpenGL, o runner do N64 e o plugin padrão, os cores do RetroArch);
  - o ini geral do PPSSPP e o que os 19 arquivos por jogo mudam, por chave e sem nome de jogo;
  - o `perfmax`/`perfnorm` e o `nice -n -19`;
  - as tabelas de clock do device tree (CPU até 1296, GPU até 520 a 1,15 V, DMC desligado).

  Verificação: o documento existe, cita cada fato com o arquivo de origem e o teste de privacidade dos documentos passa (nenhum nome de jogo nem caminho de ROM).
  - 2026-12-15: `docs/referencia/r36s-arkos/README.md`, lido do backup do cartão (`sd_r36s_20261102.img.zst`, sha256 conferido), porque o cartão físico dá `Medium Error` no leitor. Correções ao que a proposta supunha: o ini que vale é o `ppsspp.ini.sdl`, com `SkipGPUReadbackMode = 0` (não 1), `CPUSpeed = 333`, `BloomHack = 3` e `VSyncInterval = True`; são 15 arquivos por jogo (não 19); o N64 padrão é o `parallel_n64` do RetroArch 32 bits com o plugin **Rice** (precisão baixa, 320x240), não o mupen64plus standalone. Não existe um teste de privacidade geral dos documentos: a busca por nomes de jogo, códigos e caminhos de ROM no documento não achou nada.
- [x] 1.2 Acréscimos à `docs/referencia/ga36-emuelec/` a partir da imagem completa `/mnt/backup/PC/R36S/backup/ga36/r36s_ga36_completo.img`, montada por loop só para leitura:
  - a `dvfs_table` da CPU no FEX/`script.bin` (a tensão do ponto de 1344 MHz);
  - a versão e as configurações dos emuladores do EmuELEC (o PPSSPP, se houver, e as opções dos cores);
  - a prioridade dos processos.

  Verificação: a tensão de 1344 MHz anotada com a origem; o sha256 da imagem confere com o `.sha256` antes e depois da leitura.
  - 2026-12-15: `docs/referencia/ga36-emuelec/fabrica-cpu-e-emuladores.md`. O FEX dá **1344 MHz a 1,46 V** (`LV2`), mais que o limite de 1,32 V do nosso `reg_dcdc3` e que o máximo recomendado de 1,40 V do A33 (a decisão é da 2.3). PSP no PPSSPP standalone em OpenGL com `ForceMaxEmulatedFPS = 60`; N64 no `mupen64plus_32b` do RetroArch; sem `nice`. A imagem é o EmuELEC com as mudanças do projeto anterior do usuário (`# R36:` nos scripts). O sha256 conferiu antes e depois.

## 2. Modo overclock

- [x] 2.1 Formato `overclock on|off`:
  - no validador do `power-profiles.sh`;
  - no `power.state` (a linha `overclock on|off` e os pontos que o modo libera no console);
  - no `lume-core` (`Setting::Overclock`, `PowerState.overclock`);
  - em `docs/LOGS.md`.

  Verificação: testes do validador (valor inválido recusado), do `powerconf` (gravação que mantém o resto do arquivo) e do `powerstate` (leitura com e sem a linha).
  - 2026-12-15 (commit 945a348, merge na branch): `power.state` com `overclock <origem> on|off` (origem `image`, `card` ou `default`) e `overclock_points gpu=520000000` (R36S) ou `cpu=1344000` (GA36, em kHz como `min`/`max`); a recusa registra `refused <origem> overclock - overclock needs on|off`. 101 testes de energia e 184 do `lume-core` passam. Os pontos ficam fixos por console no `pw_load`, e a 2.4 pode trocá-los pelas chaves `gpu_max_oc`/`max_oc`.
- [x] 2.2 R36S: o `opp-520000000` com os 1,15 V da tabela de fábrica (`opp-microvolt-L0`), no device tree da placa (`board/r36s/dts/rk3326-r36s-v5.dts`, compilado fora da árvore do kernel, como o ponto de 408 MHz do GA36 na lume-gpu 5.7; a série `kernel/patches` não muda). Verificação: o teste novo do device tree (o ponto existe, a tensão é a da fábrica e nada acima de 520 MHz) e a série de patches do kernel intocada.
  - 2026-12-15 (commit cf19f71, merge na branch): `&gpu_opp_table` ganha `opp-520000000` a 1150000 µV; o `vdd_logic` (RK817 DCDC_REG1) vai de 0,95 a 1,35 V, então o regulador não muda; `test_gpu_opp_520_at_the_factory_voltage`; o dtc compila sem aviso. Até a 2.4 entrar, o governor do devfreq pode usar 520 MHz: não instalar esse DTB sem a 2.4.
- [x] 2.3 GA36: o `opp-1344000000` com a tensão da 1.2, no `sun8i-a33-ga36-mb-v1.2.dtsi`, só se a tensão couber no `reg_dcdc3` e na faixa do AXP223; senão, a tarefa registra que o modo no GA36 não sobe a CPU. Verificação: `test_ga36_dts.py` com o ponto novo e a tensão da fábrica, e nada acima de 1344 MHz.
  - **Decisão do usuário (2026-12-15):** o modo funciona igual à imagem original do GA36: 1344 MHz a **1,46 V** (o `LV2` do FEX), mesmo acima do máximo recomendado de 1,40 V da datasheet do A33. O `reg_dcdc3` sobe o `regulator-max-microvolt` para 1460000 (a AXP223 vai até 1,86 V); os pontos até 1200 MHz ficam com as tensões de hoje, e o teto sem o modo continua em 1200 MHz (2.4). O controle de temperatura continua o atual (trips mainline de 75 e 90 °C), sem a queda da fábrica para 1104 MHz acima de ~56 °C (decisão do usuário, 2026-12-15).
  - 2026-12-15 (commit 15265e1, merge na branch): `opp-1344000000` a 1460000 µV e `reg_dcdc3` até 1460000 (passo exato da AXP223: 600–1860 mV em 20 mV, seletor 43, `axp20x-regulator.c`); `test_cpu_1344_mhz_is_the_factory_point_at_1v46`; dtc sem aviso, tabela até 1344 MHz.
- [x] 2.4 `lume-power`:
  - sem o modo, o teto (`max_freq` do devfreq da GPU, `scaling_max_freq` da CPU) fica no maior ponto mainline em todo cenário, aplicado no começo do serviço;
  - com o modo ligado, os perfis de jogo usam as faixas `gpu_max_oc` e `max_oc`;
  - o launcher e o menu ficam iguais;
  - uma linha no log quando um perfil é cortado.

  Verificação: testes de shell do `lume-power` com um `/sys` falso (teto no boot, modo ligado e desligado, troca pelo `reload`, perfil cortado) e a suíte inteira de energia passando.
- [x] 2.5 Protótipo: a linha "Overclock" no painel Energia (`docs/lume-launcher/prototipo/`), com textos en, pt e es e a nota ("Mais desempenho nos jogos, mais calor e menos bateria"). Verificação: a régua a 640x480 nos 4 temas e nos 3 idiomas sem corte, e a aprovação do usuário no navegador, anotada no `design-das-telas.md` com a data.
- [x] 2.6 `lume-ui`: a linha "Overclock" na tela Energia, como no protótipo aprovado, gravando pelo `PowerConf::set` e mandando `reload`. Verificação: testes do `lume-ui` nas duas execuções (sem a fonte e com a Roboto), com a linha nova sem corte nos 3 idiomas.
- [x] 2.7 Builds dos dois consoles (kernel com os pontos novos, `lume-power`, `lume-core`, `lume-launcher`, `lume-launcher-data`) e o push, sob a proteção de calor. Verificação: builds sem erro, os slots no teto, o boot dos dois consoles e o `power.state` com `overclock off`.
  - 2026-12-15: kernel `20261215-123213` (dt-validate sem erro) e pacotes `20261215-124251` (`lume-power` r28, `lume-core` r40, `lume-launcher` r36/r35, `lume-launcher-data` r11) para os dois consoles; push pelo GA36 (grava o BOOT dos dois). GA36, boot 392: frontend em 24 s, `overclock default off`, `overclock_points cpu=1344000`, `cpuinfo_max_freq` 1344000 e `scaling_max_freq` 1200000, nenhuma recusa de perfil no `events.log`. Falta o boot do R36S (troca do cartão).
  - 2026-12-17, R36S com o cartão novo (build `20261217-155236`, boot 3): frontend em 17,9 s, `overclock default off`, `overclock_points gpu=520000000`, `max_freq` da GPU em 480000000 com o 520 MHz na tabela, nenhuma recusa no `events.log`.
- [x] 2.8 (**fechada pelo usuário em 2026-12-19:** "Ative o overclock apenas no psp e n64 nós 2 consoles. Já foi validado isso". Sem medida registrada no R36S: o N64 com e sem o modo e os 30 min com a GPU em 520 MHz) R36S com o usuário:
  - 2026-12-17, parte automática do PSP (`ppsspp_bench`, Vulkan, a partir do save state, controle de energia automático, capturas lidas e apagadas): jogo 1 a 30,0 quadros/s nos dois modos (o limite dele); jogo 2 na mesma cena (início de partida) a **28,6** com o modo desligado (GPU 480 MHz) contra **28,9 e 28,3** com ele ligado (GPU 520 MHz). **O overclock da GPU não muda o PSP no R36S** nessa cena. Uma primeira medida do jogo 2 deu 18,2 com o modo desligado, mas numa cena de jogo corrido, mais pesada: não é comparável. Falta: N64, os 30 min de estabilidade, o overclock por jogo e a imagem com o usuário.
  - com o modo ligado, um jogo limitado pela GPU por 30 min sem travar, com a GPU em 520 MHz no tempo por degrau do `events.log`;
  - o A/B do modo ligado contra o desligado nos jogos de PSP e de N64 (fps, temperatura, energia);
  - a imagem conferida;
  - com o modo desligado, a GPU nunca acima de 480 MHz;
  - o overclock por jogo (6.5): com a Energia desligada, um jogo com Overclock Ligado chega a 520 MHz e outro jogo no Padrão não passa de 480 MHz; com a Energia ligada, um jogo com Overclock Desligado não passa de 480 MHz.

  Verificação: os números anotados aqui e no `docs/tuning/r36s.md`, sem nome de jogo.
- [x] 2.10 Tempo por degrau no fim do jogo (achado da 2.4, criada a pedido do usuário em 2026-12-15, opus): o `lume-power` guarda no começo de cada jogo o `trans_stat` do devfreq da GPU e o `time_in_state` do cpufreq, e no fim do jogo grava no `events.log` uma linha com o tempo em cada degrau (a GPU em 520 MHz no R36S e a CPU em 1344 MHz no GA36 incluídas), barata no busybox; mais as chaves `max_oc` e `gpu_max_oc` no `validate()` do `lume-core::powerconf`. Verificação: testes de shell com um `/sys` falso (linha do fim do jogo com os tempos, sem a linha quando o arquivo não existe), o teste do `powerconf` com as chaves novas e o formato no `docs/LOGS.md`.
- [x] 2.9 (**fechada pelo usuário em 2026-12-19**, com a mesma frase da 2.8; a parte medida está abaixo) GA36 com o usuário: o mesmo da 2.8 com a CPU em 1344 MHz (ou o registro de que o ponto não entrou, pela 2.3), o overclock por jogo incluído, mais a temperatura em que o kernel baixa o clock. O N64 entra no A/B: na 3.5 ele ficou limitado pela CPU, o tempo todo em 1200 MHz.
  - 2026-12-16 (parte automática, build `20261216-001828`, boot 394, no carregador; tabela em `docs/tuning/ga36.md`, seção "Overclock da CPU a 1344 MHz"):
    - **N64** (3 jogos, 3 medidas em cada modo): +~14% de velocidade nos limitados pela CPU (#1 de 54,8% para 62,8%, #3 de 46,1% para 52,5%); o #4 não ganha (o controlador não o mantém em 1344 MHz); ~10 °C a mais.
    - **PSP** (jogo 1, 1.20.4, OpenGL, save state do usuário): 14,7% e 14,5% com o modo, igual ao sem ele (14,2 a 14,6%); a GPU fica em 408 MHz e a CPU só 30 a 40% do tempo em 1344 MHz: limitado pela GPU, o overclock da CPU não ajuda o PSP no GA36.
    - **Estabilidade, 30 min** (N64 #1, o mais pesado para a CPU, `cache/tmp/oc29/stability-30min.toml`): sem travar, `exit=0 end=quit-combo secs=1802`; a CPU 1612 s em 1344 MHz e 189 s em 1200 MHz; a temperatura chegou ao limite passivo de 75 °C aos ~7 min (`temperature FAIL cpu-thermal 75 °C, above passive trip`) e oscilou entre 71 e 75 °C, com o kernel baixando para 1200 MHz por instantes (controlador `thermal=138`); 1057 mW de média; `back to 68 °C` ao fechar.
    - **A temperatura em que o kernel baixa o clock: 75 °C** (o trip passivo mainline), e com o modo ligado o N64 pesado chega lá em ~7 min.
    - Overclock por jogo de ponta a ponta na 6.5. O cartão voltou a `overclock off`.
    - Falta: a imagem conferida pelo usuário com o modo ligado e a decisão. Verificação: os números no `docs/tuning/ga36.md`.

## 3. Configurações de fábrica no Lume (A/B, sempre com a imagem conferida)

- [x] 3.1 (**dispensada pelo usuário em 2026-12-19, não medida:** "o que faria sentido nesse teste nesse momento?", e depois "SIM" para dispensar a 3.1, a 3.3, a 3.5, a 3.6 e a 8.6. Os dois jogos de PSP do cartão já rodam perto do limite deles no R36S, e no GA36 a mesma comparação manteve o padrão do Lume, 3.2) PSP no R36S, pelo `ppsspp_bench`, a partir dos save states do usuário, com o usuário olhando a tela em cada medida. Candidatos:
  - `ForceMaxEmulatedFPS = 30`;
  - `SkipGPUReadbackMode = 1`;
  - `FrameSkip = 1` automático;
  - OpenGL contra Vulkan com essas opções;
  - a combinação inteira da fábrica.

  Verificação: tabela por opção (fps, CPU, GPU, imagem aceita ou recusada) no `docs/tuning/r36s.md`, sem nome de jogo, e a decisão de cada uma (por sistema, por jogo ou recusada).
- [x] 3.2 O mesmo da 3.1 no GA36, em OpenGL. Verificação: a tabela no `docs/tuning/ga36.md`.
  - 2026-12-15 (parcial, automático: `ppsspp_bench --shots` com o contador `Speed` do PPSSPP lido nas capturas, que foram apagadas): jogo 1 a partir do save state do usuário: base 15,9% de velocidade (13,1 quadros/s), `SkipGPUReadbackMode=1` 16,8%, `ForceMaxEmulatedFPS=30` 16,9%, pulo de quadros da fábrica 31,8% (10,1 quadros/s, imagem certa), combinação da fábrica 33,3% (o `TextureFiltering=2` deixa blocos no céu). GPU sempre a 408 MHz: o jogo é limitado pela GPU. O save state do jogo 3 não carrega (o jogo fica na escolha de idioma, mesmo com o Fn+L1 aos 35 s): investigar. O jogo 2 (trocado pelo usuário) ainda não tem save state. As medidas do usuário de antes não contam (ele não olhou a tela).
  - 2026-12-16, o save state do jogo 3 investigado (`cache/tmp/oc32/psp3-state.toml`): ele carrega certo, mas o que está nele é a tela de escolha de idioma. Os slots 1 e 2 do jogo (`<código>_0` e `_1`, de 2026-12-14 09:35) e os `.undo` de 2026-12-03 foram gravados pelo roteiro automático `tests/device/scripts/psp-save-state.toml` (psp-n64-portmaster 2.16), que salva 25 s depois de abrir; as miniaturas conferidas (e apagadas) mostram essa tela. **Não há save state do usuário dentro do jogo 3 no cartão**: o usuário precisa gravar um para a medida. **Achado:** o roteiro grava nos slots 1 e 2 de verdade, por cima dos estados do usuário; ele precisa usar slots que o usuário não usa, ou guardar e devolver os arquivos.
  - **2026-12-17, A/B automático (pedido do usuário: "faça análise automatizada e decida"):** os jogos de PSP do cartão hoje (o pesado da 3.2 saiu do cartão em 2026-12-16), a partir do save state, clock fixo 1200/408 MHz, 40 s + 30 s, capturas lidas e apagadas. **A** (o padrão do Lume, `FrameSkip=2`, `AutoFrameSkip=True`, tipo por quadros): jogo 1 30,0 quadros/s (emulação 70,7%, vídeo 27,2%), jogo 2 29,9 (74,3% / 67,5%). **B** (a fábrica do GA36, `FrameSkip=1`, `FrameSkipType=1`, `AutoFrameSkip=True`): 29,8 (70,2% / 27,5%) e 29,9 (74,5% / 67,4%). **Iguais:** os dois jogos já ficam no limite deles (30), então o pulo de quadros nem entra. No jogo pesado de 2026-12-15 o B dobrava a velocidade do jogo (15,9% para 31,8%), mas desenhava menos quadros (10,1 contra 13,1) e continuava longe de jogável. **Decisão: fica o padrão do Lume (A)**; o pulo da fábrica não entra no padrão nem por jogo. Configurações e energia devolvidas (`ppsspp.ini` com o md5 de antes, `current menu`).
- [x] 3.3 (**dispensada pelo usuário em 2026-12-19, não feita:** sem entrada aceita na 3.1 e na 3.2, não há o que pôr no arquivo; o requisito saiu da spec) Ajuste por jogo do PPSSPP:
  - `per-game.conf` de fábrica, com só as entradas aceitas na 3.1 e na 3.2, por código de jogo;
  - o `ppsspp-run` cria o arquivo por jogo só quando ele não existe, a partir do ini do usuário, e corrige o backend também nesses arquivos.

  Verificação: testes do `ppsspp-run` (criado uma vez, arquivo do usuário intocado, backend do console nos arquivos por jogo) e cada entrada com a referência da medida que a aprovou.
- [x] 3.4 ~~N64 standalone de teste~~ **Retirada pelo usuário em 2026-12-15:** a 1.1 mostrou que o N64 padrão da fábrica do R36S é o `parallel_n64` com o plugin Rice, e não o mupen64plus standalone; no lugar do runner, a 3.5 compara os `gfxplugin` do `parallel_n64` do Lume em cada console (`tests/device/tuning/n64-renderers-ga36.toml`; o R36S já foi medido em 2026-12-03, `n64-renderers.toml`). Texto original: o mupen64plus (o standalone do Alpine ou um aport, fora da imagem) com o plugin Rice, como runner de teste, aberto pelo `lume-run` com o controle e a saída do Lume. Verificação: testes do runner e do catálogo; nada entra no `rootfs/packages.txt`.
- [x] 3.5 (**fechada em 2026-12-19:** medida e decidida em 2026-12-15 e 16; a conferência da imagem foi dispensada pelo usuário) A/B do N64 nos dois consoles: o `parallel_n64` do Lume contra o mupen64plus com o Rice da 3.4, nos jogos de N64, com a imagem conferida, mais as opções dos cores do RetroArch que a 1.1 e a 1.2 apontarem. Verificação: as tabelas no `docs/tuning/<console>.md` e a decisão (padrão, alternativa por jogo ou recusado).
  - 2026-12-15, GA36 (commit 5db962d, `n64-renderers-ga36`, a partir do boot do jogo, como no R36S): o Glide64 continua o padrão. O Rice e o glN64 foram recusados nos três jogos (jogo 1: 54% contra 42% e 16% de velocidade; jogo 3: 47% contra 47% e 46%; jogo 4: 71–76% contra 68% e 58%). A CPU ficou em 1200 MHz o tempo todo, então o N64 no GA36 é limitado pela CPU. Falta a imagem conferida pelo usuário nos dois consoles.
  - **Decisão do usuário (2026-12-16): no GA36 fica o mais rápido, o `parallel_n64` com Glide64 como padrão** (também ganhou do mupen64plus standalone e de todas as opções GLES 2, `psp-n64-portmaster` 6.2 e 7.2), **e o `mupen64plus_next` continua como alternativa para escolher** ("gosto de ter os 2 ... deixe duplicado para escolher"): o N64 é exceção à regra de um emulador por sistema, como o arcade. Nada muda na imagem.
- [x] 3.6 (**dispensada pelo usuário em 2026-12-19, não medida**) A prioridade do processo do emulador (`nice -n -19` da fábrica) contra o `lume-powerctl` de hoje (afinidade e `uclamp`, lume-gpu 5.4), num jogo de PSP e num de N64 no R36S. Verificação: o A/B no `docs/tuning/r36s.md` e a decisão.

## 4. PPSSPP 2.0

- [x] 4.1 O pacote de teste `aports/ppsspp-standalone-next` (2.0, SDL3 e SDL3_ttf junto, os patches 0001 e 0002 portados) construído para o aarch64. Verificação: `lume pkg r36s ppsspp-standalone-next` sem erro, `test_aports.py` passando e o pacote fora de qualquer imagem.
  - 2026-12-15: `ppsspp-standalone-next-2.0-r0.apk` (46,6 MB) construído em 26 min 43 s; `test_aports.py` com 165 testes passando; nenhuma lista de imagem cita o pacote.
- [x] 4.2 (**Não se aplica, decisão do usuário em 2026-12-18:** "vamos manter o 1.20 que tem mais performance". O PPSSPP fica no 1.20.4 nos dois consoles, como já decidido na `sdl3-runtime` em 2026-12-17; no GA36 o 2.0 foi ~11% mais lento e deixou 40 a 60 MB a menos livres (4.4). O A/B do R36S não roda, e o `ppsspp-standalone-next` continua só como pacote de teste.) A/B no R36S do 1.20.4 contra o 2.0, pelo `ppsspp_bench --builds`, com o 2.0 em `/run/ppsspp-builds/next/` com os assets e o SDL3 dele:
  - OpenGL e Vulkan;
  - as configurações de fábrica e as da 3.1;
  - a imagem, os controles (a persona do `lume-input` no SDL3) e o save state do Lume conferidos com o usuário.

  Verificação: a tabela no `docs/tuning/r36s.md` e a decisão de adotar ou não o 2.0. Se adotar, isso vira uma tarefa de troca do aport da imagem.
- [x] 4.3 O mesmo pacote de teste construído para o armv7 (GA36), criado a pedido do usuário em 2026-12-15: `arch` com `armv7`, as flags do 1.20.4 para o A33 (`-marm -mcpu=cortex-a7 -mfpu=neon-vfpv4 -mfloat-abi=hard`) e o Vulkan desligado no armv7. Verificação: `lume pkg ga36 ppsspp-standalone-next` sem erro, `test_aports.py` passando e o pacote fora de qualquer imagem.
  - 2026-12-15: `ppsspp-standalone-next-2.0-r0.apk` armv7 (47,1 MB) em 48 min; `test_aports.py` com 165 testes passando; o pacote continua com `_lume_test_only=1`.
- [x] 4.4 A/B no GA36 do 1.20.4 contra o 2.0, pelo `ppsspp_bench --builds`, só em OpenGL, com as configurações de fábrica e as da 3.2, e a imagem, os controles e o save state conferidos com o usuário. Verificação: a tabela no `docs/tuning/ga36.md` e a decisão para o GA36.
  - 2026-12-16 (parte automática, jogo 1 a partir do save state do usuário, configuração do Lume, A, B, A, B; capturas lidas e apagadas):
    - O 2.0 não abria: pedia a `libfontconfig.so.1`, que a imagem do GA36 não tem. Corrigido no aport (commit 999a77c, a biblioteca vai junto com o SDL3); no teste, a do Alpine 3.24 foi posta em `/run/ppsspp-builds/next/lib`.
    - Primeira medida inválida: o controlador de energia não vê os quadros do 2.0 (`pacing=0 sync=0`, as trocas de quadro do SDL3 não passam pelo contador do DRM) e deixou a CPU em 1104 MHz só no 2.0.
    - **Com o clock fixo** (perfil temporário `bench1200`, CPU 1200 MHz e GPU 408 MHz nas duas versões, `lume-power set`): o 1.20.4 a **14,5% e 14,5%** de velocidade (8,9 quadros/s), o 2.0 a **13,0% e 12,9%**: o **2.0 é ~11% mais lento no GA36**. A imagem certa nas duas.
    - O 2.0 deixa 40 a 60 MB a menos de memória livre (mínimo de 80 a 100 MB contra ~140 MB).
    - **Recomendação: não adotar o 2.0 no GA36.** Falta a conferência do usuário (controles e save state) e a decisão; as configurações de fábrica da 3.2 ainda não foram medidas no 2.0.
    - **Decisão do usuário (2026-12-16, "adote os emuladores que forem mais performáticos para esse console"): o GA36 fica no PPSSPP 1.20.4.** O 2.0 (~11% mais lento) e o 1.17.1 (igual dentro do jogo, X e Y invertidos; `psp-n64-portmaster` 5.3) ficam fora.
    - **Fechada (2026-12-17, o usuário: "pode fechar a 4.4"):** a conferência de controles e save state no 2.0 e as configurações de fábrica da 3.2 no 2.0 não serão feitas, porque o 2.0 ficou fora do GA36. A tabela está no `docs/tuning/ga36.md`.

## 6. Overclock por jogo (pedido do usuário, 2026-12-15, design D7)

- [x] 6.1 Protótipo: a linha "Overclock" nas Configurações do jogo (`docs/lume-launcher/prototipo/`), depois de Emulador, Aspecto e Shader, com Padrão, Ligado e Desligado em en, pt e es, num jogo de core do RetroArch e num standalone. Verificação: a régua a 640x480 nos 4 temas e nos 3 idiomas sem corte, e a aprovação do usuário no navegador, anotada no `design-das-telas.md` com a data.
  - 2026-12-15 (commit 8bbcaae, merge na branch): a régua passou em 96 telas (4 temas, 3 idiomas, 8 estados `jogo-oc*`); o Padrão mostra o valor efetivo ("Padrão (Desligado)"). A folha do jogo do protótipo é plana, e a do launcher tem o submenu Configurações: na 6.4 a linha entra no submenu, depois do Shader. Aprovado pelo usuário em 2026-12-15, anotado no `design-das-telas.md`.
- [x] 6.2 Formato `overclock_game <chave> on|off`:
  - no validador do `power-profiles.sh` (chave de 16 dígitos hex, valor `on|off`);
  - no `lume-core` (`Setting::GameOverclock`, gravar e apagar a linha; a leitura da escolha de um jogo);
  - em `docs/LOGS.md`.

  Verificação: testes do validador (chave e valor inválidos recusados) e do `powerconf` (gravar, trocar e apagar a linha de um jogo, mantendo o resto do arquivo).
  - 2026-12-15 (commit 6e85409, merge 78d60de): o registro para o serviço é `overclock_game <origem> <chave> on|off` (o cartão vence por chave; dentro de um arquivo vale a primeira linha válida, como no `game`); a recusa é `refused <origem> overclock_game <chave|-> <motivo>`. `Setting::GameOverclock { key, on: Option<bool> }` (`None` apaga as linhas do jogo) e `PowerConf::game_overclock`. 187 testes do `lume-core` e 114 dos testes de energia passam.
- [x] 6.3 `lume-power`: no cenário jogo, a linha `overclock_game` da `PW_GAMEKEY` vale acima da global; a linha de log do perfil diz `overclock game on|off` ou `overclock global on|off`. Verificação: testes de shell com um `/sys` falso (jogo ligado com a global desligada, jogo desligado com a global ligada, jogo sem linha, outro jogo depois, troca pelo `reload`) e a suíte inteira de energia passando.
  - 2026-12-15 (commit badd4ec, merge na branch): o evento do perfil no jogo ganha o sufixo `(overclock game on|off)` ou `(overclock global on|off)`; a `PW_GAMEKEY` já era limpa no fim do jogo. 119 testes do serviço e do validador e 369 dos outros arquivos de energia passam (4 pulados). Falta o busybox do console (6.5).
- [x] 6.4 `lume-ui`: a linha Overclock nas Configurações do jogo, como no protótipo aprovado, com qualquer emulador e só quando o `power.state` publica `overclock_points`; grava pelo `PowerConf::set` e manda `reload`. Verificação: testes do `lume-ui` nas duas execuções (sem a fonte e com a Roboto), com a linha sem corte nos 3 idiomas, escondida sem `overclock_points`.
  - 2026-12-16 (commit 54f8f1a, merge na branch): `Row::Overclock` depois do Shader, com a chave `game_key_of` (a mesma do `lume-run`), gravada pelo `energy_set`; o estado de energia é relido ao abrir as Configurações. Sem textos novos (as chaves `oclock`, `default`, `on` e `off` já batiam com a tabela aprovada). 227 testes do `lume-ui` passam nas duas execuções, e 187 do `lume-core`. Achado fora da tarefa: com a Roboto, a linha Emulador corta um id longo de core ("Padrão (snes9x2005_plus_lume)").
- [x] 6.5 (R36S conferido em 2026-12-19, boot 38: um jogo com a linha própria abre com `(overclock game on)`, acima da do sistema) Builds dos dois consoles (`lume-power`, `lume-core`, `lume-launcher`, `lume-launcher-data`) e o push, sob a proteção de calor. Verificação: builds sem erro, o boot dos dois consoles com o `power.state` igual ao da 2.7, e a linha visível nas Configurações de um jogo.
  - 2026-12-16, GA36 feito: build `20261216-001828` (`lume-power` r29, `lume-launcher` r37/r36; o `lume-launcher-data` e o `lume-core` sem mudança), CPU do PC a 44 °C; push pelo GA36, boot 394 (frontend em 22,8 s): `overclock card off`, `overclock_points cpu=1344000`, teto em 1200000, nenhuma recusa. De ponta a ponta pela tela: a linha "Overclock · ‹ Padrão (Desligado) ›" depois do Shader num jogo de NES; A grava `overclock_game <chave> on` no cartão; o jogo abre com `profile: game -> game (overclock game on)` e o `scaling_max_freq` em 1344000; A duas vezes volta ao Padrão e apaga a linha. Capturas apagadas. Falta o boot do R36S (troca do cartão).

## 7. Pontos de teste de 1416 e 1512 MHz da CPU no R36S (pedido do usuário, 2026-12-17, design D8)

- [x] 7.1 Tensões dos pontos de 1416 e 1512 MHz no RK3326, lidas do código de projetos da comunidade que já os usam no R36S ou em aparelhos do mesmo SoC (dArkOS, ROCKNIX ou outro), por `ctx upstream` ou pela fonte oficial do projeto, com o projeto, a versão e o arquivo anotados. Mais a faixa do regulador da CPU (RK817) no device tree do Lume e o `rockchip,max-volt`. Verificação: a tabela ponto → tensão → fonte em `docs/referencia/r36s-arkos/README.md`, com crédito, e a decisão de cada ponto (entra, ou sai por não ter fonte ou não caber). Tensão acima de 1,35 V vai para o usuário antes da 7.2.
  - 2026-12-17, feita pelo agente principal, sem subagente:
    - **fonte:** ROCKNIX `5fb872e`, que é o que está na seção 6b da referência;
    - **1416 MHz a 1,35 V:** ligado em todos os RK3326 do ROCKNIX;
    - **1512 MHz a 1,35 V:** só num aparelho e desligado lá, por travamento depois de voltar da suspensão;
    - **regulador:** o `vdd_arm` do Lume vai até 1,35 V, igual ao `max-volt` de fábrica, e nenhum ponto passa disso;
    - **decisão:** os dois entram na variante; o 1512 só é testado depois do 1416 passar, e sem suspensão.
- [x] 7.2 A variante `kernel/variants/r36s/cpu-oc-test`: um trecho do device tree com os pontos aceitos na 7.1, sem mexer na tabela da imagem. Conferir se o `lume-power set` deixa a CPU passar de 1296 MHz num perfil de teste do cartão; se não deixar, anotar o passo de medida pelo `scaling_max_freq`. Verificação: o teste da variante (os pontos e as tensões da 7.1, nada acima de 1512 MHz) e o device tree da imagem igual.
  - 2026-12-17, feita pelo agente principal:
    - **a variante:** o `board.dtsi` acrescenta a `&cpu0_opp_table` com 1416 e 1512 MHz a 1,35 V, como `turbo-mode`. No Linux, esses pontos ficam como frequências de *boost* e só são usados com `/sys/devices/system/cpu/cpufreq/boost` em 1; com o boost desligado, nada usa os pontos novos, nem fora do jogo.
    - **o `lume-power`:** no R36S ele não corta a CPU, porque o console não tem ponto de overclock de CPU (`PW_CPU_TOP` vazio). O `lume-power set` não serve para a medida: ele só aceita os pontos da tabela normal (`scaling_available_frequencies`), e os de boost ficam fora dela.
    - **como medir (7.4):** ligar o boost só durante a prova e fixar o clock pelo `scaling_min_freq` e pelo `scaling_max_freq`; desligar o boost no fim.
    - **teste:** `test_r36s_cpu_oc_test_adds_turbo_points_at_the_factory_top_voltage` confere os pontos, a tensão de 1,35 V, o `turbo-mode`, o topo do `vdd_arm` e o device tree da imagem sem os pontos; a suíte das variantes passa (119).
- [x] 7.3 Build da variante: `lume build kernel --console r36s --variant cpu-oc-test`, sob a proteção de calor. Verificação: o build arquivado, que não é o `latest`.
  - 2026-12-17: arquivado como `20261217-232421`, que não é o `latest`. Ele parte do build `20261217-230858`, já com o SDL3 no R36S. Para enviar: `lume push --console r36s --build 20261217-232421`; para voltar: `lume push --console r36s`.
- [x] 7.4 Prova no R36S, com o usuário perto:
  - **2026-12-17: o 1416 MHz travou o R36S.** O kernel de experimento `20261217-232421` subiu com os pontos como boost (o boost desligado e o teto em 1296 MHz). Com o carregador na porta DC, a prova parou o `lume-power`, ligou o boost, fixou 1416 MHz no governor `performance` e pôs os 4 núcleos em carga. Em segundos o console parou de responder, e o usuário viu a tela congelada.
  - O usuário religou. No boot 18, o cartão foi verificado ("previous abrupt", "dirty: checked: clean"), o boost voltou desligado e o teto em 1296 MHz. O kernel normal voltou por `lume push`.
  - **Resultado:** o 1416 MHz não é estável neste R36S, nem a 1,35 V, que é o topo do regulador e o `max-volt` da fábrica. Não há tensão maior para tentar sem passar do limite da fábrica. O 1512 MHz, mais exigente, não foi testado, e o A/B no PSP com o save state do usuário não se aplica.
  - **Recomendação ao usuário:** o R36S fica sem overclock de CPU; o modo overclock dele continua só com a GPU a 520 MHz. A variante `cpu-oc-test` fica no repositório como registro.
  - Texto original da tarefa:
  - `lume push --build <id>` da variante;
  - o estresse da CPU sem jogo aberto, 30 min em cada ponto (1416, depois 1512), com a temperatura e o tempo em cada degrau;
  - só com os pontos estáveis, o A/B no PSP em 1296, 1416 e 1512 MHz, com a GPU fixa em 480 MHz e a imagem conferida. É o jogo 1 de PSP do cartão do R36S, a partir do save state que o usuário grava no slot 1, numa cena pesada (pedido do usuário em 2026-12-17: "o teste do overclock eu quero que seja no PSP", jogando, com o save state dele). O N64 fica fora. A medida é feita pelo `ppsspp_bench --load-state`, com o boost ligado e o clock fixado pelo `scaling_min_freq`/`scaling_max_freq` (7.2);
  - a volta pelo `lume push`, e o perfil de teste fora do cartão.

  Verificação: a tabela no `docs/tuning/r36s.md`, sem nome de jogo, e a recomendação ao usuário: manter só em teste, ou propor o ponto para o modo overclock numa tarefa nova.

## 8. Modo desempenho: global, por sistema e por jogo (pedido do usuário, 2026-12-17, design D9)

- [x] 8.1 (**Aprovado pelo usuário em 2026-12-19**, com a escolha por sistema nas opções do console) Protótipo (`docs/lume-launcher/prototipo/`):
  - a linha "Modo desempenho" na Energia, depois de "Overclock", com Ligado e Desligado e a nota de custo;
  - a linha "Desempenho" nas Configurações do jogo, depois de "Overclock", com Padrão, Ligado e Desligado;
  - o lugar da escolha por sistema (proposta: uma lista dos sistemas dentro da linha da Energia, cada um com Padrão, Ligado e Desligado).

  Textos en, pt e es, nos 4 temas. Verificação: a régua a 640x480 sem corte e a aprovação do usuário no navegador, anotada no `design-das-telas.md` com a data.
  - **2026-12-19: protótipo feito, espera a aprovação do usuário** (`revisao.html`; telas `?tela=desemp`, `desemp-on`, `desemp-sis[-on|-off]` e `desemp-jogo[-on|-off|-sis]`). A escolha por sistema mudou de lugar em relação à proposta: em vez de uma lista dentro da Energia, é uma linha nas **opções do console** (Y na lista de jogos), junto do emulador, do aspecto e do shader. "Padrão" segue o nível de cima e mostra o valor que vale. O `check-i18n.js` passa, e as telas em pt no tema Lume cabem a 640x480; os outros temas e idiomas ainda não foram medidos.
- [x] 8.2 Formato: `performance on|off`, `performance_system <sistema> on|off` e `performance_game <chave> on|off` no `power.conf` (parser e validador do `power-profiles.sh`, `lume-core::powerconf` com o `PowerConf::set`), publicados no `power.state`. "Padrão" é a ausência da linha, e a imagem traz `performance off`. Verificação: testes de shell do parser (aceito, recusado, a carta vence a imagem) e do `powerconf` em Rust, e o formato no `docs/LOGS.md`.
  - 2026-12-18, feita por opus na sessão principal, sem subagente.
    - **Parser:** o `power-profiles.sh` valida as três linhas por item e publica `performance default off` sem a linha.
    - **Imagem:** `ga36.conf` e `r36s.conf` trazem `performance off`.
    - **Rust:** o `PowerConf` ganhou `Setting::Performance`, `SystemPerformance` e `GamePerformance` ("Padrão" apaga a linha) e os leitores; o `PowerState` lê a global.
    - **Testes:** 3 testes novos do parser e 3 em Rust.
    - **Docs:** o formato e o `power.state` no `docs/LOGS.md`.
- [x] 8.3 `lume-power`: no cenário jogo, resolve o desempenho pela ordem jogo, sistema e global. Ligado, o perfil vira o governor `performance` com o mínimo e o máximo no topo permitido (mainline, ou o ponto de overclock quando o overclock vale para o jogo), sem o `lume-powerctl` e sem piso de GPU. A linha de log diz `performance game|system|global on|off`. Verificação: testes de shell com um `/sys` falso (cada nível, a ordem, o overclock junto, a volta ao menu) e a suíte inteira de energia.
  - 2026-12-18:
    - **Resolução:** o `pw_resolve` resolve a escolha só no jogo, fora do modo manual e com os perfis ligados.
    - **Aplicação:** o `pw_apply` põe o governor `performance` e `min` = `max` no topo da tabela. O `pw_cut` corta esse topo ao teto mainline sem o overclock, sem o evento "needs overclock mode". Saem o controlador e os parâmetros do governor, e a GPU fica no degrau mais baixo.
    - **Log:** o evento termina com `(performance <origem> on|off)`.
    - **Testes:** 5 testes novos do serviço: global, desligado com o controlador, a ordem jogo > sistema > global, o overclock junto (1344 MHz e 1200 MHz pela linha do jogo) e o `reload` valendo no próximo jogo. A suíte de energia passou inteira, com 127 testes.
- [x] 8.4 `lume-ui`: as linhas da 8.1 como no protótipo aprovado, gravando pelo `PowerConf::set` e mandando `reload`, sem confirmação. Verificação: os testes do `lume-ui` nas duas execuções (sem a fonte e com a Roboto), sem corte nos 3 idiomas.
  - 2026-12-19: a linha "Modo desempenho" na Energia (depois do Overclock), "Desempenho" nas opções do console e nas Configurações do jogo. "Padrão" mostra o valor do nível de cima (jogo, sistema, global), a mesma ordem do `lume-power`. Teste novo `performance_mode_by_energy_console_and_game`; a suíte passa nas duas execuções (237 testes), sem corte em en, pt e es.
- [x] 8.5 Builds dos dois consoles (`lume-power`, `lume-core`, `lume-launcher`, `lume-launcher-data`) e o `push`, sob a proteção de calor. Verificação: os dois bootando, e o `power.state` com `performance off`.
  - 2026-12-19: build `20261219-184729` dos dois (o `lume-power` já estava na imagem). **R36S feito** (boot 37, `performance image off`): ligado pela tela só para o N64, a CPU ficou em 1296 MHz com o governor `performance` no jogo (log `performance system on`) e voltou ao `schedutil` no menu. **GA36 feito** (boot 441, `performance image off`).
- [x] 8.6 (**dispensada pelo usuário em 2026-12-19.** O modo por sistema foi provado no R36S na 8.5; o calor e a energia não foram medidos) Prova nos dois consoles, com o usuário:
  - ligar o desempenho só num jogo, depois num sistema, depois global;
  - confirmar no `events.log` e no `scaling_cur_freq` a CPU no topo durante o jogo e a volta ao `schedutil` no menu;
  - medir num jogo leve e num pesado a temperatura e a energia, contra o desligado.

  Verificação: a tabela no `docs/tuning/<console>.md`, sem nome de jogo.

## 9. Overclock só no PSP e no N64, de fábrica (pedido do usuário, 2026-12-19, design D10)

- [x] 9.1 `overclock_system <sistema> on|off` no `power-profiles.sh` e no `lume-power` (ordem jogo, sistema, global), com `overclock off`, `overclock_system n64 on` e `overclock_system psp on` na imagem dos dois consoles. Verificação: testes do parser e do serviço (PSP e N64 no ponto de overclock, os outros sistemas no teto mainline, cada nível e a ordem) e o formato no `docs/LOGS.md`.
  - 2026-12-19: 3 testes novos e 3 ajustados, porque esperavam o PSP sem overclock; as duas suítes de energia passam.
- [x] 9.2 `lume-core` e `lume-ui`: `Setting::SystemOverclock` e a linha Overclock nas opções do console, antes da Desempenho; "Padrão" mostra o valor da imagem para o sistema, e o jogo segue o console. Verificação: os testes do `lume-core` e do `lume-ui`, com e sem a fonte da imagem.
  - 2026-12-19: teste novo `console_overclock_row_follows_the_image_and_the_game_follows_it`; as suítes passam nas duas execuções.
- [x] 9.3 Build e push nos dois consoles. Verificação: o `power.state` com as duas linhas da imagem; um jogo de PSP e um de N64 com `(overclock system on)` no `events.log`; um jogo de outro sistema com `(overclock global off)`.
  - 2026-12-19, build `20261219-225952` (R36S boot 38, GA36 boot 442; o GA36 pelo `lume push --own-only`, porque o BOOT não tinha espaço para os dois consoles): `tests/device/scripts/overclock-by-system.toml` passa nos dois, com PSP, N64 e PS1. No GA36 a CPU ficou em 1344 MHz no PSP e no N64; no R36S a GPU chegou a 520 MHz por instantes nas cenas abertas.

## 5. Fechamento

- [x] 5.1 (2026-12-19: a P-130 em "Concluídas") `docs/PENDENCIAS.md`: a P-130 (overclock) apontando para esta change e, ao fechar, em "Concluídas"; as decisões do usuário de 2026-12-15 anotadas. Verificação: `openspec validate overclock-and-factory-settings --strict`.
  - 2026-12-17: a P-130 aponta para esta change, com as decisões de 2026-12-15 e o resultado do GA36; `validate --strict` passa. Falta movê-la para "Concluídas" ao fechar a change.

## Workflow follow-up

- Arquivar a change depois das provas da J1 e da J2 e da revisão do usuário.
