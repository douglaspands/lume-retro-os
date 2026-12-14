# Placar de desempenho (formatos e método)

Esta pasta guarda os formatos congelados do placar da change `lume-gpu` (tarefa 1.1) e o método
de execução no Lume (tarefa 1.5, seção 4) e o relatório (tarefas 1.4 e 1.8). Só o Lume é medido:
a coleta e o inventário do sistema de fábrica (1.3) foram retirados. A implementação e a validação dos formatos estão em
`src/lume_tool/bench_formats.py` (testes em `tests/unit/test_bench_formats.py`).

Regra comum: nenhum formato aceita campo de nome de jogo ou caminho de ROM (chaves como `name`,
`game`, `title`, `rom`, `path`, `file`, em qualquer nível, nem valores que pareçam nome de
arquivo de ROM ou caminho). Campo faltando ou desconhecido é erro explícito.

## 1. Conjunto de teste por classe (TOML)

Arquivo real: `var/lume-gpu/bench-set.toml` (fora do git). No git só o exemplo fictício
`bench-set.example.toml`. Cada `[[entry]]`:

| campo | valor |
|-------|-------|
| `id` | hash opaco em hexadecimal minúsculo (8 a 64 caracteres), único |
| `class` | `2d`, `32x-segacd`, `ps1`, `arcade`, `n64`, `psp`, `ports-3d`, `shaders` |
| `weight` | `heavy` (pesado) ou `control` (controle) |
| `segment` | `demo`, `scene` (cena fixa) ou `savestate` |
| `warmup_s`, `measure_s` | opcionais; padrão 10 e 60 |
| `switch` | opcional: nome (`[a-z0-9-]`, até 40) de uma chave da execução. O bench cria `/run/lume/bench/<switch>` antes de abrir o jogo e a apaga depois de fechar, também numa falha (e o reboot a apaga). Um port nativo a lê para entrar no modo de medição, como o timedemo do GZDoom (`gzdoom-timedemo`). Aberto pelo usuário, sem a chave, ele roda normal |

A ligação do `id` com o jogo real fica só nas anotações privadas do usuário.

## 2. Registro de uma execução (JSON)

Um arquivo por execução de um trecho num sistema. Campos obrigatórios (`null` quando o
sistema não fornece a métrica):

- `schema_version` (1), `bench_id` (o `id` do conjunto), `bench_class`, `console` (`ga36`,
  `r36s`), `run_index`.
- `system`: `kind` (só `lume`), `os` (só `lume`), `version`, `kernel`. Só o Lume é medido
  (decisão de 2026-12-12): nenhum sistema de fábrica é lido, medido ou exigido.
- `methods`: `frame_time` (`drm-vblank-trace`, `interrupts-debugfs`, `retroarch-status`,
  `overlay-capture`), `gpu_load` (`fdinfo`, `devfreq`, `debugfs`, `none`), `energy`
  (`power-supply`).
- `clocks`: `cpu_max_mhz`, `gpu_max_mhz`, `dram_max_mhz` (número ou `null`).
- `panel_hz`, `vsync`, `tearing`, `warmup_s`, `measure_s`.
- `frame_ts_us`: carimbos de tempo (microssegundos, crescentes) de cada quadro apresentado;
  `fps_per_second`: contagem por segundo, para métodos sem carimbo. Um dos dois é obrigatório,
  o outro pode ser `null`. Média e percentil 99 do tempo de quadro saem de `frame_time_stats`.
- `cpu_load_pct`: um valor por núcleo.
- `gpu_load_pct`: número ou `null`; `null` exige `methods.gpu_load = "none"` (ausência explícita
  que não bloqueia as outras métricas).
- `energy`: `mean_power_mw` (ou `null`) e `discharging`.
- `start`: `temp_c`, `battery_pct`, `brightness_pct` (este pode ser `null`).
- Opcional: `adjustments` (opções ligadas pelo menu do sistema, registradas e desligadas ao
  fim).

### Coletor do Lume (tarefa 1.2)

`src/lume_tool/bench_collect.py` (testes em `tests/unit/test_bench_collect.py`). Roda no PC e
manda pela SSH do `lume dev` um único script de shell que mede o trecho no console, com o jogo
já aberto e aquecido; nada é instalado e nada vai para o cartão. Durante o trecho:

- **Tempo de quadro** (`methods.frame_time = "drm-vblank-trace"`): uma instância própria do
  tracefs (`/sys/kernel/tracing/instances/lume-bench`) com os eventos `drm:drm_vblank_event`
  (cada vblank, com a hora do hardware) e `drm:drm_vblank_event_delivered` (cada evento
  entregue a um cliente do DRM: o fim da troca de quadro e as esperas de vblank). O cliente de
  tela do jogo é o que recebeu mais eventos; cada sequência de vblank distinta que ele recebeu é
  um quadro apresentado, com a hora daquele vblank (se faltar algum vblank no trace, todos os
  quadros usam a hora da entrega, um relógio só). A instância só existe durante o trecho: criada
  logo antes e removida logo depois (o que também para e libera o buffer), por um `trap` que
  roda também em erro e em INT, TERM, HUP e PIPE; uma interrupção no PC ainda manda um comando
  de limpeza por outra conexão.
