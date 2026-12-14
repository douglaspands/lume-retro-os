# Tasks

## Grafo de execução

**Recursos exclusivos:**
- `CPU`: não usado, nenhum build.
- `R36S`: o console no cabo para as provas curtas, e fora dele, na bateria, de madrugada.
- `USUARIO`: tirar o cabo e iniciar o comando à noite.
- `MERGE`: um merge por vez.
- Outras changes ativas no mesmo branch, que dividem os recursos:
  - `launcher-adjustments`;
  - `lume-gpu` (fonte do spec `lume-benchmark` e das ferramentas `lume bench`);
  - `psp-n64-portmaster`.

| nó | depende de | recursos | executor | modelo | onda |
|----|-----------|----------|----------|--------|------|
| 1.1 | — | — | PR | — | 1 |
| 1.2 | — | — | PR | — | 1 |
| 1.3 | 1.1, 1.2 | — | PR | — | 2 |
| 2.1 | 1.2 | R36S | PR | — | 2 |
| 2.2 | 1.3, 2.1 | R36S | PR | — | 3 |
| 3.1 | 2.2 | R36S, USUARIO | PR | — | 4 |
| 3.2 | 3.1 | — | PR | — | 5 |
| 3.3 | 3.2 | — | PR | — | 5 |

Modelos: todos os nós são PR, executados pela sessão principal (opus); nenhum subagente.

**Trilhas e caminho crítico:**

```
1.1 (completar até --runs) ─┐
1.2 (chave switch) ─────────┼─> 1.3 (parada limpa) ─> 2.2 (prova curta) ─> 3.1 (noites) ─> 3.2 (relatório) ─> 3.3 (notas lume-gpu)
1.2 ─> 2.1 (entrada GZDoom) ┘
```

Caminho crítico: 1.2 → 1.3 → 2.2 → 3.1 → 3.2.

**Ondas:**
- 1: 1.1 e 1.2.
- 2: 1.3 e 2.1.
- 3: 2.2.
- 4: 3.1, as madrugadas.
- 5: 3.2 e 3.3.

**Janelas de aparelho:**
- J1: o R36S no cabo, prova curta 2.2, de dia.
- J2: o usuário tira o cabo e roda o comando, uma vez por madrugada, até acabar.

## 1. O bench para a madrugada

- [x] 1.1 `lume bench run` completa até `--runs` registros por entrada e pula a entrada já completa; `--more N` faz N execuções novas além das gravadas (design D1). Verificação: testes de unidade em `tests/unit/test_bench_run.py`: entrada com 0, 1, 3 e 4 registros; `--more 2` numa completa.
- [x] 1.2 Campo opcional `switch` no conjunto (`bench_formats`, nome `[a-z0-9-]+`). O bench cria `/run/lume/bench/<switch>` antes de abrir e apaga ao fechar, também numa falha (design D2). O formato vai em `docs/benchmark/README.md`. Verificação: testes de leitura e escrita do formato (nome inválido recusado) e do bench com um aparelho falso: o comando de criar antes da abertura, o de apagar depois do fecho, inclusive quando a coleta falha.
- [x] 1.3 Parada limpa (design D4): quando a bateria é recusada, o comando sai com o código 3 e diz quantos registros faltam e o comando para continuar. `--smoke` aceita o cabo e grava em `var/lume-gpu/runs-smoke/<console>/`, fora de `runs/`, então nenhum relatório sobre `runs/` lê esses registros (sem campo novo no registro). Verificação: testes de unidade:
  - a bateria a 39% depois do 2º registro dá o código 3, 2 registros gravados, a mensagem com os que faltam e nenhum jogo aberto depois da recusa;
  - `--smoke` no cabo mede e grava na pasta de teste;
  - o relatório ignora a pasta de teste.

## 2. Ports 3D no conjunto

- [x] 2.1 A entrada do GZDoom (design D3):
  - no `var/lume-gpu/bench-games.toml` privado: classe `ports-3d`, `ports/GZDoom OpenGL.sh`, `switch = "gzdoom-timedemo"`, boot 20 s;
  - `lume bench import --console r36s` acha o script na grade `ports`.

  Verificação: o import gera a entrada e a posição dela no `bench-nav.toml`, e as entradas antigas ficam como estão (nenhum id mudou).
- [x] 2.2 (2026-12-13, build 20261213-143618, boot 349: o registro com GPU 24% e 1,72 W e as marcas de tempo dos quadros, ~36 fps; a chave apagada; o GZDoom aberto pelo launcher às 15:14 no modo normal; a segunda chamada: "nothing to measure") Prova curta no R36S, no cabo, só do fluxo: `lume bench run --console r36s --smoke --id <gzdoom> --runs 1`. O `--smoke` (parte da 1.3) aceita o cabo, grava em `var/lume-gpu/runs/r36s-smoke/` e marca o registro como de teste, fora de qualquer relatório. Verificação:
  - o registro tem fps, p99 e GPU;
  - a chave não existe depois;
  - o GZDoom aberto pelo launcher roda no modo normal;
  - uma segunda chamada igual não mede de novo.

## 3. A linha de base

- [ ] 3.1 (o usuário dispara quando achar necessário, decisão de 2026-12-13; nada é agendado. Antes de rodar, conferir que o R36S está no build 20261213-160520 ou anotar o build novo: o relatório não mistura builds) As madrugadas (J2). O usuário tira o cabo e roda `.venv/bin/lume bench run --console r36s --rest-temp-c 40.9 --battery-max 100`; nas noites seguintes, o mesmo comando, até acabar. Sem push no R36S entre as noites. Verificação: todas as entradas com ao menos 3 registros em `var/lume-gpu/runs/r36s/`, todos do mesmo build.
  - **Junto com a `battery-tracking` (decisão do usuário, 2026-12-14):** cada madrugada também é uma descarga do R36S. As métricas do `logd` já gravam `bat_mah` e `bat_full_mah` por linha; depois de cada noite, a curva da noite (carga contada, porcentagem do medidor, tensão sob carga) entra na tarefa 2.4 da `battery-tracking`. Nada muda no comando do bench. É esta change que fecha a nota 2.4 da `lume-gpu`.
- [ ] 3.2 `lume bench report --console r36s` gera `docs/benchmark/r36s.md` (design D5). Verificação: cada classe, ports 3D incluída, tem tempo de quadro médio e p99, ruído, gargalo, potência e o build; nenhum nome de jogo nem caminho de ROM (o teste de privacidade dos relatórios passa).
- [ ] 3.3 Notas na `lume-gpu`: a 2.3 fica `[x]` (GZDoom, escolha do usuário em 2026-12-13) e a 2.4 aponta para esta change, com o resultado. Verificação: `openspec validate lume-gpu` e `openspec validate r36s-baseline` passam.

## Workflow follow-up

- Arquivar depois da `lume-gpu`: o spec `lume-benchmark` nasce nela.
