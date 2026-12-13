# Design

## Context

- `lume bench run` (lume-gpu 1.5) mede cada entrada do conjunto privado:
  - abre o jogo pelo launcher (sistema e posição do `bench-nav.toml`), espera o trecho, aquece,
    coleta (`bench_collect`) e fecha;
  - antes de cada execução, recusa a bateria fora de 40–90% ou no cabo (`BenchRefused`) e
    espera o SoC voltar ao repouso.
- Hoje ele não retoma: `run_all` começa em `next_run_index` e faz mais `--runs` execuções em
  todas as entradas. Rodar de novo soma 3 registros a cada entrada, inclusive às completas. Uma
  entrada já tem 4 registros por isso.
- O port GZDoom (Doom Engines, IWAD Freedoom) está no cartão do R36S. As entradas GZDoom OpenGL
  e GZDoom Vulkan têm o modo de medição: com `/run/lume/bench/gzdoom-timedemo` presente, o
  script roda `-timedemo demo1` sem vsync.
- O coletor já mede um port pela troca de quadros da tela: o A/B de 2026-12-13 deu 36 fps,
  24% de GPU e 1,75 W.
- Uma noite não basta. São cerca de 82 execuções de uns 5,5 min (resfriar, abrir, trecho, 60 s,
  fechar), umas 7,5 h. A bateria vai de 90% a 40% em cerca de 3,5 h a ~1,7 W. A linha de base
  leva 2 ou 3 madrugadas.

## Goals / Non-Goals

**Goals:**
- Um comando que o usuário roda à noite e que, rodado de novo, só completa o que falta.
- A classe de ports 3D medida pelo timedemo do GZDoom em GL, o backend padrão das entradas.
- O relatório do R36S no formato do GA36.

**Non-Goals:**
- Medir o GZDoom em Vulkan na linha de base: o A/B GL × Vulkan já foi feito (lume-gpu 4.19,
  empate).
- Ports 3D no GA36: o GZDoom do port só existe para aarch64 e pede GLES 3.
- Calibrar o medidor da bateria. Fica a `--battery-max 100`, como em 2026-12-12.

## Decisions

### D1. `run_all` completa até `--runs` por entrada
Cada entrada roda até ter `--runs` registros. Uma entrada com mais registros que isso fica como
está; o relatório usa todos os registros que ela tem. A opção `--more N` mantém o comportamento
antigo, com N execuções novas além das gravadas, para o caso de ruído alto (D5 da lume-gpu).
- Alternativa: um arquivo de estado da noite. Recusada: os próprios registros já são o estado, e
  um segundo lugar pode divergir deles.

### D2. Chave por entrada (`switch`)
O conjunto ganha o campo opcional `switch`, com um nome simples (`[a-z0-9-]+`). Antes de abrir o
jogo, o bench cria `/run/lume/bench/<switch>`. Ao fechar, ele apaga a chave, também numa falha
(no mesmo `finally` que fecha o jogo). Como `/run` é tmpfs, um reboot apaga a chave.
- Alternativa: uma entrada separada no launcher só para o bench. Recusada: duplicaria o port na
  lista do usuário.
- O caminho segue o de `/run/lume/bench/preload` (lume-gpu 5.12) e o da `vk11` (4.18).

### D3. Ports 3D = GZDoom OpenGL no timedemo
- A entrada vem do `bench-games.toml` com classe `ports-3d`, rom `ports/GZDoom OpenGL.sh` e
  `switch = "gzdoom-timedemo"`.
- O `bench import` acha o script na grade `ports` do launcher, como acha uma ROM.
- O trecho é `demo` com boot de 20 s: o timedemo começa logo depois do carregamento.
- O demo dura mais de 4 min em ritmo livre, então o fecho é pelo Fn+Start depois dos 60 s,
  como em qualquer outra entrada.

### D4. Parada limpa e o que falta
Quando o bench recusa a bateria (piso ou cabo), o comando já sai sem abrir jogo. Ele passa a
dizer quantos registros faltam e com qual comando continuar, e sai com o código 3: parada
esperada, não erro. Isso vale para a recusa logo antes de uma execução; uma execução em curso
termina antes, e o jogo é fechado no `finally`.

### D5. Relatório
`lume bench report --console r36s` gera `docs/benchmark/r36s.md` com:
- por classe: tempo de quadro médio e p99, ruído, gargalo e potência;
- a versão da imagem.

O formato é o do GA36. O gargalo vem do `lume-powerctl` gravado em cada registro.

## Risks / Trade-offs

- [O timedemo cai num ponto diferente do demo a cada execução, porque os 20 s de boot variam] →
  60 s medidos num demo contínuo; o ruído entre as 3 execuções diz se basta. Se não bastar, uso
  `--more 2`.
- [O medidor do RK817 lê a bateria alta, e o piso de 40% pode ser na verdade ~30%] → aceito. O
  registro guarda a voltagem e a porcentagem, e a calibração fica para depois.
- [Uma mudança de imagem entre as noites mistura versões] → cada registro guarda o build. O
  relatório recusa misturar builds numa classe e lista as entradas a refazer. Até a linha de
  base terminar, o usuário não faz push no R36S, ou aceita refazer.
- [Um jogo que não fecha deixa a noite parada] → o fecho já tem timeout e cai no
  `cgroup.kill` do `lume-run`. Se o fecho falhar, o comando para, para não medir por cima.

## Migration Plan

Os 5 registros de 2026-12-12 são de outro build. O R36S recebeu antes da primeira noite o build
20261213-160520, da `glibc-port-isolation`, e o relatório não mistura builds numa classe. Por
isso esses registros foram guardados à parte, em `var/lume-gpu/runs-old-r36s-20261212/`, e a
linha de base começa do zero nesse build. Os registros do teste rápido (`runs-smoke/`) ficam
fora.