- **Quadro perdido:** com o período do painel P (medido pelos vblanks do trecho), um intervalo
  g entre dois quadros com g > 1,5 P conta round(g / P) - 1 quadros perdidos. Conteúdo com taxa
  própria abaixo da do painel (um jogo a 30 quadros num painel de 60 Hz) aparece com quadros
  perdidos por essa regra; `missed_frames` aceita a taxa alvo para esse caso.
- **`fdinfo`** dos arquivos do DRM dos processos do jogo (o cgroup `game-*` mais novo do
  `lume-run`), um cliente por `drm-client-id`: `drm-page-flips` (conferência do número de
  quadros) e `drm-engine-*` (carga da GPU = o motor mais ocupado na janela, a regra do
  `lume-powerctl`). O `profiling` do `panfrost` é ligado durante o trecho e volta ao valor de
  antes.
- **CPU por núcleo** pelo `/proc/stat` no início e no fim; **energia** pelas linhas do
  `lume-logd` da janela (`bat_mv` × `bat_ma`, só descarregando), com uma lista fechada de
  colunas: a coluna `content` (nome do jogo) nunca sai do console.
- Antes do trecho: versão do kernel e da imagem, clocks máximos (cpufreq e devfreq da GPU e da
  DRAM), temperatura, bateria e brilho (condições de partida, que a 1.5 pode trocar pelas
  lidas antes de abrir o jogo).

**Requisito do kernel:** o tracefs exige `CONFIG_FTRACE` (com uma opção que selecione
`TRACING`, como `CONFIG_ENABLE_DEFAULT_TRACERS`). Sem ele o coletor para com
`error no tracefs` e não muda nada.

Uso manual (a 1.5 chama `collect` e `build_record` direto):
`.venv/bin/python -m lume_tool.bench_collect --console r36s --bench-id <id> --class <classe> --out <arquivo>`;
com `--console vm` só imprime o resumo (o registro não tem console `vm`).

## 3. Registro de um patch ou ajuste (JSON)

Um arquivo por patch de driver (`record_kind = "patch"`) ou ajuste de CPU e sistema
(`"tuning"`): `id` (slug), `console`, `hypothesis`, `variants` (lista), `shaderdb`
(`improved`, `worsened`, `unchanged`, `mean_delta_pct`, ou `null`), `conformance` (`suite`,
`passed`, `failed`, `regressions`, ou `null`), `device` (por classe: `ratio`, `noise_pct`,
`energy_ratio`; sem jogo), `decision` (`accepted` ou `refused`). Quando `refused`,
`refused_stage` (`shader-db`, `conformance`, `bench`) e `reason` são obrigatórios; quando
`accepted`, os dois são `null`.

## 4. Execução no Lume (tarefa 1.5, D5 e D12)

`src/lume_tool/bench_run.py` (testes em `tests/unit/test_bench_run.py`, com um console falso do
`lume dev`). Roda no PC e comanda o console pelo cabo, como o `lume dev`.

### Arquivos privados (fora do git, em `var/lume-gpu/`)

- `bench-set.toml`: o conjunto por classe (seção 1).
- `bench-nav.toml`: onde está cada jogo no launcher e como chegar ao trecho. Exemplo fictício em
  `bench-nav.example.toml`. Cada `[[nav]]`:

  | campo | valor |
  |-------|-------|
  | `id` | o `id` do conjunto |
  | `system` | id do sistema no launcher (`psx`, `snes`...) |
  | `position` | posição do jogo na grade do sistema (ordem por nome), a partir de 1 |
  | `boot_s` | opcional: segundos depois da partida antes dos botões (padrão 15) |
  | `keys` | opcional: sequência do `lume dev keys` que leva ao trecho |
  | `settle_s` | opcional: segundos depois dos botões (padrão 3) |

  Sem nome de jogo nem caminho de ROM (as mesmas recusas dos formatos). Num trecho
  `savestate` sem `keys`, o botão é Fn+L1 (carregar o estado do slot atual, o primeiro logo
  depois da partida), que vale para o RetroArch e para o PPSSPP.

### Comando

```
lume bench run --console r36s \
    --set var/lume-gpu/bench-set.toml --nav var/lume-gpu/bench-nav.toml \
    --out var/lume-gpu/runs/r36s
lume bench report --console r36s var/lume-gpu/runs/r36s
```

