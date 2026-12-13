# Design

## Context

- `lume-glibc run` abre um namespace de montagem e põe overlays em `/lib`, `/usr/lib` e `/etc`.
  A camada de baixo de cada overlay é a pasta do Alpine e a de cima é um tmpfs. Na camada de
  cima ficam os links da base: o loader em `/lib/<loader>`, `/lib/<triplet>`,
  `/usr/lib/<triplet>` e `/etc/ld.so.cache`.
- O loader glibc da base é o do Debian. Quando uma biblioteca não está no `ld.so.cache` nem no
  `LD_LIBRARY_PATH`, ele procura nas pastas padrão, que vêm compiladas nele:
  `/lib/<triplet>`, `/usr/lib/<triplet>`, `/lib` e `/usr/lib`. Nas duas últimas estão as
  bibliotecas musl do Alpine, de mesma arquitetura, e o loader as carrega. Esse é o SIGSEGV da
  P-139.
- O mesmo namespace roda programas musl do Alpine:
  - o `bash` do script e as ferramentas que ele chama;
  - o `lume-persona`.

  Esses programas acham as suas bibliotecas pelo loader musl, `/lib/ld-musl-<arch>.so.1`, que
  é o intérprete gravado neles. O loader musl lê o caminho de busca em
  `/etc/ld-musl-<arch>.path` e, sem esse arquivo, usa `/lib:/usr/local/lib:/usr/lib`.
- O `port-run` dá `exec` no `lume-persona` e no `lume-glibc`, para o cgroup e o Fn+Start
  ficarem como estão. Por isso ele não vê o fim do port. Quem vê é o gancho de fim de jogo do
  `lume-run` (`game-end`, do `lume-saves`), que roda fora do cgroup depois de qualquer fim.

## Goals / Non-Goals

**Goals:**
- O loader glibc não acha nenhuma biblioteca do Alpine, e o loader musl continua achando todas.
- Uma biblioteca ausente vira a mensagem do próprio loader, no log do frontend, e uma linha
  no `events.log`.

**Non-Goals:**
- Pôr na base as bibliotecas que faltam: isso continua caso a caso, como foi a GLib.
- Ports LÖVE e musl, que não passam pelo `lume-glibc`.

## Decisions

### D1. As bibliotecas do Alpine somem para o glibc por whiteouts no overlay
Na camada de cima dos overlays de `/lib` e `/usr/lib`, o `lume-glibc` cria um whiteout para
cada arquivo ou link `*.so` e `*.so.*` da pasta do Alpine. O whiteout é um dispositivo de
caractere 0/0, como o overlayfs define. Ficam de fora:
- o loader musl (`ld-musl-*.so.1`), porque é o intérprete gravado nos programas musl;
- o link `libc.musl-*.so.1`, que nenhum programa glibc pede;
- os links da base.

As subpastas, como `dri/` e `libretro/`, não mudam: o loader só procura nomes na pasta em si.

Alternativas recusadas:
- `LD_LIBRARY_PATH`: só acrescenta pastas, não tira as padrão.
- Um loader glibc com outras pastas padrão: seria o do Debian modificado, contra a regra das
  mudanças como patches sobre um upstream intacto, e teria de ser refeito a cada base.
- Mover as bibliotecas do Alpine no sistema todo: mexe no boot e em todos os programas.

### D2. O loader musl acha as bibliotecas por um caminho próprio
Antes de montar os overlays, o `lume-glibc` monta, por bind e somente leitura, as pastas
originais `/lib` e `/usr/lib` em `/opt/lume-musl/lib` e `/opt/lume-musl/usr-lib`. O pacote
traz essas duas pastas vazias. O `lume-glibc` escreve então, na camada de cima do `/etc`, o
`/etc/ld-musl-<arch>.path` com:
- `/opt/lume-musl/lib` e `/opt/lume-musl/usr-lib`;
- as pastas de um `ld-musl-<arch>.path` que o Alpine já tenha, trocando `/lib` e `/usr/lib`
  pelas suas cópias.

Esse caminho só vale dentro do namespace.

### D3. O evento sai do gancho de fim de jogo
- O `port-run` de um port glibc grava em `/run/lume/port-glibc` o tamanho do log do frontend
  quando o port começa.
- O `game-end` lê as linhas novas do log desde esse ponto, procurando a mensagem do loader
  (`error while loading shared libraries: <nome>: cannot open shared object file`).
- Para cada nome achado, ele grava uma linha `ports FAIL glibc library missing: <nome>`, com o
  nome conferido como nome de arquivo de biblioteca: só `[A-Za-z0-9._+-]`, terminado em `.so`
  ou `.so.N`.
- Depois ele apaga o arquivo. O caminho do port e o nome do jogo nunca entram na linha.

### D4. Testes sem o console
- `tests/glibc/test_lume_glibc.sh` já roda o helper com `LUME_GLIBC_TEST_ROOT`. Ele ganha casos
  para os whiteouts, as exceções e o `ld-musl-<arch>.path`.
- `tests/ports/test_ports.sh` ganha os casos do evento, com um log de frontend falso.
- A prova real fica nos consoles.

## Risks / Trade-offs

- [Um programa glibc do port que dependia de uma biblioteca do Alpine com ABI compatível, e
  funcionava por sorte, para de abrir] → Fica claro qual biblioteca falta, e ela entra na base,
  como foi feito com a GLib. As provas abrem os ports conhecidos nos dois consoles.
- [Whiteouts por arquivo deixam a abertura do port alguns ms mais lenta: centenas de `mknod` num
  tmpfs] → Medir na prova o tempo até o primeiro quadro, antes e depois. Esperado: abaixo de
  50 ms no GA36.
- [O loader musl do Alpine pode não ler o `.path` como esperado em alguma versão] → Um teste no
  console abre o `bash` e um programa musl com bibliotecas fora de `/lib` (por exemplo, `jq`)
  dentro do namespace.
- [Kernel sem whiteout de overlay] → Os dois kernels usam overlayfs com whiteouts (já usado pelo
  `/` em RAM). O `lume-glibc` sai com o código de falha de montagem se o `mknod` falhar.
