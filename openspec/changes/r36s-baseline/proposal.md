# Proposal

## Why

O placar da `lume-gpu` mede cada mudança contra a linha de base do Lume, e o R36S ainda não tem
a sua: só 5 dos 84 registros da tarefa 2.4 foram feitos, e a classe de ports 3D estava fora do
conjunto à espera da escolha do usuário. A medição leva horas, precisa da bateria descarregando e
do console parado. Em 2026-12-13 o usuário tirou a 2.4 da `lume-gpu` para uma change própria, que
ele roda de madrugada.

## What Changes

- A linha de base do Lume no R36S: todas as classes do conjunto privado, três execuções por
  trecho, numa imagem identificada. A medição continua dos registros já gravados.
- A classe de ports 3D entra no conjunto com o GZDoom (port Doom Engines, IWAD Freedoom, já no
  cartão), pela escolha do usuário em 2026-12-13 (tarefa 2.3 da `lume-gpu`). O trecho é o
  timedemo do próprio GZDoom, que desenha o mais rápido possível. Um trecho de jogo nativo
  também pode ligar uma chave da execução, que o bench cria antes de abrir o jogo e apaga ao
  fechar.
- Um comando só, sem supervisão, para a madrugada. Ele para limpo quando a bateria chega ao
  piso (40%) ou o console sai do cabo, e na noite seguinte continua de onde parou.
- O relatório `docs/benchmark/r36s.md` traz, por classe, o tempo de quadro, o ruído, o gargalo
  publicado pelo `lume-powerctl` e a energia, sem nomes de jogos.
- Na `lume-gpu`, as tarefas 2.3 e 2.4 passam a apontar para esta change.

## Capabilities

### New Capabilities

Nenhuma.

### Modified Capabilities

- `lume-benchmark` (criada pela change `lume-gpu`, ainda não arquivada):
  - um trecho pode ser de um port nativo, ligado por uma chave da execução que só existe
    enquanto ele roda;
  - a medição longa sem supervisão para limpa no piso da bateria e continua do último registro.

## Impact

- `src/lume_tool/bench_run.py` (chave por trecho, parada limpa no piso, retomada já existente),
  `bench_import.py` (entrada de port em `ports/`) e `bench_report` (página do R36S).
- Testes de unidade do bench.
- Arquivos privados fora do git:
  - `var/lume-gpu/bench-games.toml`, `bench-set.toml` e `bench-nav.toml` (a entrada do port);
  - `var/lume-gpu/runs/r36s/` (os registros).
- Cartão do R36S: os scripts GZDoom OpenGL e GZDoom Vulkan, com o modo de medição, já copiados
  em 2026-12-13.
- `docs/benchmark/r36s.md` e as notas das tarefas 2.3 e 2.4 da `lume-gpu`.
- Depende da `lume-gpu`: o spec `lume-benchmark` e as ferramentas `lume bench`. Esta change é
  arquivada depois dela.