Os caminhos acima são os padrões. Outras opções:
- `--id <id>`: só essa entrada (repetível);
- `--runs N`: quantos registros cada entrada precisa ter (padrão 3). Rodar de novo só completa o
  que falta; uma entrada completa fica como está (spec `lume-benchmark`, "Medição longa sem supervisão");
- `--more N`: N execuções novas de cada entrada além das gravadas (ruído alto);
- `--smoke`: teste do fluxo; aceita o cabo e grava em `var/lume-gpu/runs-smoke/<console>/`,
  fora de `runs/`, então nenhum relatório lê esses registros;
- `--rest-temp-c C`: temperatura de repouso dada em vez de lida;
- `--rest-margin-c C`: padrão 3;
- `--cool-timeout S`: padrão 900;
- `--battery-max PCT`: padrão 90.

Saída:
- 0: ok;
- 1: erro;
- 3: parada limpa. A bateria chegou ao piso, o console está no cabo ou o SoC não esfriou; o
  comando diz quantos registros faltam, e rodar o mesmo comando depois continua dali.

Os clocks são os do próprio Lume, sem teto (tarefa 1.8).

Uma linha de base longa (o R36S leva 2 ou 3 noites, porque a bateria vai de 90% a 40% em ~3,5 h)
é o mesmo comando, rodado em cada madrugada com o console fora do cabo, até sair com 0.

### Relatório (tarefas 1.4 e 1.8)

Só o Lume é medido, um console por vez. Dois relatórios, agregados por classe, sem nome de jogo,
sem caminho de ROM e sem resultado por jogo:

- **Linha de base** de um console: `lume bench report --console r36s RUNS_DIR` grava
  `docs/benchmark/r36s.md` com, por classe, o tempo de quadro (média geométrica entre os
  jogos), o p99, o ruído, CPU, GPU, potência e o gargalo (`gpu` ou `cpu` com 85% ou mais de
  uso; `sync` quando nenhum dos dois está ocupado). Ela é a referência do placar final.
- **Antes e depois** de uma mudança: `lume bench report --console r36s DEPOIS_DIR --before
  ANTES_DIR` grava `docs/benchmark/r36s-compare.md`. `ANTES_DIR` é a linha de base ou o estado
  anterior; `DEPOIS_DIR`, o estado com a mudança, no mesmo console, nos mesmos trechos e com a
  mesma duração. Razão por jogo = tempo de quadro de antes sobre o de depois; por classe, a
  média geométrica. A classe **ganha** com a razão acima de 1 + ruído, **perde** abaixo de
  1 / (1 + ruído) e **empata** no meio; um jogo isolado pode piorar se a classe ganha. Com o
  ruído da classe acima de 3% (ou sem ruído medível) ela fica **pendente**: mais 2 execuções
  por jogo. Quando o jogo roda no teto do painel antes e depois (dentro do ruído), a razão do
  jogo vem da energia (potência de antes sobre a de depois), depois da carga somada de CPU e
  GPU, e é 1 com as duas dentro do ruído. Uma execução sem V-Sync não entra. A mudança não
  entra se alguma classe perde.

### Passos de cada execução

Três execuções iguais por entrada (A, A, A), na mesma sessão; cada uma abre o jogo do zero:

1. **Partida** (lida antes de abrir o jogo e gravada no `start` do registro): bateria entre 40%
   e 90% **e descarregando** (fora disso a execução é recusada na hora: tirar o carregador ou
   esperar a carga baixar); SoC em temperatura de repouso, a zona térmica mais quente até
   `margem` graus acima do repouso. O repouso é lido no início da sessão, com o console parado
   no launcher (comece a sessão com o console frio, alguns minutos no launcher), ou dado por
   `--rest-temp-c`. Acima dele o comando espera o console esfriar, lendo a cada 15 s, até o
   limite; passado o limite, recusa.
2. **Abrir pelo launcher** com o controle virtual do `lume dev` (Dock, sistema, posição na
   grade, Start; `dev_game`) e esperar a linha `game OK <sistema> ... start` do `lume-run`.
3. **Ir ao trecho:** `boot_s` segundos (o jogo carrega, ou a demonstração começa), os botões
   do trecho, `settle_s` segundos.
4. **Aquecimento:** `warmup_s` segundos (padrão 10), descartados.
5. **Medição:** `measure_s` segundos (padrão 60) pelo coletor da seção 2 (tarefa 1.2), com os
   clocks do próprio Lume (sem teto: só o Lume é medido, tarefa 1.8).
6. **Fechar** (Fn+Start) e esperar a linha de fim do `lume-run`.
7. **Registro** em `--out`, `lume-<id>-<n>.json`; `n` continua a numeração de registros
   anteriores do mesmo `id` (as duas execuções a mais quando o ruído passa de 3%).

Requisito no console: tracefs (seção 2). A `vm` não serve (sem bateria).

O subcomando `lume-powerctl cap` continua existindo no console, mas o `lume bench run` não o
usa mais.
