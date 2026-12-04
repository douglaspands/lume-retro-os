# Placar de desempenho (formatos)

Esta pasta guarda os formatos congelados do placar da change `lume-gpu` (tarefa 1.1). O método
de execução entra na tarefa 1.5. A implementação e a validação estão em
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

A ligação do `id` com o jogo real fica só nas anotações privadas do usuário.

## 2. Registro de uma execução (JSON)

Um arquivo por execução de um trecho num sistema. Campos obrigatórios (`null` quando o
sistema não fornece a métrica):

- `schema_version` (1), `bench_id` (o `id` do conjunto), `bench_class`, `console` (`ga36`,
  `r36s`), `run_index`.
- `system`: `kind` (`lume` ou `factory`), `os` (`lume`, `emuelec`, `arkos`), `version`, `kernel`.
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
- Opcional: `adjustments` (opções ligadas pelo menu do sistema de fábrica, registradas e
  desligadas ao fim).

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
